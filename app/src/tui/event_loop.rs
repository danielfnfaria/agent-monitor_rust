//! `draw` policy and the animation tick scheduler (D2, D3; 9.3).
//!
//! The **decision** to draw lives here, pure and with the clock injected
//! (`now` is a `Duration` since any monotonic origin). The real
//! loop (13.x) only calls it on each cycle, after reading keys and polling.
//!
//! Two sources of frames, with different rules (D3):
//! - **change** (new data, resize, key): draws **in the same
//!   cycle**, without waiting for a tick. The natural ceiling is the polling (200 ms);
//! - **animation**: the tick only exists when there is work — the session busy or
//!   some agent running —, at `1/N` s.
//!
//! The frame rate limits the animation, **not** the latency of a change.
//!
//! [`run`] is the single loop that owns the terminal (13.2, finding 14): it waits for a
//! key or resize with a deadline equal to the next due time (poll
//! or tick), polls, decides through the [`Policy`] and draws. There is no thread or
//! timer: nothing outlives the screen. Everything that is an outside effect comes in through the
//! [`Environment`] trait, so the loop runs without a TTY or a real clock.

use super::config::{Config, MAX_FRAME_RATE, MIN_FRAME_RATE};
use super::console::{self, Console, Effect};
use super::cpu_meter::{Meter, indicator_text};
use super::divider::{Divider, Geometry, Gesture, LIMITS};
use super::draw::draw_with_gfx;
use super::keys::{Action, Input as KeyInput, step};
use super::layout::{LogAnchor, Snapshot, View, layout};
use super::term_gfx::GfxSession;
use super::theme::Theme;
use crate::observer::Observer;
use crate::polling::Poller;
use chrono::{DateTime, Utc};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use domain::{Counts, SessionColor};
use ratatui::Terminal;
use ratatui::backend::Backend;
use std::io;
use std::time::Duration;

/// Pure policy: draws if any of the four things happened.
pub fn should_draw(changed: bool, resized: bool, key: bool, animation_tick: bool) -> bool {
    changed || resized || key || animation_tick
}

/// Is there work to show in motion? The session busy or at least one running
/// agent: whoever works moves on screen, be it the session or an agent. The
/// key is the same `(Counts, busy)` that the loop already reads each cycle.
pub fn has_work((counts, busy): (Counts, bool)) -> bool {
    busy || counts.running > 0
}

/// Scheduler of the animation tick. There is a tick only while there is work (see
/// [`has_work`]).
#[derive(Debug, Clone)]
pub struct Scheduler {
    period: Duration,
    rate: u32,
    /// Next due time; `None` while there is no work.
    next: Option<Duration>,
    /// Animation frame: it is the snapshot's `tick`.
    tick: u64,
}

