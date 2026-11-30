//! Fold of events into the session state (D5): only what is append-only is
//! accumulated here. What comes from a rewritten file (meta, mtime) is derived in
//! [`crate::tree`] and [`crate::state`].
//!
//! Everything the fold accumulates is labeled by the event's [`Origin`]. That is
//! what allows **discarding a transcript's accumulated data** when the reader
//! signals `restarted`: the file starts over and redelivers every event, so
//! summing them again would duplicate tokens, log and activity.

use crate::agent::{AgentNode, Origin};
use crate::event::{Event, SessionColor, SessionPlatform, Tokens};
use crate::ids::{AgentId, MessageId, SessionId, ToolUseId};
use crate::log::{DEFAULT_CAP, Log, LogKind};
use crate::session::{Turn, session_busy};
use crate::tree::{Call, Tree};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct SessionState {
    session: Option<SessionId>,
    directory: Option<String>,
    git_branch: Option<String>,
    version: Option<String>,
    platform: Option<SessionPlatform>,
    model: Option<String>,
    effort: Option<String>,
    advisor: Option<String>,
    /// Color from `/color`; `None` = the user never chose one.
    session_color: Option<SessionColor>,
    turn: Turn,
    /// Totals per origin; the session total is the sum.
    tokens: HashMap<Origin, Tokens>,
    /// `message.id`s already counted, per origin: consumption is per distinct
    /// message, not per line (D5: summing per line inflates the total ~2.5x).
    seen_messages: HashMap<Origin, HashSet<MessageId>>,
    unrecognized: HashMap<Origin, u64>,
    activity: HashMap<AgentId, u64>,
    calls: HashMap<ToolUseId, Call>,
    log: Log,
}

impl Default for SessionState {
    fn default() -> Self {
        Self::new(DEFAULT_CAP)
    }
}

impl SessionState {
    pub fn new(log_cap: usize) -> Self {
        Self {
            session: None,
            directory: None,
            git_branch: None,
            version: None,
            platform: None,
            model: None,
            effort: None,
            advisor: None,
            session_color: None,
            turn: Turn::new(),
            tokens: HashMap::new(),
            seen_messages: HashMap::new(),
            unrecognized: HashMap::new(),
            activity: HashMap::new(),
            calls: HashMap::new(),
            log: Log::with_cap(log_cap),
        }
    }

    pub fn session(&self) -> Option<&SessionId> {
        self.session.as_ref()
    }
    pub fn directory(&self) -> Option<&str> {
        self.directory.as_deref()
    }
    pub fn git_branch(&self) -> Option<&str> {
        self.git_branch.as_deref()
    }
    /// Tool version, when the transcript records it.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
    /// Platform that produced the observed session, when known.
    pub fn platform(&self) -> Option<SessionPlatform> {
        self.platform
    }
    /// Model of the main session's most recent turn.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }
    pub fn advisor(&self) -> Option<&str> {
        self.advisor.as_deref()
    }
    /// Session color chosen with `/color`; `None` if never chosen.
    pub fn session_color(&self) -> Option<&SessionColor> {
        self.session_color.as_ref()
    }
    pub fn turn(&self) -> &Turn {
        &self.turn
    }
    pub fn log(&self) -> &Log {
        &self.log
    }
    pub fn calls(&self) -> &HashMap<ToolUseId, Call> {
        &self.calls
    }
    pub fn activity(&self) -> &HashMap<AgentId, u64> {
        &self.activity
    }

    /// Session token totals: sum of the origins, each `message.id` once.
    pub fn tokens(&self) -> Tokens {
        self.tokens
            .values()
            .fold(Tokens::ZERO, |total, t| total.saturating_add(*t))
    }

    pub fn tokens_for_origin(&self, origin: &Origin) -> Tokens {
        self.tokens.get(origin).copied().unwrap_or(Tokens::ZERO)
    }

    /// Unrecognized lines, summed across the transcripts.
    pub fn unrecognized(&self) -> u64 {
        self.unrecognized.values().sum()
    }

