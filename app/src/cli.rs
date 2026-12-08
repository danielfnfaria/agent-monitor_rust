//! `agent-monitor` command line (14.1): argument parsing and help text. Pure
//! function: does not read the environment nor touch disk, so the unit tests
//! cover everything without spawning a process.

use crate::discovery::{Request, SourceChoice};
use crate::headless;
use crate::tui::config::{DEFAULT_FRAME_RATE, MAX_FRAME_RATE, MIN_FRAME_RATE};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const NAME: &str = "agent-monitor";

/// Usage summary: goes to `stderr` along with the argument error (code 2).
pub const USAGE: &str = "usage: agent-monitor [--auto] [--source auto|claude|antigravity|opencode] [--file PATH | --session ID | --project DIR] [--root DIR] [--stats] [TARGET]\n       agent-monitor --headless [--auto] [--source auto|claude|antigravity|opencode] [--duration S] [--interval MS] [--no-recompute] [--quiet] [TARGET]\n       agent-monitor --help | --version";

/// What the user asked for.
#[derive(Debug, Clone)]
pub enum Command {
    Help,
    Version,
    /// Opens the panel (the main command). The `bool` is `--stats`.
    Panel(Target, bool),
    /// Mode without a panel: prints a summary per round.
    Headless(Target, headless::Config),
}

/// Which session to observe.
#[derive(Debug, Clone)]
pub struct Target {
    pub request: Request,
    /// Explicit root directory (`--root`); `None` uses `$HOME/.claude` and `$HOME/.gemini/antigravity-cli`.
    pub root: Option<PathBuf>,
    /// Which session source(s) to search (`--source`).
    pub source: SourceChoice,
    /// Auto-detect active source and best matching session for the current directory (`--auto`).
    pub auto: bool,
}

pub fn help_text() -> String {
    format!(
        "agent-monitor {version}: read-only terminal panel for a Claude Code,\n\
         Antigravity CLI, or OpenCode session and its sub-agents.\n\
         \n\
         {USAGE}\n\
         \n\
         TARGET (optional): path of a .jsonl transcript / opencode.db, or a session identifier.\n\
         Without a target, observes the most recent session of the current directory.\n\
         \n\
         Target options:\n\
         \x20 --auto          automatically detect the active source and best matching session for\n\
         \x20                 the current directory (or --project) and attach immediately\n\
         \x20 --source KIND   session source: auto (default), claude, antigravity, or opencode\n\
         \x20 --file PATH     .jsonl transcript or opencode.db to observe\n\
         \x20 --session ID    session identifier\n\
         \x20 --project DIR   working path of the project (its most recent session)\n\
         \x20 --root DIR      data directory (default: $HOME/.claude, $HOME/.gemini/antigravity-cli, $HOME/.local/share/opencode); only read\n\
         \n\
         Headless mode (no panel; prints a summary per round and the CPU measurement):\n\
         \x20 --headless          enables headless mode\n\
         \x20 --duration S        observation duration, in seconds (default: 10)\n\
         \x20 --interval MS       polling interval, in milliseconds (default: 200)\n\
         \x20 --no-recompute     skips the derived state, to measure the cost of recalculation\n\
         \x20 --quiet        only the final summary\n\
         \n\
         Panel measurement:\n\
         \x20 --stats      on exit, after restoring the terminal, prints to stderr a\n\
         \x20                    line with the panel's average CPU (percentage of one core, from\n\
         \x20                    getrusage ÷ wall time), the window in seconds and the draws\n\
         \x20                    per regime (busy and idle). Does not count the initial load; without\n\
         \x20                    the option, nothing is printed.\n\
         \n\
         Other:\n\
         \x20 -h, --help          shows this help\n\
         \x20 --version           shows the version\n\
         \n\
         Panel shortcuts (no other key does anything; the panel sends nothing to the session):\n\
         \x20 q, Esc, Ctrl+C     quits\n\
         \x20 p                  pauses or resumes the log scrolling\n\
         \x20 b                  toggles boxes-only view (default on; hides logs, centers vertically)\n\
         \x20 l                  toggles session name on the top border (default on)\n\
         \x20 a, s, d            aligns boxes left, center, or right\n\
         \x20 ?                  shows or hides the shortcuts help\n\
         \n\
         Title bar: `cpu N.N%` is the cost of the observer itself, as a percentage of one\n\
         core (100% = one whole core); `cpu unknown` when the measurement does not exist.\n\
         \n\
         The panel requires an interactive terminal; without one, it refuses to open (use --headless).\n\
         \n\
         Configuration (optional): <configuration directory>/agent-monitor/config.toml, where the\n\
         directory is $XDG_CONFIG_HOME, or $HOME/.config if it is not set.\n\
         \x20 frame_rate = N     animation frames per second, from {min} to {max}; default {default}.\n\
         \x20                    Limits only the animation: new data appears without waiting for the frame.\n\
         \x20 [view]             initial view: boxes_only = true, align = \"left\"|\"center\"|\"right\",\n\
         \x20                    border_info = true, bars = false.\n\
         \x20 theme = \"name\"     active theme, defined in [themes.name]\n\
         \x20 [themes.name]      colors: text, background, border, opus, sonnet, haiku, gemini_pro,\n\
         \x20                    gemini_flash, gemini, unknown, running, done, error, arrow, session,\n\
         \x20                    effort, dim, bar_background, bar_claude, bar_antigravity, bar_opencode, bar_text.\n\
         \x20                    Without a theme, the panel inherits the terminal's colors (the title\n\
         \x20                    bar uses magenta for Claude, blue for Gemini/Antigravity, green for\n\
         \x20                    OpenCode, and the status bar uses black). For an exact shade, declare it:\n\
         \x20                    bar_background = \"#232330\" (hexadecimal is accepted).\n",
        version = env!("CARGO_PKG_VERSION"),
        min = MIN_FRAME_RATE,
        max = MAX_FRAME_RATE,
        default = DEFAULT_FRAME_RATE,
    )
}

