//! Terminal guard (alternate screen, raw mode, cursor, mouse capture) and
//! `panic hook` (D9, 13.3).
//!
//! Exiting without restoring leaves the user's terminal broken (no echo, no
//! cursor, stuck in the alternate screen, or spitting out an escape on every mouse
//! movement if the capture leaks), which is worse than any panel failure. Mouse
//! capture is turned on at entry and turned off in the same restore sequence
//! (the first thing in it), so it holds on all the paths below, not one more. That is why restoration holds on the handled paths: normal exit
//! (`Drop` of the [`Guard`]), propagated error (the same `Drop`), panic (the `panic
//! hook` restores **before** the message is printed, so it lands on the
//! normal terminal) and termination signals (`SIGINT`, `SIGTERM`, `SIGHUP`, which
//! the loop sees as a requested exit; `Ctrl+C` in raw mode already arrives as a key).
//! `SIGTSTP` and `SIGQUIT` sent from outside (`kill`) are **not** handled: with
//! raw mode `ISIG` is off and the keyboard does not generate them, so the risk is
//! residual, but the terminal can be left broken if someone sends them.
//!
//! The writer is injectable for the in-process test; the real terminal is
//! `stdout`, and only it turns on raw mode.

use super::event_loop::Environment;
use super::keys::{Input, Key};
use chrono::{DateTime, Utc};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use std::io::{self, Stdout, Write};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// Turns mouse capture on: identical to `crossterm::event::EnableMouseCapture`'s
/// (a test checks), written by hand so the guard has a single sequence to emit.
pub const MOUSE_CAPTURE_ON_SEQUENCE: &str =
    "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1015h\x1b[?1006h";

/// Turns mouse capture off: the inverse of the previous one, in reverse order (identical
/// to `DisableMouseCapture`'s).
pub const MOUSE_CAPTURE_OFF_SEQUENCE: &str =
    "\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l";

/// Alternate screen on, cursor hidden and mouse capture on.
pub const ENTER_SEQUENCE: &str = concat!(
    "\x1b[?1049h\x1b[?25l",
    "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1015h\x1b[?1006h"
);

/// Mouse capture off, style reset, cursor back and normal screen.
/// The turn-off comes first: no active capture is ever left behind with the screen already normal.
pub const RESTORE_SEQUENCE: &str = concat!(
    "\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l",
    "\x1b[0m\x1b[?25h\x1b[?1049l"
);

pub fn write_restore(writer: &mut impl Write) -> io::Result<()> {
    writer.write_all(RESTORE_SEQUENCE.as_bytes())?;
    writer.flush()
}

/// The real terminal is in panel mode (alternate screen and raw) and has not been
/// restored yet. It is what the `panic hook` consults: it does not have the guard at hand.
static PANEL_ACTIVE: AtomicBool = AtomicBool::new(false);
/// True once Kitty Graphics Protocol images/placements have been emitted on the
/// real terminal so panic/signal cleanup deletes them before leaving alt-screen.
static KITTY_GFX_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Marks that Kitty Graphics Protocol images/placements have been emitted.
pub fn mark_kitty_gfx_active() {
    KITTY_GFX_ACTIVE.store(true, Ordering::SeqCst);
}

/// Clears the Kitty Graphics Protocol active flag after explicit cleanup.
pub fn clear_kitty_gfx_active() {
    KITTY_GFX_ACTIVE.store(false, Ordering::SeqCst);
}

/// Restores the **real** terminal if the panel took it; idempotent. Errors are
/// swallowed: here we only try our best, in a panic context.
pub fn restore_real_terminal() {
    if PANEL_ACTIVE.swap(false, Ordering::SeqCst) {
        let mut out = io::stdout();
        if KITTY_GFX_ACTIVE.swap(false, Ordering::SeqCst) {
            let _ = out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\");
        }
        let _ = write_restore(&mut out);
        let _ = disable_raw_mode();
    }
}

/// Owner of the terminal's global state: enters in the constructor, restores in `Drop`.
pub struct Guard<W: Write> {
    writer: W,
    /// Controls raw mode (the real terminal only).
    raw: bool,
    /// Real terminal: restoration goes through the global flag.
    real: bool,
    active: bool,
}