    /// The counter lives in each reader's translator (and resets with it); here
    /// we only record the current value, without accumulating on top.
    pub fn set_unrecognized(&mut self, origin: &Origin, total: u64) {
        self.unrecognized.insert(origin.clone(), total);
    }

    /// Forgets everything that came from `origin`: the transcript started over
    /// and will redeliver the events from the beginning (`Round::restarted`).
    /// For the main session, this includes what it defines by itself
    /// (identifier, model, turn...).
    pub fn discard_origin(&mut self, origin: &Origin) {
        self.tokens.remove(origin);
        self.seen_messages.remove(origin);
        self.unrecognized.remove(origin);
        self.calls.retain(|_, c| &c.origin != origin);
        self.log.discard_origin(origin);
        match origin {
            Origin::Main => {
                self.session = None;
                self.directory = None;
                self.git_branch = None;
                self.version = None;
                self.platform = None;
                self.model = None;
                self.effort = None;
                self.advisor = None;
                self.session_color = None;
                self.turn = Turn::new();
            }
            Origin::Subagent(id) => {
                self.activity.remove(id);
            }
        }
    }

    /// Applies an event coming from `origin`.
    ///
    /// Only the main session defines identifier, directory, model, effort and
    /// turn: a subagent's prompt and assistant neither open nor close the
    /// session's turn. Tokens and log add up all origins.
    pub fn apply(&mut self, origin: &Origin, event: &Event) {
        let main = *origin == Origin::Main;
        if let Origin::Subagent(id) = origin {
            if !matches!(event, Event::SessionStart { .. }) {
                *self.activity.entry(id.clone()).or_insert(0) += 1;
            }
        }
        if main {
            self.turn.apply(event);
        }
        match event {
            Event::SessionStart {
                session,
                directory,
                git_branch,
                version,
                platform,
                ..
            } => {
                if main {
                    self.session = Some(session.clone());
                    self.directory = directory.clone();
                    self.git_branch = git_branch.clone();
                    self.version = version.clone();
                    self.platform = *platform;
                }
            }
            Event::UserPrompt { timestamp, summary } => {
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::Prompt, summary);
            }
            Event::AssistantTurn {
                timestamp,
                model,
                effort,
                advisor,
                message,
                tokens,
            } => {
                if main {
                    self.model = model.clone();
                    self.effort = effort.clone();
                    self.advisor = advisor.clone();
                }
                self.count(origin, message.as_ref(), tokens.as_ref());
                let text = match model {
                    Some(m) => format!("assistant ({m})"),
                    None => "assistant".to_owned(),
                };
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::Assistant, &text);
            }
            Event::ToolUseStart {
                timestamp,
                name,
                argument,
                message,
                tokens,
                ..
            } => {
                self.count(origin, message.as_ref(), tokens.as_ref());
                // Tool name and, when there is one, the argument preview.
                let text = match argument {
                    Some(a) => format!("{name} {a}"),
                    None => name.clone(),
                };
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::Tool, &text);
            }
            Event::ToolResult {
                timestamp, summary, ..
            } => {
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::Result, summary);
            }
            Event::SubagentStart {
                timestamp,
                tool_use,
                kind,
                description,
                model,
                message,
                tokens,
            } => {
                self.count(origin, message.as_ref(), tokens.as_ref());
                // Only records the call: the node comes from disk and never from here (D3).
                self.calls.insert(
                    tool_use.clone(),
                    Call {
                        origin: origin.clone(),
                        timestamp: *timestamp,
                        kind: kind.clone(),
                        description: description.clone(),
                        model: model.clone(),
                    },
                );
                let text = format!(
                    "subagent {}",
                    description
                        .as_deref()
                        .or(kind.as_deref())
                        .unwrap_or("no description")
                );
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::Agent, &text);
            }
            Event::SubagentEnd { timestamp, .. } => {
                self.log.insert(
                    *timestamp,
                    origin.clone(),
                    LogKind::AgentEnd,
                    "subagent done",
                );
            }
            Event::TurnEnd { timestamp } => {
                self.log
                    .insert(*timestamp, origin.clone(), LogKind::TurnEnd, "turn end");
            }
            Event::SessionColor { session, color } => {
                // LAST-WINS: the last line wins. Claude Code rewrites the
                // `agent-color` line dozens of times (143 identical ones in one
                // session) and here the repetition is harmless. Do NOT dedupe or
                // sum: unlike tokens (repeated `message.id` inflated 2.5x), there
                // is no count to inflate.
                // Only the observed session's line counts; with no known session
                // (still no `SessionStart`) there is no way to check, so ignore.
                if main && self.session.as_ref() == Some(session) {
                    self.session_color = Some(color.clone());
                }
            }
        }
    }

    /// Sums a message's consumption **only once**: the same `message.id`
    /// appears on several lines with the same `usage`. Without a `message.id`
    /// there is no way to deduplicate, and the line counts.
    fn count(&mut self, origin: &Origin, message: Option<&MessageId>, tokens: Option<&Tokens>) {
        let Some(tokens) = tokens else { return };
        if let Some(id) = message {
            if !self
                .seen_messages
                .entry(origin.clone())
                .or_default()
                .insert(id.clone())
            {
                return;
            }
        }
        let total = self.tokens.entry(origin.clone()).or_insert(Tokens::ZERO);
        *total = total.saturating_add(*tokens);
    }

    /// Busy session: open turn (accumulated) and recent transcript (derived).
    pub fn busy(
        &self,
        transcript_mtime: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
        interval: TimeDelta,
    ) -> bool {
        session_busy(&self.turn, transcript_mtime, now, interval)
    }

    /// Agent tree derived this round from the nodes on disk.
    pub fn tree(&self, nodes: &[AgentNode], now: DateTime<Utc>, interval: TimeDelta) -> Tree {
        Tree::build(nodes, &self.calls, &self.activity, now, interval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(s: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
            .single()
            .expect("valid date")
            + TimeDelta::seconds(s)
    }

    fn turn(s: i64, message: &str, output: u64) -> Event {
        Event::AssistantTurn {
            timestamp: t(s),
            model: Some("m".into()),
            effort: Some("high".into()),
            advisor: None,
            message: Some(MessageId::new(message)),
            tokens: Some(Tokens {
                input: 1,
                output,
                cache_read: 0,
                cache_creation: 0,
            }),
        }
    }

    #[test]
    fn same_message_on_several_lines_counts_once() {
        let mut state = SessionState::default();
        for s in 0..3 {
            state.apply(&Origin::Main, &turn(s, "msg_1", 10));
        }
        state.apply(&Origin::Main, &turn(5, "msg_2", 7));
        assert_eq!(
            state.tokens(),
            Tokens {
                input: 2,
                output: 17,
                cache_read: 0,
                cache_creation: 0
            }
        );
    }

    #[test]
    fn subagent_neither_opens_turn_nor_sets_session_model() {
        let mut state = SessionState::default();
        let sub = Origin::Subagent(AgentId::new("a1"));
        state.apply(&sub, &turn(0, "msg_a", 3));
        assert!(!state.turn().open());
        assert_eq!(state.model(), None);
        assert_eq!(state.tokens().output, 3, "but the consumption counts");
        assert_eq!(state.activity().get(&AgentId::new("a1")), Some(&1));
    }

    #[test]
    fn discard_origin_resets_its_accumulated_data_and_only_its() {
        let mut state = SessionState::default();
        let sub = Origin::Subagent(AgentId::new("a1"));
        state.apply(&Origin::Main, &turn(0, "msg_p", 5));
        state.apply(&sub, &turn(1, "msg_a", 3));
        state.discard_origin(&Origin::Main);
        assert_eq!(state.tokens().output, 3);
        assert_eq!(state.model(), None);
        assert_eq!(state.log().len(), 1);
        // Redelivery: counted again, without duplicating.
        state.apply(&Origin::Main, &turn(0, "msg_p", 5));
        assert_eq!(state.tokens().output, 8);
    }

    fn start(id: &str) -> Event {
        Event::SessionStart {
            timestamp: t(0),
            session: SessionId::new(id),
            directory: None,
            git_branch: None,
            version: None,
            platform: Some(SessionPlatform::ClaudeCode),
        }
    }

    fn color(id: &str, name: &str) -> Event {
        Event::SessionColor {
            session: SessionId::new(id),
            color: SessionColor::from_name(name),
        }
    }

    #[test]
    fn from_name_table() {
        use SessionColor::*;
        let cases = [
            ("red", Red),
            ("blue", Blue),
            ("green", Green),
            ("yellow", Yellow),
            ("purple", Purple),
            ("orange", Orange),
            ("pink", Pink),
            ("cyan", Cyan),
            ("default", Default),
            ("chartreuse", Unknown("chartreuse".into())),
            ("Pink", Unknown("Pink".into())),
            ("", Unknown(String::new())),
        ];
        for (name, expected) in cases {
            assert_eq!(SessionColor::from_name(name), expected, "{name:?}");
        }
    }

    #[test]
    fn session_color_starts_with_no_choice() {
        assert_eq!(SessionState::default().session_color(), None);
    }

    #[test]
    fn session_color_last_wins_and_repetition_is_harmless() {
        let mut e = SessionState::default();
        e.apply(&Origin::Main, &start("s1"));
        for _ in 0..143 {
            e.apply(&Origin::Main, &color("s1", "pink"));
        }
        assert_eq!(e.session_color(), Some(&SessionColor::Pink));
        e.apply(&Origin::Main, &color("s1", "cyan"));
        e.apply(&Origin::Main, &color("s1", "default"));
        assert_eq!(e.session_color(), Some(&SessionColor::Default));
        e.apply(&Origin::Main, &color("s1", "red"));
        assert_eq!(e.session_color(), Some(&SessionColor::Red));
    }

    #[test]
    fn unknown_session_color_stays_visible() {
        let mut e = SessionState::default();
        e.apply(&Origin::Main, &start("s1"));
        e.apply(&Origin::Main, &color("s1", "chartreuse"));
        assert_eq!(
            e.session_color(),
            Some(&SessionColor::Unknown("chartreuse".into()))
        );
    }

    #[test]
    fn color_from_another_session_is_ignored() {
        let mut e = SessionState::default();
        e.apply(&Origin::Main, &start("s1"));
        e.apply(&Origin::Main, &color("s1", "green"));
        e.apply(&Origin::Main, &color("other", "red"));
        assert_eq!(e.session_color(), Some(&SessionColor::Green));
        let mut empty = SessionState::default();
        empty.apply(&Origin::Main, &start("s1"));
        empty.apply(&Origin::Main, &color("other", "red"));
        assert_eq!(empty.session_color(), None);
    }

    #[test]
    fn session_color_disappears_when_the_main_origin_is_discarded() {
        let mut e = SessionState::default();
        e.apply(&Origin::Main, &start("s1"));
        e.apply(&Origin::Main, &color("s1", "blue"));
        e.discard_origin(&Origin::Main);
        assert_eq!(e.session_color(), None);
    }

    #[test]
    fn session_color_does_not_open_turn() {
        let mut e = SessionState::default();
        e.apply(&Origin::Main, &start("s1"));
        e.apply(&Origin::Main, &color("s1", "blue"));
        assert!(!e.turn().open());
    }

    #[test]
    fn platform_is_set_by_main_and_cleared_on_discard() {
        let mut e = SessionState::default();
        assert_eq!(e.platform(), None);
        let agy = Event::SessionStart {
            timestamp: t(0),
            session: SessionId::new("s1"),
            directory: Some("/proj".into()),
            git_branch: None,
            version: None,
            platform: Some(SessionPlatform::Antigravity),
        };
        e.apply(&Origin::Subagent(AgentId::new("a1")), &agy);
        assert_eq!(e.platform(), None, "subagent does not set session platform");
        e.apply(&Origin::Main, &agy);
        assert_eq!(e.platform(), Some(SessionPlatform::Antigravity));
        e.discard_origin(&Origin::Main);
        assert_eq!(e.platform(), None);
    }
}