pub fn version_text() -> String {
    format!("{NAME} {}", env!("CARGO_PKG_VERSION"))
}

/// Interprets the arguments (without the program name). The error is the full
/// message, already with the usage summary.
pub fn parse(
    args: impl IntoIterator<Item = String>,
    current_dir: PathBuf,
) -> Result<Command, String> {
    let mut request = Request {
        current_dir,
        ..Request::default()
    };
    let mut root = None;
    let mut source = SourceChoice::Auto;
    let mut auto = false;
    let mut explicit_target: Option<&'static str> = None;
    let mut headless_mode = false;
    let mut statistics = false;
    let mut config = headless::Config::defaults(Duration::from_secs(10));
    let mut headless_option: Option<String> = None;
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{flag} requires a value\n{USAGE}"))
        };
        match flag.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--version" => return Ok(Command::Version),
            "--auto" => auto = true,
            "--source" => source = parse_source(&value()?)?,
            "--file" => {
                request.file = Some(PathBuf::from(value()?));
                explicit_target.get_or_insert("--file");
            }
            "--session" => {
                request.session = Some(value()?);
                explicit_target.get_or_insert("--session");
            }
            "--project" => request.project = Some(PathBuf::from(value()?)),
            "--root" => root = Some(PathBuf::from(value()?)),
            "--headless" => headless_mode = true,
            "--stats" => statistics = true,
            "--duration" => {
                config.duration = seconds(&value()?)?;
                headless_option.get_or_insert(flag.clone());
            }
            "--interval" => {
                config.interval = milliseconds(&value()?)?;
                headless_option.get_or_insert(flag.clone());
            }
            "--no-recompute" => {
                config.recalculate = false;
                headless_option.get_or_insert(flag.clone());
            }
            "--quiet" => {
                config.per_round = false;
                headless_option.get_or_insert(flag.clone());
            }
            target if !target.starts_with('-') => {
                if Path::new(target).is_file() {
                    request.file = Some(PathBuf::from(target));
                } else {
                    request.session = Some(target.to_owned());
                }
                explicit_target.get_or_insert("a positional TARGET");
            }
            other => return Err(format!("unknown argument: {other}\n{USAGE}")),
        }
    }
    if let (true, Some(conflict)) = (auto, explicit_target) {
        return Err(format!(
            "--auto cannot be combined with {conflict}\n{USAGE}"
        ));
    }
    let target = Target {
        request,
        root,
        source,
        auto,
    };
    if headless_mode {
        if statistics {
            return Err(format!("--stats only applies to the panel\n{USAGE}"));
        }
        return Ok(Command::Headless(target, config));
    }
    match headless_option {
        Some(option) => Err(format!("{option} only applies with --headless\n{USAGE}")),
        None => Ok(Command::Panel(target, statistics)),
    }
}