impl Scheduler {
    /// `rate` in frames per second; outside `[MIN_FRAME_RATE, MAX_FRAME_RATE]` it is
    /// brought inside (the configuration already rejects the invalid with a warning,
    /// this is only the safety net).
    pub fn new(rate: u32) -> Self {
        let rate = rate.clamp(MIN_FRAME_RATE, MAX_FRAME_RATE);
        Self {
            period: Duration::from_nanos(1_000_000_000 / u64::from(rate)),
            rate,
            next: None,
            tick: 0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn period(&self) -> Duration {
        self.period
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Is there an overdue animation tick? With work, the first falls due one period
    /// after it starts; without work, there is no tick and the scheduler forgets
    /// the deadline. A large delay does not fire a burst: the next deadline counts
    /// from `now`.
    pub fn advance(&mut self, now: Duration, work: bool) -> bool {
        if !work {
            self.next = None;
            return false;
        }
        let deadline = *self.next.get_or_insert(now + self.period);
        if now < deadline {
            return false;
        }
        self.tick += 1;
        let following = deadline + self.period;
        self.next = Some(if following > now {
            following
        } else {
            now + self.period
        });
        true
    }

    /// How long until the next tick: it is what the loop uses as the limit of the
    /// `poll`, together with the next polling. `None` = nothing animating.
    pub fn deadline(&self, now: Duration) -> Option<Duration> {
        self.next.map(|p| p.saturating_sub(now))
    }
}

/// Translates a `crossterm` mouse event: only the left button (press,
/// drag, release) matters; scrolling, movement and other buttons are ignored.
/// The column does not count: the divider is a whole line.
pub fn translate_mouse(m: MouseEvent) -> Option<KeyInput> {
    let gesture = match m.kind {
        MouseEventKind::Down(MouseButton::Left) => Gesture::Pressed,
        MouseEventKind::Drag(MouseButton::Left) => Gesture::Dragged,
        MouseEventKind::Up(MouseButton::Left) => Gesture::Released,
        _ => return None,
    };
    Some(KeyInput::Mouse {
        gesture,
        line: m.row,
    })
}

/// What the loop knows on each cycle.
#[derive(Debug, Clone, Copy)]
pub struct CycleInput<'a> {
    pub now: Duration,
    /// `Observer::revision()`.
    pub revision: u64,
    /// `Observer::time_key(now)`: what changes only with the clock.
    pub time_key: (Counts, bool),
    /// CPU indicator text: changing the displayed text counts as a change.
    pub cpu_text: &'a str,
    pub resized: bool,
    pub key: bool,
}

/// Decision of a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub draw: bool,
    /// Something displayed changed (revision, time key or CPU text).
    pub changed: bool,
    /// An animation tick fell due in this cycle.
    pub animation: bool,
    /// Tick to pass to the snapshot.
    pub tick: u64,
}

/// The "changed" key plus the scheduler. Keeps what was seen in the last
/// cycle; assumes the caller draws when `draw` is true.
///
/// The "changed" key is **composite**: the `Observer` revision (log, tokens,
/// unrecognized, nodes, failures) plus `(Counts, busy)` (what changes only
/// with time) plus the CPU indicator text. The `Log` revision alone
/// would freeze the screen with tokens, counts or warnings changing (finding 8).
#[derive(Debug, Clone)]
pub struct Policy {
    scheduler: Scheduler,
    revision: Option<u64>,
    time_key: Option<(Counts, bool)>,
    cpu_text: Option<String>,
}

impl Policy {
    pub fn new(rate: u32) -> Self {
        Self {
            scheduler: Scheduler::new(rate),
            revision: None,
            time_key: None,
            cpu_text: None,
        }
    }

    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    pub fn decide(&mut self, e: CycleInput<'_>) -> Decision {
        // The first cycle has not seen anything yet: draws.
        let changed = self.revision != Some(e.revision)
            || self.time_key != Some(e.time_key)
            || self.cpu_text.as_deref() != Some(e.cpu_text);
        self.revision = Some(e.revision);
        self.time_key = Some(e.time_key);
        if self.cpu_text.as_deref() != Some(e.cpu_text) {
            self.cpu_text = Some(e.cpu_text.to_owned());
        }
        let animation = self.scheduler.advance(e.now, has_work(e.time_key));
        Decision {
            draw: should_draw(changed, e.resized, e.key, animation),
            changed,
            animation,
            tick: self.scheduler.tick(),
        }
    }
}

/// The world outside the loop: clock and input. The real implementation lives in
/// `terminal`; the tests use a virtual clock.
pub trait Environment {
    /// Monotonic clock, as elapsed time since any origin.
    fn now(&self) -> Duration;
    /// The wall-clock instant that the snapshot displays.
    fn now_utc(&self) -> DateTime<Utc>;
    /// Waits up to `limit` for an input. `None` = the deadline expired (or the
    /// awaited event is of no interest to the panel).
    fn wait(&mut self, limit: Duration) -> io::Result<Option<KeyInput>>;
    /// Termination signal received (`SIGINT`, `SIGTERM`, `SIGHUP`), if any.
    fn signal(&self) -> Option<i32> {
        None
    }
}

/// What the loop needs to know besides the data.
#[derive(Debug, Clone)]
pub struct Parameters {
    pub frame_rate: u32,
    pub theme: Theme,
    /// Configuration messages to show in the footer.
    pub config_warnings: Vec<String>,
    /// Initial view state (defaults from `[view]` in `config.toml`).
    pub initial_view: View,
}

impl Parameters {
    /// Builds loop parameters from a resolved [`Config`].
    pub fn from_config(config: Config) -> Self {
        let initial_view = config.initial_view();
        Self {
            frame_rate: config.frame_rate,
            theme: config.theme,
            config_warnings: config.warnings.into_iter().map(|w| w.message).collect(),
            initial_view,
        }
    }
}

/// How the loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Process exit code: 0 when quitting by shortcut.
    pub code: i32,
    /// How many times `draw` was called in this run.
    pub draws: u64,
    /// The same draws and the loop's clock time, split by the state of the
    /// session in the cycle in which they occurred (`--stats`, 15.1).
    pub busy: Regime,
    pub idle: Regime,
    /// Graph height chosen with the divider (mouse or keyboard); `None` if
    /// the user never moved it. Valid only for this run (D-f).
    pub graph_height: Option<u16>,
}

/// Draws and clock time spent in a regime (session busy or idle).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Regime {
    pub draws: u64,
    pub time: Duration,
}

impl Regime {
    /// Draws per second; `None` when the regime lasted no time.
    pub fn draws_per_second(&self) -> Option<f64> {
        (!self.time.is_zero()).then(|| self.draws as f64 / self.time.as_secs_f64())
    }
}

