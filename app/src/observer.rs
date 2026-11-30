//! Session observer: joins the main transcript reader, the discovery of nodes
//! on disk and the `domain` fold (7.1, 7.5, 8.x, 9.x).
//!
//! Nothing here decides state: the state and the tree are **derived** on each
//! query by the `domain`, with the clock entering as a value. What is
//! accumulated (tokens, log, activity) lives in [`SessionState`], labeled by transcript.
//!
//! `Round::restarted` (transcript shrunk or replaced) is handled here: the
//! accumulated state of that transcript is **discarded** before applying the
//! reconstruction, otherwise tokens, log and activity would double.

use crate::discovery::{ChosenSession, antigravity_parts_from_transcript};
use crate::nodes::{Discoverer, session_dir};
use crate::nodes_antigravity::AntigravityTracker;
use crate::polling::Poller;
use crate::reader::{IncrementalReader, Round};
use crate::translation::antigravity::AntigravityContext;
use crate::translation::{FormatTranslator, SourceKind};
use chrono::{DateTime, TimeDelta, Utc};
use domain::{AgentId, AgentNode, Counts, Origin, SessionId, SessionState, Tree};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

thread_local! {
    // Per thread: the cost test (5.5) asserts on the counter itself.
    static TREE_BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many trees this thread has built. Goes up once per call to
/// [`Observer::tree`], and **each drawn frame builds one**: the loop
/// (`tui/event_loop.rs`) assembles `Snapshot::from_observer` per frame, which calls
/// `observer.tree(now)`. What does not rebuild is the `layout`: over the
/// same snapshot, changing only the animation tick does not touch the counter (5.5).
pub fn tree_builds() -> u64 {
    TREE_BUILDS.with(std::cell::Cell::get)
}

/// Default staleness interval: five minutes (D6).
pub const STALENESS_INTERVAL: TimeDelta = TimeDelta::seconds(300);
pub use domain::log::DEFAULT_CAP as DEFAULT_LOG_CAP;

/// The system clock as `DateTime<Utc>`. Only the `app` looks at the clock; the
/// `domain` receives the value (chrono's `clock` feature stays off).
pub fn now() -> DateTime<Utc> {
    DateTime::from(std::time::SystemTime::now())
}

#[derive(Debug)]
enum NodeSource {
    Claude {
        session_dir: PathBuf,
        discoverer: Discoverer,
    },
    Antigravity {
        tracker: AntigravityTracker,
    },
}

#[derive(Debug)]
pub struct Observer {
    transcript: PathBuf,
    node_source: NodeSource,
    staleness: TimeDelta,
    state: SessionState,
    readers: BTreeMap<AgentId, IncrementalReader>,
    nodes: Vec<AgentNode>,
    main_mtime: Option<DateTime<Utc>>,
    failures: Vec<String>,
    /// Monotonic counter of what the screen shows (9.2): goes up when a round
    /// brought anything new. It is the loop's "changed" signal (D2).
    revision: u64,
    /// Malformed lines per transcript (the counter lives in the reader).
    malformed: BTreeMap<Option<AgentId>, u64>,
}

impl Observer {
    pub fn new(transcript: impl Into<PathBuf>, staleness: TimeDelta, log_cap: usize) -> Self {
        let transcript = transcript.into();
        Self {
            node_source: NodeSource::Claude {
                session_dir: session_dir(&transcript),
                discoverer: Discoverer::new(),
            },
            transcript,
            staleness,
            state: SessionState::new(log_cap),
            readers: BTreeMap::new(),
            nodes: Vec::new(),
            main_mtime: None,
            failures: Vec::new(),
            revision: 0,
            malformed: BTreeMap::new(),
        }
    }

    pub fn new_for_session(chosen: &ChosenSession, staleness: TimeDelta, log_cap: usize) -> Self {
        match chosen.source {
            SourceKind::Claude => Self::new(&chosen.path, staleness, log_cap),
            SourceKind::Antigravity => {
                let root = antigravity_parts_from_transcript(&chosen.path).map(|(r, _)| r);
                Self {
                    transcript: chosen.path.clone(),
                    node_source: NodeSource::Antigravity {
                        tracker: AntigravityTracker::new(root),
                    },
                    staleness,
                    state: SessionState::new(log_cap),
                    readers: BTreeMap::new(),
                    nodes: Vec::new(),
                    main_mtime: None,
                    failures: Vec::new(),
                    revision: 0,
                    malformed: BTreeMap::new(),
                }
            }
        }
    }

    /// Loads the history (main and agents) and returns the poller of the main
    /// transcript, ready for the loop, together with the observer already fed
    /// by the first round.
    pub fn start(
        transcript: impl Into<PathBuf>,
        polling: Duration,
        staleness: TimeDelta,
        log_cap: usize,
    ) -> io::Result<(Poller, Observer)> {
        let transcript = transcript.into();
        let (poller, history) = Poller::start(&transcript, polling)?;
        let mut observer = Observer::new(transcript, staleness, log_cap);
        observer.update(history);
        Ok((poller, observer))
    }

    /// Starts observing a resolved session (Claude Code or Antigravity CLI).
    pub fn start_for_session(
        chosen: &ChosenSession,
        polling: Duration,
        staleness: TimeDelta,
        log_cap: usize,
    ) -> io::Result<(Poller, Observer)> {
        let translator = match chosen.source {
            SourceKind::Claude => FormatTranslator::claude(),
            SourceKind::Antigravity => FormatTranslator::antigravity(AntigravityContext {
                session: Some(chosen.session.clone()),
                directory: chosen.directory.clone(),
                is_subagent: false,
            }),
        };
        let (poller, history) = Poller::start_with_translator(&chosen.path, polling, translator)?;
        let mut observer = Observer::new_for_session(chosen, staleness, log_cap);
        observer.update(history);
        Ok((poller, observer))
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    pub fn nodes(&self) -> &[AgentNode] {
        &self.nodes
    }

    pub fn staleness(&self) -> TimeDelta {
        self.staleness
    }

    /// Malformed lines summed across the observed transcripts.
    pub fn malformed(&self) -> u64 {
        self.malformed.values().sum()
    }

    /// Read failures of the last round (never silenced, never fatal).
    pub fn failures(&self) -> &[String] {
        &self.failures
    }

    /// Tree and states derived now, from the nodes of the last round.
    pub fn tree(&self, now: DateTime<Utc>) -> Tree {
        TREE_BUILDS.with(|c| c.set(c.get() + 1));
        self.state.tree(&self.nodes, now, self.staleness)
    }

    /// Like [`Observer::tree`], without entering the build counter: the time
    /// key runs on every poll and is not a frame's build.
    fn tree_uncounted(&self, now: DateTime<Utc>) -> Tree {
        self.state.tree(&self.nodes, now, self.staleness)
    }

    pub fn busy(&self, now: DateTime<Utc>) -> bool {
        self.state.busy(self.main_mtime, now, self.staleness)
    }

    /// Revision of what the screen shows, monotonic. Goes up when the round
    /// brought events, a read restart, a change in the log (including an
    /// out-of-order insertion with a full log), in the tokens, in the
    /// unrecognized lines, in the nodes discovered on disk or in the read
    /// failures. An empty round does not move it.
    ///
    /// It does not cover what changes **only with time** (an agent that goes
    /// stale without a single new byte): the loop catches that by comparing
    /// [`Observer::time_key`] on every polling tick.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What changes with the clock and does not go through the revision: the
    /// count of agents per derived state and whether the session is busy. Two
    /// integer comparisons per tick, not a signature of the content (D2).
    pub fn time_key(&self, now: DateTime<Utc>) -> (Counts, bool) {
        (self.tree_uncounted(now).counts(), self.busy(now))
    }

    /// Applies the main transcript's round and polls the agents on disk.
    pub fn update(&mut self, main: Round) {
        self.update_result(Ok(main));
    }

    /// Like [`Observer::update`], but accepting the main transcript's read
    /// failure as **state**: the error becomes a line in [`Observer::failures`],
    /// the last state (log, tokens, tree) stays as it was and the observation
    /// continues. Never returns `Err` and never panics (D9).
    pub fn update_result(&mut self, main: io::Result<Round>) {
        let before = (
            self.state.log().revision(),
            self.state.tokens(),
            self.state.unrecognized(),
            self.malformed(),
        );
        let failures_before = std::mem::take(&mut self.failures);
        let mut changed = self.poll(main);
        changed |= before
            != (
                self.state.log().revision(),
                self.state.tokens(),
                self.state.unrecognized(),
                self.malformed(),
            );
        changed |= failures_before != self.failures;
        if changed {
            self.revision += 1;
        }
    }

    /// The polling itself; returns whether the round brought something that the
    /// before-and-after comparisons do not see (events that only change session fields, nodes).
    fn poll(&mut self, main: io::Result<Round>) -> bool {
        let mut changed = false;
        match main {
            Ok(round) => changed |= self.apply(&Origin::Main, round),
            Err(e) => self.failures.push(loss_reason(&self.transcript, &e)),
        }
        self.main_mtime = fs::metadata(&self.transcript)
            .and_then(|m| m.modified())
            .map(DateTime::<Utc>::from)
            .ok();

        match &mut self.node_source {
            NodeSource::Claude {
                session_dir,
                discoverer,
            } => {
                let discovered = match discoverer.discover(session_dir) {
                    Ok(d) => d,
                    Err(e) => {
                        self.failures
                            .push(format!("{}: {e}", session_dir.display()));
                        return changed;
                    }
                };
                // Agent file that vanished: the node goes away and so does its accumulated state.
                let vanished: Vec<AgentId> = self
                    .readers
                    .keys()
                    .filter(|id| !discovered.iter().any(|d| &d.node.id == *id))
                    .cloned()
                    .collect();
                for id in vanished {
                    self.readers.remove(&id);
                    self.malformed.remove(&Some(id.clone()));
                    self.state.discard_origin(&Origin::Subagent(id));
                    changed = true;
                }
                for found in &discovered {
                    let id = &found.node.id;
                    let reader = self
                        .readers
                        .entry(id.clone())
                        .or_insert_with(|| IncrementalReader::new(&found.transcript));
                    match reader.read_new() {
                        Ok(round) => changed |= self.apply(&Origin::Subagent(id.clone()), round),
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                        Err(e) => self
                            .failures
                            .push(format!("{}: {e}", found.transcript.display())),
                    }
                }
                let nodes: Vec<AgentNode> = discovered.into_iter().map(|d| d.node).collect();
                changed |= nodes != self.nodes;
                self.nodes = nodes;
            }
            NodeSource::Antigravity { .. } => {
                changed |= self.poll_antigravity_subagents();
            }
        }
        changed
    }

    fn poll_antigravity_subagents(&mut self) -> bool {
        let mut changed = false;
        let mut polled: HashSet<AgentId> = HashSet::new();
        // Fixpoint loop so nested subagents (child -> grandchild -> ...) are
        // discovered and read within the same round.
        for _ in 0..32 {
            let discovered = match &self.node_source {
                NodeSource::Antigravity { tracker } => tracker.discovered(),
                NodeSource::Claude { .. } => return changed,
            };
            let to_read: Vec<_> = discovered
                .into_iter()
                .filter(|d| !polled.contains(&d.node.id))
                .collect();
            if to_read.is_empty() {
                break;
            }
            for found in to_read {
                let id = found.node.id.clone();
                polled.insert(id.clone());
                let reader = self.readers.entry(id.clone()).or_insert_with(|| {
                    IncrementalReader::with_translator(
                        &found.transcript,
                        FormatTranslator::antigravity(AntigravityContext {
                            session: Some(SessionId::new(id.as_str())),
                            directory: None,
                            is_subagent: true,
                        }),
                    )
                });
                match reader.read_new() {
                    Ok(round) => changed |= self.apply(&Origin::Subagent(id), round),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => self
                        .failures
                        .push(format!("{}: {e}", found.transcript.display())),
                }
            }
        }
        let discovered = match &self.node_source {
            NodeSource::Antigravity { tracker } => tracker.discovered(),
            NodeSource::Claude { .. } => Vec::new(),
        };
        let vanished: Vec<AgentId> = self
            .readers
            .keys()
            .filter(|id| !discovered.iter().any(|d| &d.node.id == *id))
            .cloned()
            .collect();
        for id in vanished {
            self.readers.remove(&id);
            self.malformed.remove(&Some(id.clone()));
            self.state.discard_origin(&Origin::Subagent(id));
            changed = true;
        }
        let nodes: Vec<AgentNode> = discovered.into_iter().map(|d| d.node).collect();
        changed |= nodes != self.nodes;
        self.nodes = nodes;
        changed
    }

    /// Applies the round; returns whether it brought events or restarted the read.
    fn apply(&mut self, origin: &Origin, round: Round) -> bool {
        let brought = round.restarted || !round.events.is_empty() || !round.signals.is_empty();
        if round.restarted {
            self.state.discard_origin(origin);
            if let NodeSource::Antigravity { tracker } = &mut self.node_source {
                tracker.discard_origin(origin);
            }
        }
        for event in &round.events {
            self.state.apply(origin, event);
        }
        if let NodeSource::Antigravity { tracker } = &mut self.node_source {
            if !round.signals.is_empty() {
                tracker.apply_signals(origin, &round.signals);
            }
        }
        self.state.set_unrecognized(origin, round.unrecognized);
        let key = match origin {
            Origin::Main => None,
            Origin::Subagent(id) => Some(id.clone()),
        };
        self.malformed.insert(key, round.malformed);
        brought
    }
}

/// Readable line for the loss of reading the main transcript: the reason in
/// English, the file name and no stack trace (12.1, 12.3).
fn loss_reason(transcript: &std::path::Path, error: &io::Error) -> String {
    let name = transcript
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| transcript.display().to_string());
    let reason = match error.kind() {
        io::ErrorKind::NotFound => "file not found".to_owned(),
        io::ErrorKind::PermissionDenied => "no read permission".to_owned(),
        _ => error.to_string(),
    };
    format!("session unavailable: {name} ({reason})")
}