impl<W: Write> Guard<W> {
    /// Guard with an injected writer, with no raw mode and no global state: it serves the
    /// in-process test.
    pub fn with_writer(mut writer: W) -> io::Result<Self> {
        writer.write_all(ENTER_SEQUENCE.as_bytes())?;
        writer.flush()?;
        Ok(Self {
            writer,
            raw: false,
            real: false,
            active: true,
        })
    }

    /// Restores now (idempotent): it is what `Drop` calls.
    pub fn restore(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        if self.real {
            restore_real_terminal();
            return;
        }
        let _ = write_restore(&mut self.writer);
        if self.raw {
            let _ = disable_raw_mode();
        }
    }
}

impl Guard<Stdout> {
    /// Takes the real terminal: raw mode, alternate screen, cursor hidden.
    pub fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        PANEL_ACTIVE.store(true, Ordering::SeqCst);
        let mut out = io::stdout();
        let input = out
            .write_all(ENTER_SEQUENCE.as_bytes())
            .and_then(|()| out.flush());
        let guard = Self {
            writer: out,
            raw: true,
            real: true,
            active: true,
        };
        // With the guard already built, a failure here also restores (in `Drop`).
        input?;
        Ok(guard)
    }
}

impl<W: Write> Drop for Guard<W> {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Installs a `panic hook` that calls `restorer` and only then `message`
/// (by default, the previous hook, which prints the message and the backtrace).
/// Both are parameters so the test can observe the order.
pub fn install_hook_with<R, M>(restorer: R, message: M)
where
    R: Fn() + Send + Sync + 'static,
    M: Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync + 'static,
{
    std::panic::set_hook(Box::new(move |info| {
        restorer();
        message(info);
    }));
}

/// The production hook: restores the real terminal and then lets the previous hook
/// print the message.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    install_hook_with(restore_real_terminal, move |info| previous(info));
}

// ---------------------------------------------------------------- signals

static SIGNAL_RECEIVED: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(signal: libc::c_int) {
    // Only an atomic store: it is what a signal handler can safely do.
    SIGNAL_RECEIVED.store(signal, Ordering::SeqCst);
}

/// Termination signals become a flag that the loop reads every cycle; this way the
/// exit goes through the guard's `Drop` instead of killing the process midway.
pub fn install_signal_handlers() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: `on_signal` is `extern "C"` and async-signal-safe.
        unsafe {
            libc::signal(signal, on_signal as *const () as libc::sighandler_t);
        }
    }
}

// ---------------------------------------------------------------- real environment

/// Translates a `crossterm` event; whatever the panel does not use becomes `None`.
pub fn translate(event: Event) -> Option<Input> {
    match event {
        Event::Key(k) if matches!(k.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
            let key = match k.code {
                KeyCode::Char(c) => Key::Char(c),
                KeyCode::Esc => Key::Esc,
                // The console reads these two; outside it they are keys with no shortcut.
                KeyCode::Enter => Key::Enter,
                KeyCode::Backspace => Key::Backspace,
                _ => Key::Other,
            };
            Some(Input::Key {
                key,
                ctrl: k.modifiers.contains(KeyModifiers::CONTROL),
            })
        }
        Event::Resize(width, height) => Some(Input::Resized { width, height }),
        // Mouse capture is turned on by the guard; the gesture on the divider
        // comes in through here. Without this arm the event would be discarded and the
        // divider would only respond to the keyboard.
        Event::Mouse(m) => super::event_loop::translate_mouse(m),
        _ => None,
    }
}

/// The loop's environment over the real terminal and the real clock.
pub struct RealEnvironment {
    start: Instant,
}

impl RealEnvironment {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for RealEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl Environment for RealEnvironment {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn now_utc(&self) -> DateTime<Utc> {
        crate::observer::now()
    }

    fn wait(&mut self, limit: Duration) -> io::Result<Option<Input>> {
        if event::poll(limit)? {
            Ok(translate(event::read()?))
        } else {
            Ok(None)
        }
    }

    fn signal(&self) -> Option<i32> {
        match SIGNAL_RECEIVED.load(Ordering::SeqCst) {
            0 => None,
            s => Some(s),
        }
    }
}