/// Charges to `busy` or to `idle` the time between `since` and `up_to`.
fn charge(busy: &mut Regime, idle: &mut Regime, was_busy: bool, since: Duration, up_to: Duration) {
    let r = if was_busy { busy } else { idle };
    r.time += up_to.saturating_sub(since);
}

fn log_anchor_of(observer: &Observer) -> Option<LogAnchor> {
    observer.state().log().entries().last().map(|e| LogAnchor {
        moment: e.timestamp,
        seq: e.seq,
    })
}

fn draw_error(e: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::other(e)
}

/// Runs the panel until the user quits (code 0) or a termination signal
/// arrives (code `128 + signal`). A draw or wait error is propagated;
/// a transcript read error is **not**: it becomes a warning on screen (12.x).
pub fn run<B, A, L>(
    terminal: &mut Terminal<B>,
    environment: &mut A,
    poller: &mut Poller,
    observer: &mut Observer,
    meter: &mut Meter<L>,
    parameters: &Parameters,
) -> io::Result<Outcome>
where
    B: Backend,
    B::Error: std::error::Error + Send + Sync + 'static,
    A: Environment,
    L: FnMut() -> Option<Duration>,
{
    run_with_gfx::<B, A, L, io::Sink>(
        terminal,
        environment,
        poller,
        observer,
        meter,
        parameters,
        None,
    )
}