fn parse_source(text: &str) -> Result<SourceChoice, String> {
    match text {
        "auto" => Ok(SourceChoice::Auto),
        "claude" => Ok(SourceChoice::Claude),
        "antigravity" => Ok(SourceChoice::Antigravity),
        "opencode" => Ok(SourceChoice::OpenCode),
        other => Err(format!(
            "invalid source: {other} (expected auto, claude, antigravity, or opencode)\n{USAGE}"
        )),
    }
}

fn seconds(text: &str) -> Result<Duration, String> {
    text.parse::<f64>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .map(Duration::from_secs_f64)
        .ok_or_else(|| format!("invalid duration: {text}\n{USAGE}"))
}

fn milliseconds(text: &str) -> Result<Duration, String> {
    text.parse::<u64>()
        .ok()
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
        .ok_or_else(|| format!("invalid interval: {text}\n{USAGE}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_args(args: &[&str]) -> Result<Command, String> {
        parse(
            args.iter().map(|a| (*a).to_owned()),
            PathBuf::from("/does/not/exist"),
        )
    }

    #[test]
    fn no_arguments_opens_the_panel() {
        assert!(matches!(parse_args(&[]), Ok(Command::Panel(_, false))));
        assert!(matches!(
            parse_args(&["--stats"]),
            Ok(Command::Panel(_, true))
        ));
    }

    #[test]
    fn help_and_version() {
        assert!(matches!(parse_args(&["--help"]), Ok(Command::Help)));
        assert!(matches!(parse_args(&["-h"]), Ok(Command::Help)));
        assert!(matches!(parse_args(&["--version"]), Ok(Command::Version)));
    }

    #[test]
    fn headless_with_options() {
        let Ok(Command::Headless(_, c)) = parse_args(&[
            "--headless",
            "--duration",
            "0.5",
            "--interval",
            "100",
            "--quiet",
        ]) else {
            panic!("expected headless");
        };
        assert_eq!(c.duration, Duration::from_millis(500));
        assert_eq!(c.interval, Duration::from_millis(100));
        assert!(!c.per_round);
    }

    #[test]
    fn headless_option_without_headless_is_a_usage_error() {
        let e = parse_args(&["--duration", "1"]).unwrap_err();
        assert!(e.contains("--duration only applies with --headless"), "{e}");
    }

    #[test]
    fn unknown_and_missing_value_bring_the_usage() {
        let e = parse_args(&["--xpto"]).unwrap_err();
        assert!(e.contains("unknown argument: --xpto") && e.contains("usage:"));
        let e = parse_args(&["--root"]).unwrap_err();
        assert!(e.contains("--root requires a value"));
    }

    #[test]
    fn the_help_documents_the_real_options_and_the_configuration() {
        let help = help_text();
        for expected in [
            "--auto",
            "--headless",
            "--duration",
            "--interval",
            "--no-recompute",
            "--quiet",
            "--stats",
            "--source",
            "--file",
            "--session",
            "--project",
            "--root",
            "--version",
            "frame_rate",
            "default 4",
            "config.toml",
            "XDG_CONFIG_HOME",
            "theme",
            "themes",
            "gemini_pro",
            "gemini_flash",
        ] {
            assert!(help.contains(expected), "missing {expected:?}");
        }
    }

    #[test]
    fn source_flag_parses_known_values_and_rejects_unknown() {
        let Ok(Command::Panel(t, _)) = parse_args(&[]) else {
            panic!("expected panel");
        };
        assert_eq!(t.source, SourceChoice::Auto);
        assert!(!t.auto);
        let Ok(Command::Panel(t, _)) = parse_args(&["--source", "claude"]) else {
            panic!("expected panel");
        };
        assert_eq!(t.source, SourceChoice::Claude);
        let Ok(Command::Panel(t, _)) = parse_args(&["--source", "antigravity"]) else {
            panic!("expected panel");
        };
        assert_eq!(t.source, SourceChoice::Antigravity);
        let Ok(Command::Panel(t, _)) = parse_args(&["--source", "opencode"]) else {
            panic!("expected panel");
        };
        assert_eq!(t.source, SourceChoice::OpenCode);
        let err = parse_args(&["--source", "other"]).unwrap_err();
        assert!(err.contains("invalid source: other"), "{err}");
    }

    #[test]
    fn auto_flag_alone_opens_panel_with_auto_enabled() {
        let Ok(Command::Panel(t, stats)) = parse_args(&["--auto"]) else {
            panic!("expected panel");
        };
        assert!(t.auto);
        assert!(!stats);
        assert_eq!(t.source, SourceChoice::Auto);
        assert_eq!(t.request.current_dir, PathBuf::from("/does/not/exist"));
        assert!(t.request.file.is_none());
        assert!(t.request.session.is_none());
        assert!(t.request.project.is_none());
        assert!(t.root.is_none());
    }

    #[test]
    fn auto_flag_combines_with_source_project_root_stats_and_headless() {
        let Ok(Command::Panel(t, stats)) = parse_args(&[
            "--auto",
            "--source",
            "claude",
            "--project",
            "/tmp/my-repo",
            "--root",
            "/tmp/root",
            "--stats",
        ]) else {
            panic!("expected panel");
        };
        assert!(t.auto);
        assert!(stats);
        assert_eq!(t.source, SourceChoice::Claude);
        assert_eq!(t.request.project, Some(PathBuf::from("/tmp/my-repo")));
        assert_eq!(t.root, Some(PathBuf::from("/tmp/root")));

        let Ok(Command::Headless(t, cfg)) = parse_args(&[
            "--auto",
            "--source",
            "antigravity",
            "--project",
            "/tmp/my-repo",
            "--root",
            "/tmp/root",
            "--headless",
            "--duration",
            "1.5",
            "--interval",
            "250",
            "--no-recompute",
            "--quiet",
        ]) else {
            panic!("expected headless");
        };
        assert!(t.auto);
        assert_eq!(t.source, SourceChoice::Antigravity);
        assert_eq!(t.request.project, Some(PathBuf::from("/tmp/my-repo")));
        assert_eq!(t.root, Some(PathBuf::from("/tmp/root")));
        assert_eq!(cfg.duration, Duration::from_millis(1500));
        assert_eq!(cfg.interval, Duration::from_millis(250));
        assert!(!cfg.recalculate);
        assert!(!cfg.per_round);
    }

    #[test]
    fn auto_flag_rejects_explicit_targets() {
        for (args, expected_fragment) in [
            (&["--auto", "--file", "/tmp/a.jsonl"][..], "--file"),
            (&["--file", "/tmp/a.jsonl", "--auto"][..], "--file"),
            (&["--auto", "--session", "abc-123"][..], "--session"),
            (&["--session", "abc-123", "--auto"][..], "--session"),
            (&["--auto", "abc-123"][..], "positional TARGET"),
            (&["abc-123", "--auto"][..], "positional TARGET"),
        ] {
            let err = parse_args(args).unwrap_err();
            assert!(
                err.contains("--auto cannot be combined with")
                    && err.contains(expected_fragment)
                    && err.contains("usage: agent-monitor"),
                "args={args:?} err={err}"
            );
        }
    }
}
