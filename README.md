<div align="center">

# agent-monitor

**A lightweight, read-only terminal monitor for running AI coding agents — Claude Code, Antigravity CLI (`agy`), and OpenCode.**

[![CI](https://github.com/danielfnfaria/agent-monitor_rust/actions/workflows/ci.yml/badge.svg)](https://github.com/danielfnfaria/agent-monitor_rust/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/danielfnfaria/agent-monitor_rust)](https://github.com/danielfnfaria/agent-monitor_rust/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](Cargo.toml)

<br>

![agent-monitor live demo](assets/demo.gif)

</div>

---

## Install

**Prebuilt binary (macOS & Linux):**

```sh
curl -fsSL https://raw.githubusercontent.com/danielfnfaria/agent-monitor_rust/main/install.sh | sh
```

**Or from source with Cargo (Rust 1.85+):**

```sh
cargo install --git https://github.com/danielfnfaria/agent-monitor_rust --locked
```

Then run from any project directory:

```sh
agent-monitor --auto
```

---

## Why this exists

When an AI coding agent spawns parallel sub-agents or coordinates a swarm, your main terminal either turns into an unreadable wall of tool output or goes completely silent while background workers burn tokens. You can't see which agents are still alive, what models they're running, or what just finished.

`agent-monitor` sits in a side pane and watches the live agent tree as a **strictly read-only** observer:

- **Multi-platform out of the box** — watches **Claude Code**, **Antigravity CLI (`agy`)**, and **OpenCode** sessions with automatic active-session detection (`--auto`).
- **Live agent hierarchy & animated mascots** — model-colored tree with pixel-art sprites (HD via Kitty/iTerm2 graphics, automatic half-block fallback everywhere else): Chibi Octopuses for Claude, Swarm Bees & Monsters for Antigravity, Robot for OpenCode.
- **Two instant views** — opens in a clean **boxes-only HUD** (centered agent graph + session title in the border) and toggles to the **full view** (platform bar, live event log, token counter, status bar) with `b`.
- **Zero interference** — strictly read-only on disk; never modifies `~/.claude`, `~/.gemini/antigravity-cli`, or `~/.local/share/opencode`, and never opens Antigravity's SQLite WAL databases.
- **0.2% CPU overhead** — pure Rust TUI that skips redraws when idle (**0.08% CPU**).

---

## Usage

```sh
agent-monitor                            # watch the most recent session of the current directory
agent-monitor --auto                     # auto-detect active source/session and attach immediately
agent-monitor --source claude            # restrict discovery: auto | claude | antigravity | opencode
agent-monitor --headless --duration 10   # text-only summary without a TUI
agent-monitor --stats                    # print observer CPU usage on exit
```

```text
usage: agent-monitor [--auto] [--source auto|claude|antigravity|opencode] [--file PATH | --session ID | --project DIR] [--root DIR] [--stats] [TARGET]
       agent-monitor --headless [--auto] [--source auto|claude|antigravity|opencode] [--duration S] [--interval MS] [--no-recompute] [--quiet] [TARGET]
       agent-monitor --help | --version
```

- `--auto` resolves symlinks, walks up to the repository root (stopping at `.git` and strictly below `$HOME`), and prioritizes actively running sessions (open turn or running sub-agents) over more recently modified idle ones.
- `--source auto` (default) compares the latest Claude Code, Antigravity CLI, and OpenCode sessions for the target project and attaches to the most recently active one. `--file PATH` auto-detects the transcript format.
- `--stats` prints, on exit after restoring the terminal, the panel's own average CPU usage (`getrusage` over wall time).
- `--headless` streams the observed state as plain text without requiring a TTY.

### Keyboard shortcuts

| Key | Action |
| --- | --- |
| `q`, `Esc`, `Ctrl+C` | Quit |
| `b` | Toggle **boxes-only** HUD vs. **full view** (title bar, legend, event log, status bar) |
| `l` | Toggle session title on the top border in boxes-only mode |
| `a`, `s`, `d` | Align graph boxes left, center, or right |
| `p` | Pause or resume event log scrolling |
| `[` `]` / `{` `}` | Resize the graph/log divider by 1 or 5 lines (also supports mouse drag) |
| `/` | Open the panel command console (`color <name>`, `color default`, `color auto`) |
| `?` | Toggle shortcuts help |

The `/` command console controls only the panel's outline and ruler color — nothing is ever sent to the observed session.

---

## Performance

Measured as process CPU over wall time, as a percentage of one core, via `getrusage(RUSAGE_SELF)`:

| Situation | CPU | Draws / 12 s |
| --- | --- | --- |
| Idle session, no live agent | 0.08% | 2 |
| Idle session, agents working | 0.20% | 48 |
| Busy session | 0.20% | 48 |

Idle costs almost nothing because the panel does not redraw when nothing changed and nothing is animating. When sub-agents are working, the screen animates even while the main session turn is idle.

---

## Configuration & Theme

By default, `agent-monitor` inherits your terminal's foreground and background colors (using named ANSI colors so it stays legible on both light and dark themes).

To customize the initial view, frame rate, or colors, create `$XDG_CONFIG_HOME/agent-monitor/config.toml` (defaults to `~/.config/agent-monitor/config.toml`):

```toml
frame_rate = 6

[view]
boxes_only = true      # false to start with the event log visible
bars = false           # true to show the platform title bar and status bar in log mode
align = "left"         # "left" | "center" | "right"
border_info = true     # false to hide the session name on the top border
```

Run `agent-monitor --help` to see all available `[themes.<name>]` color keys (named ANSI colors or `#rrggbb` hex).

---

## Design principles & architecture

### Rules that do not bend

- **Strictly read-only.** Never creates, modifies, or deletes anything under `~/.claude`, `~/.gemini/antigravity-cli`, or `~/.local/share/opencode` (and never opens Antigravity's SQLite WAL databases). Verified by a non-interference test suite comparing directory trees, file sizes, and mtimes.
- **No invented progress.** Agents do not report completion percentages; any progress bar would be a lie.
- **Missing fields stay unknown** — never silently replaced with fake defaults.
- **Color is never the only carrier.** Every status communicated by color also has a text/symbol marker.
- **Privacy by default.** Prompts and tool outputs enter the log as one-line summaries with omitted size; full payloads never reach the screen.
- **Accurate token accounting.** Deduplicates repeated `message.id` usage entries instead of double-counting streaming lines.

### Workspace layout

Two crates, enforcing strict purity at compile/lint time:

| Crate | Responsibility | Dependencies |
| --- | --- | --- |
| `domain/` | Events, fold, tree, session, log, state. **Pure**: no I/O, no clock, no terminal. | `chrono` |
| `app/` | File watching, discovery, CPU meter, CLI, TUI rendering, HD sprite graphics. | `ratatui`, `crossterm`, `serde_json`, `toml`, `libc`, … |

`domain/clippy.toml` forbids `std::fs`, `SystemTime::now`, and `Instant::now` inside `domain`, enforced by `./scripts/lint.sh`.

<details>
<summary><strong>Deep-dive documentation & specs</strong></summary>

| Path | Contents |
| --- | --- |
| `openspec/specs/` | Behavioral specifications (in Portuguese); every scenario maps to a test. |
| `docs/PLATAFORMA.md` | Measured Claude Code on-disk transcript format and pitfalls. |
| `docs/PLATAFORMA_ANTIGRAVITY.md` | Measured Antigravity CLI (`agy`) on-disk format and swarm mechanics. |
| `docs/ACHADOS.md` | The 19 defects caught from the earlier Python prototype, with regression tests. |
| `docs/DESEMPENHO.md` | Performance analysis and CPU budget targets. |
| `tests/fixtures/` | Anonymized real transcripts covering deep hierarchies, stopped agents, malformed JSON, and swarms. |

</details>

---

## Development

```sh
cargo test --workspace     # full test suite
./scripts/lint.sh          # clippy (warnings denied) for domain and workspace
cargo fmt --all --check
```

## License

[MIT](LICENSE) © Daniel Faria