/// Runs the panel with an optional inline terminal graphics session (`Kitty` / `iTerm2`).
pub fn run_with_gfx<B, A, L, W>(
    terminal: &mut Terminal<B>,
    environment: &mut A,
    poller: &mut Poller,
    observer: &mut Observer,
    meter: &mut Meter<L>,
    parameters: &Parameters,
    mut gfx: Option<&mut GfxSession<W>>,
) -> io::Result<Outcome>
where
    B: Backend,
    B::Error: std::error::Error + Send + Sync + 'static,
    A: Environment,
    L: FnMut() -> Option<Duration>,
    W: io::Write,
{
    let mut policy = Policy::new(parameters.frame_rate);
    // Calm 2 Hz (every 500ms) ticker for the idle liveness indicator (`z  ` -> `z. ` -> `z..`)
    // rendered beside the corner provider logo in `boxes_only` mode.
    let mut idle_logo_scheduler = Scheduler::new(2);
    let mut corner_logo_shown = true;
    let mut view = parameters.initial_view;
    let mut draws = 0u64;
    let mut busy = Regime::default();
    let mut idle = Regime::default();
    // State and instant of the previous cycle: the time elapsed until the next
    // cycle (or until exit) is charged to the regime the session was in.
    // Before the first cycle only the instant is known; the state is the one from the
    // first cycle.
    let start = environment.now();
    let mut previous: (Duration, Option<bool>) = (start, None);
    let mut next_poll = environment.now() + poller.interval();
    let mut resized = false;
    let mut key = false;
    let mut divider = Divider::default();
    let mut geometry: Option<Geometry> = None;
    let mut console = Console::default();
    // Color chosen in the console: overrides the transcript's for this run only (D-f).
    let mut color_override: Option<SessionColor> = None;

    loop {
        if let Some(signal) = environment.signal() {
            if let Some(session) = gfx.as_deref_mut() {
                let _ = session.clear_all();
            }
            if let (since, Some(was)) = previous {
                charge(&mut busy, &mut idle, was, since, environment.now());
            }
            return Ok(Outcome {
                code: 128 + signal,
                draws,
                busy,
                idle,
                graph_height: divider.chosen(),
            });
        }
        let now = environment.now();
        if now >= next_poll {
            observer.update_result(poller.poll());
            next_poll = now + poller.interval();
        }
        let utc = environment.now_utc();
        let cpu = meter.sample(now);
        let cpu_text = indicator_text(cpu);
        let time_key = observer.time_key(utc);
        let busy_now = time_key.1;
        let decision = policy.decide(CycleInput {
            now,
            revision: observer.revision(),
            time_key,
            cpu_text: &cpu_text,
            resized,
            key,
        });
        let has_provider = super::layout::has_provider_brand(
            observer.state().platform(),
            observer.state().model(),
        );
        let idle_logo_active =
            view.boxes_only && !has_work(time_key) && has_provider && corner_logo_shown;
        let idle_logo_tick = idle_logo_scheduler.advance(now, idle_logo_active);
        resized = false;
        key = false;
        let (before, was_busy) = previous;
        charge(
            &mut busy,
            &mut idle,
            was_busy.unwrap_or(busy_now),
            before,
            now,
        );
        previous = (now, Some(busy_now));

        if decision.draw || idle_logo_tick {
            let snapshot =
                Snapshot::from_observer(observer, parameters.theme.clone(), view, utc, cpu)
                    .with_tick(decision.tick)
                    .with_config_warnings(parameters.config_warnings.clone())
                    .with_graph_height(divider.chosen())
                    .with_console(console.clone())
                    .with_color_override(color_override.clone());
            let suppress_pixel_sprites = gfx.as_deref().is_some_and(GfxSession::is_active);
            let mut viewport = (0u16, 0u16);
            let mut frame_style = None;
            let mut sprite_placements = Vec::new();
            let mut drawn_corner_logo = false;
            terminal
                .draw(|term_frame| {
                    let area = term_frame.area();
                    viewport = (area.width, area.height);
                    let frame = layout(&snapshot, area.width, area.height);
                    geometry = Geometry::from_frame(&frame);
                    frame_style = Some((frame.text, frame.background));
                    drawn_corner_logo = frame.corner_logo.is_some();
                    if suppress_pixel_sprites {
                        sprite_placements = frame.graph.sprite_placements.clone();
                        if let Some(logo) = &frame.corner_logo {
                            sprite_placements.push(logo.sprite_placement);
                        }
                    }
                    draw_with_gfx(term_frame, &frame, suppress_pixel_sprites);
                })
                .map_err(draw_error)?;
            corner_logo_shown = drawn_corner_logo;
            if !corner_logo_shown {
                idle_logo_scheduler.advance(now, false);
            } else if view.boxes_only
                && !has_work(time_key)
                && idle_logo_scheduler.deadline(now).is_none()
            {
                idle_logo_scheduler.advance(now, true);
            }
            if let Some(session) = gfx.as_deref_mut() {
                let placements = if view.help {
                    &[][..]
                } else {
                    sprite_placements.as_slice()
                };
                session.sync_with_style(viewport, frame_style, placements)?;
            }
            draws += 1;
            if busy_now {
                busy.draws += 1;
            } else {
                idle.draws += 1;
            }
            #[cfg(feature = "panic-test")]
            if std::env::var_os("AGENT_MONITOR_PANIC_TEST").is_some() {
                panic!("forced panic (feature panic-test)");
            }
        }

        // The deadline is the nearest between the polling and any active animation tick.
        let now = environment.now();
        let mut limit = next_poll.saturating_sub(now);
        if let Some(tick) = policy.scheduler().deadline(now) {
            limit = limit.min(tick);
        }
        if let Some(tick) = idle_logo_scheduler.deadline(now) {
            limit = limit.min(tick);
        }
        let mut event = environment.wait(limit)?;
        // Quitting by shortcut and quitting from inside the console (Ctrl+C) take the
        // same way out: one exit, one piece of regime accounting.
        let mut quit = false;
        while let Some(touch) = event {
            if matches!(touch, KeyInput::Resized { .. }) {
                resized = true;
            }
            match (console.is_open(), touch) {
                // With the console open there is no shortcut: the key is text (`q`
                // types a q). The mouse and the resize follow the usual way, so the
                // divider goes on working.
                (true, KeyInput::Key { key: typed, ctrl }) => {
                    let (new, effect) = console::step(console.clone(), typed, ctrl);
                    key |= new != console;
                    console = new;
                    match effect {
                        Effect::SetColor(chosen) => {
                            color_override = chosen;
                            key = true;
                        }
                        Effect::Quit => quit = true,
                        Effect::Nothing => {}
                    }
                }
                _ => {
                    let (new, action) = step(view, log_anchor_of(observer), touch);
                    // A key with no shortcut does not change the view and therefore does not redraw.
                    key |= new != view;
                    view = new;
                    if action == Action::OpenConsole {
                        console = Console::open();
                        key = true;
                    }
                    // Divider (mouse or keyboard). Only a change of the effective height
                    // asks for a frame, and the whole burst is drained in this `while` before
                    // going back to the top: at most one draw per cycle (D-e). With no frame
                    // drawn yet there is no geometry, and the input is ignored.
                    // In boxes-only mode there is no graph/log divider on screen; preserve
                    // the user's previous divider choice untouched for when they exit.
                    if view.boxes_only {
                        divider.cancel_drag();
                    } else if let Some(geo) = geometry {
                        key |= match (touch, action) {
                            (KeyInput::Mouse { gesture, line }, _) => {
                                divider.gesture(gesture, line, geo, LIMITS)
                            }
                            (_, Action::MoveDivider(delta)) => divider.move_by(delta, geo, LIMITS),
                            _ => false,
                        };
                    }
                    if action == Action::Quit {
                        quit = true;
                    }
                }
            }
            if quit {
                if let Some(session) = gfx.as_deref_mut() {
                    let _ = session.clear_all();
                }
                charge(
                    &mut busy,
                    &mut idle,
                    busy_now,
                    previous.0,
                    environment.now(),
                );
                return Ok(Outcome {
                    code: 0,
                    draws,
                    busy,
                    idle,
                    graph_height: divider.chosen(),
                });
            }
            event = environment.wait(Duration::ZERO)?;
        }
    }
}
