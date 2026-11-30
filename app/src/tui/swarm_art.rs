//! Pixel-art bee sprites and deterministic per-worker color palette for
//! Antigravity Swarm sessions.
//!
//! Pure data and const pixel grids (zero I/O, zero per-frame allocations for
//! sprite rendering). Activated exclusively when observing an Antigravity
//! session (`SessionPlatform::Antigravity`) that has at least one agent node
//! with `kind == Some("swarm")`.

use super::graph::sanitize;
use super::layout::{Snapshot, short_id};
use domain::{AgentState, AgentView, SessionPlatform};
use ratatui::style::Color;

/// Width of a full pixel-art bee sprite in terminal cells.
pub const SPRITE_WIDTH: usize = 7;
/// Height of a full pixel-art bee sprite in terminal rows (6 pixel rows via half-blocks).
pub const SPRITE_HEIGHT: usize = 3;
/// Width of the compact micro-bee badge used on degraded 3-line cards.
pub const MINI_BEE_WIDTH: usize = 2;

/// A single terminal cell with explicit foreground and optional background RGB
/// colors, emitted for half-block (`▀`/`▄`/`█`) pixel-art sprites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelCell {
    pub x: u16,
    pub y: u16,
    pub fg: Color,
    pub bg: Option<Color>,
}

/// One rendered glyph of a bee sprite (character + optional fg/bg colors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteGlyph {
    pub ch: char,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
}

impl SpriteGlyph {
    const BLANK: Self = Self {
        ch: ' ',
        fg: None,
        bg: None,
    };
}

/// Five-shade color palette for a bee (card accent/border + striped body).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeePalette {
    /// Card border, worker label, and log actor accent color.
    pub accent: Color,
    /// Bright face and highlight stripe.
    pub light: Color,
    /// Primary vibrant body stripe.
    pub body: Color,
    /// Deeper lower-body / tail shade.
    pub shade: Color,
    /// Dark stripe, outline, and legs.
    pub stripe: Color,
}

/// Coordinator (Queen Bee) warm royal gold palette.
pub const QUEEN_PALETTE: BeePalette = BeePalette {
    accent: Color::Rgb(0xF5, 0xC5, 0x42),
    light: Color::Rgb(0xFF, 0xF3, 0xA0),
    body: Color::Rgb(0xF5, 0xB8, 0x2E),
    shade: Color::Rgb(0xC9, 0x7A, 0x16),
    stripe: Color::Rgb(0x3B, 0x22, 0x14),
};

/// Vibrant Swarm board roster palette (blue/indigo, cyan/teal, orange/coral,
/// purple/violet, pink/rose, mint/green, sky/cerulean, coral/red).
pub const WORKER_PALETTES: [BeePalette; 8] = [
    // 0: Blue / Indigo (#6c8cff)
    BeePalette {
        accent: Color::Rgb(0x6C, 0x8C, 0xFF),
        light: Color::Rgb(0xA8, 0xC0, 0xFF),
        body: Color::Rgb(0x5C, 0x7C, 0xFA),
        shade: Color::Rgb(0x36, 0x4F, 0xC7),
        stripe: Color::Rgb(0x1A, 0x23, 0x4A),
    },
    // 1: Cyan / Teal (#4fd1c5)
    BeePalette {
        accent: Color::Rgb(0x4F, 0xD1, 0xC5),
        light: Color::Rgb(0x9F, 0xF5, 0xEB),
        body: Color::Rgb(0x2D, 0xD4, 0xBF),
        shade: Color::Rgb(0x0F, 0x76, 0x6E),
        stripe: Color::Rgb(0x13, 0x2E, 0x33),
    },
    // 2: Orange / Coral (#f6ad55)
    BeePalette {
        accent: Color::Rgb(0xF6, 0xAD, 0x55),
        light: Color::Rgb(0xFF, 0xD8, 0xA8),
        body: Color::Rgb(0xF5, 0x82, 0x31),
        shade: Color::Rgb(0xC2, 0x41, 0x0C),
        stripe: Color::Rgb(0x3D, 0x1E, 0x12),
    },
    // 3: Purple / Violet (#b794f4)
    BeePalette {
        accent: Color::Rgb(0xB7, 0x94, 0xF4),
        light: Color::Rgb(0xE0, 0xC8, 0xFF),
        body: Color::Rgb(0xA8, 0x55, 0xF7),
        shade: Color::Rgb(0x6B, 0x21, 0xA8),
        stripe: Color::Rgb(0x2A, 0x16, 0x42),
    },
    // 4: Pink / Rose (#f687b3)
    BeePalette {
        accent: Color::Rgb(0xF6, 0x87, 0xB3),
        light: Color::Rgb(0xFF, 0xC2, 0xDC),
        body: Color::Rgb(0xEC, 0x48, 0x99),
        shade: Color::Rgb(0x9D, 0x17, 0x4D),
        stripe: Color::Rgb(0x3D, 0x16, 0x29),
    },
    // 5: Mint / Green (#68d391)
    BeePalette {
        accent: Color::Rgb(0x68, 0xD3, 0x91),
        light: Color::Rgb(0xB9, 0xF6, 0xCA),
        body: Color::Rgb(0x34, 0xD3, 0x99),
        shade: Color::Rgb(0x04, 0x78, 0x57),
        stripe: Color::Rgb(0x12, 0x33, 0x26),
    },
    // 6: Sky / Cerulean (#63b3ed)
    BeePalette {
        accent: Color::Rgb(0x63, 0xB3, 0xED),
        light: Color::Rgb(0xBA, 0xE6, 0xFD),
        body: Color::Rgb(0x38, 0xBD, 0xF8),
        shade: Color::Rgb(0x03, 0x69, 0xA1),
        stripe: Color::Rgb(0x12, 0x2A, 0x3D),
    },
    // 7: Coral / Red (#fc8181)
    BeePalette {
        accent: Color::Rgb(0xFC, 0x81, 0x81),
        light: Color::Rgb(0xFE, 0xCA, 0xCA),
        body: Color::Rgb(0xF8, 0x71, 0x71),
        shade: Color::Rgb(0xB9, 0x1C, 0x1C),
        stripe: Color::Rgb(0x3D, 0x18, 0x18),
    },
];

/// Bright working indicator green (`● working`), matching the Swarm board.
pub const WORKING_GREEN: Color = Color::Rgb(0x68, 0xD3, 0x91);
/// Muted gray for sleeping `z` mark and `○ waiting` indicator.
pub const SLEEP_MUTED: Color = Color::Rgb(0x94, 0xA3, 0xB8);
/// Muted rose/red for `× stopped` indicator.
pub const STOPPED_COLOR: Color = Color::Rgb(0xC4, 0x6E, 0x6E);
/// Bright gold for the coordinator's crown badge (`♛`) and pixel crown tips.
pub const CROWN_BRIGHT: Color = Color::Rgb(0xFF, 0xE0, 0x66);
/// Warm gold for the pixel crown base.
const CROWN_DARK: Color = Color::Rgb(0xD9, 0x9B, 0x18);
/// Translucent icy-white wing highlight.
const WING_LIGHT: Color = Color::Rgb(0xE2, 0xEE, 0xFF);
/// Soft slate-sky wing shading.
const WING_SHADE: Color = Color::Rgb(0x94, 0xAE, 0xD2);
/// Desaturated wing highlight for stopped/unknown bees.
const WING_MUTED_LIGHT: Color = Color::Rgb(0x88, 0x92, 0xA0);
/// Desaturated wing shading for stopped/unknown bees.
const WING_MUTED_SHADE: Color = Color::Rgb(0x55, 0x5E, 0x6B);
/// Deep dark pixel for the bee's eye.
const EYE_DARK: Color = Color::Rgb(0x14, 0x12, 0x1A);

/// Shared contract: Antigravity Swarm visuals activate ONLY when observing an
/// Antigravity session that contains at least one swarm worker node.
pub fn is_swarm_session(snapshot: &Snapshot) -> bool {
    snapshot.session.platform == Some(SessionPlatform::Antigravity)
        && snapshot.tree.agents().any(is_swarm_worker)
}

/// Identifies a swarm worker node (`meta.kind == Some("swarm")`).
pub fn is_swarm_worker(agent: &AgentView) -> bool {
    agent.kind.as_deref() == Some("swarm")
}

/// Roster label of a swarm worker: sanitized `description`, falling back to
/// the short agent id when missing or blank.
pub fn worker_label(agent: &AgentView) -> String {
    agent
        .description
        .as_deref()
        .map(|d| sanitize(d).trim().to_owned())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| short_id(agent.id.as_str()))
}

/// Deterministic palette index for a worker roster name (FNV-1a 64-bit).
pub fn worker_palette_index(name: &str) -> usize {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for b in name.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(PRIME);
    }
    (hash as usize) % WORKER_PALETTES.len()
}

/// Deterministic vibrant palette for a worker roster name.
pub fn worker_palette(name: &str) -> BeePalette {
    WORKER_PALETTES[worker_palette_index(name)]
}

/// Effective palette for a worker given its lifecycle state:
/// - `Running` / `Completed` (waiting): vibrant worker color
/// - `Interrupted` (killed/stopped): heavily dimmed & desaturated
/// - `Unknown`: softly muted
pub fn effective_worker_palette(name: &str, state: AgentState) -> BeePalette {
    let base = worker_palette(name);
    match state {
        AgentState::Running | AgentState::Completed => base,
        AgentState::Interrupted => desaturate_palette(base, 25, 55),
        AgentState::Unknown => desaturate_palette(base, 50, 75),
    }
}

const fn mix_channel(ch: u8, luma: u16, sat_pct: u16, bright_pct: u16) -> u8 {
    let desat = (ch as u16 * sat_pct + luma * (100 - sat_pct)) / 100;
    ((desat * bright_pct) / 100) as u8
}

/// Blends an RGB color toward grayscale (`sat_pct`% original saturation) and
/// scales brightness (`bright_pct`%).
const fn desaturate_color(color: Color, sat_pct: u16, bright_pct: u16) -> Color {
    match color {
        Color::Rgb(r, g, b) => {
            let luma = (77 * r as u16 + 150 * g as u16 + 29 * b as u16) / 256;
            Color::Rgb(
                mix_channel(r, luma, sat_pct, bright_pct),
                mix_channel(g, luma, sat_pct, bright_pct),
                mix_channel(b, luma, sat_pct, bright_pct),
            )
        }
        other => other,
    }
}

const fn desaturate_palette(p: BeePalette, sat_pct: u16, bright_pct: u16) -> BeePalette {
    BeePalette {
        accent: desaturate_color(p.accent, sat_pct, bright_pct),
        light: desaturate_color(p.light, sat_pct, bright_pct),
        body: desaturate_color(p.body, sat_pct, bright_pct),
        shade: desaturate_color(p.shade, sat_pct, bright_pct),
        stripe: desaturate_color(p.stripe, sat_pct, bright_pct),
    }
}

/// Semantic pixel role inside the const 6x7 bee grids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pixel {
    Empty,
    Light,
    Body,
    Shade,
    Stripe,
    Eye,
    WingLight,
    WingShade,
    CrownBright,
    CrownDark,
}

type PixelGrid = [[Pixel; SPRITE_WIDTH]; SPRITE_HEIGHT * 2];

// Shorthand aliases so the const pixel grids read visually like pixel art.
use Pixel::{
    Body as B, CrownBright as C, CrownDark as K, Empty as O, Eye as E, Light as L, Shade as D,
    Stripe as S, WingLight as W, WingShade as V,
};

/// Queen Bee (wings up / frame 0): 3-prong gold crown + flapping wing + striped body.
const QUEEN_UP: PixelGrid = [
    [O, C, O, C, W, V, O],
    [O, K, C, K, W, W, V],
    [L, L, B, S, B, S, O],
    [L, E, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Queen Bee (wings mid / frame 1 or idle): steady crown + gently lowered wing.
const QUEEN_MID: PixelGrid = [
    [O, C, O, C, O, W, V],
    [O, K, C, K, W, W, O],
    [L, L, B, S, B, S, O],
    [L, E, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Awake worker bee (wings high / frame 0).
const WORKER_UP: PixelGrid = [
    [O, O, O, W, V, O, O],
    [O, O, W, W, W, V, O],
    [L, L, B, S, B, S, O],
    [L, E, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Awake worker bee (wings fluttered / frame 1).
const WORKER_FLUTTER: PixelGrid = [
    [O, O, O, O, W, V, O],
    [O, O, O, W, W, V, O],
    [L, L, B, S, B, S, O],
    [L, E, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Sleeping / waiting worker bee (tucked wing + closed eye; `z` drawn at cell (0, 0)).
const WORKER_SLEEP: PixelGrid = [
    [O, O, O, O, O, O, O],
    [O, O, O, V, W, V, O],
    [L, B, B, S, B, S, O],
    [L, S, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Stopped / unknown worker bee (folded wing, no `z`).
const WORKER_STOPPED: PixelGrid = [
    [O, O, O, O, O, O, O],
    [O, O, O, V, W, V, O],
    [L, B, B, S, B, S, O],
    [L, E, L, S, B, S, D],
    [O, B, D, S, D, S, O],
    [O, O, S, O, S, O, O],
];

/// Which bee variant to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeeKind {
    Queen { busy: bool, tick: u64 },
    Worker { state: AgentState, tick: u64 },
}

const fn resolve_pixel(pixel: Pixel, palette: BeePalette, muted_wing: bool) -> Option<Color> {
    match pixel {
        Pixel::Empty => None,
        Pixel::Light => Some(palette.light),
        Pixel::Body => Some(palette.body),
        Pixel::Shade => Some(palette.shade),
        Pixel::Stripe => Some(palette.stripe),
        Pixel::Eye => Some(EYE_DARK),
        Pixel::WingLight => Some(if muted_wing {
            WING_MUTED_LIGHT
        } else {
            WING_LIGHT
        }),
        Pixel::WingShade => Some(if muted_wing {
            WING_MUTED_SHADE
        } else {
            WING_SHADE
        }),
        Pixel::CrownBright => Some(CROWN_BRIGHT),
        Pixel::CrownDark => Some(CROWN_DARK),
    }
}

/// Combines a vertical pair of pixels `(top, bottom)` into a single half-block
/// terminal glyph (`▀`, `▄`, `█`, or space) with exact fg/bg colors.
const fn half_block(top: Option<Color>, bottom: Option<Color>) -> SpriteGlyph {
    match (top, bottom) {
        (None, None) => SpriteGlyph::BLANK,
        (Some(t), None) => SpriteGlyph {
            ch: '▀',
            fg: Some(t),
            bg: None,
        },
        (None, Some(b)) => SpriteGlyph {
            ch: '▄',
            fg: Some(b),
            bg: None,
        },
        (Some(t), Some(b)) => {
            if color_eq(t, b) {
                SpriteGlyph {
                    ch: '█',
                    fg: Some(t),
                    bg: None,
                }
            } else {
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(t),
                    bg: Some(b),
                }
            }
        }
    }
}

const fn color_eq(a: Color, b: Color) -> bool {
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => r1 == r2 && g1 == g2 && b1 == b2,
        _ => false,
    }
}

/// Renders a full 7x3 half-block pixel-art bee sprite onto a stack-allocated
/// matrix (zero heap allocations).
pub fn render_bee(
    kind: BeeKind,
    palette: BeePalette,
) -> [[SpriteGlyph; SPRITE_WIDTH]; SPRITE_HEIGHT] {
    let (grid, muted_wing, sleeping) = match kind {
        BeeKind::Queen { busy, tick } => {
            let g = if busy && tick % 2 == 0 {
                &QUEEN_UP
            } else {
                &QUEEN_MID
            };
            (g, false, false)
        }
        BeeKind::Worker { state, tick } => match state {
            AgentState::Running => {
                let g = if tick % 2 == 0 {
                    &WORKER_UP
                } else {
                    &WORKER_FLUTTER
                };
                (g, false, false)
            }
            AgentState::Completed => (&WORKER_SLEEP, false, true),
            AgentState::Interrupted | AgentState::Unknown => (&WORKER_STOPPED, true, false),
        },
    };

    let mut out = [[SpriteGlyph::BLANK; SPRITE_WIDTH]; SPRITE_HEIGHT];
    let mut row = 0;
    while row < SPRITE_HEIGHT {
        let mut col = 0;
        while col < SPRITE_WIDTH {
            let top = resolve_pixel(grid[row * 2][col], palette, muted_wing);
            let bottom = resolve_pixel(grid[row * 2 + 1][col], palette, muted_wing);
            out[row][col] = half_block(top, bottom);
            col += 1;
        }
        row += 1;
    }

    if sleeping {
        // Floating `z` sleeping mark above the bee's head (top-left cell).
        out[0][0] = SpriteGlyph {
            ch: 'z',
            fg: Some(SLEEP_MUTED),
            bg: None,
        };
    }

    out
}

/// Compact 2-cell half-block micro-bee for degraded 3-line cards.
pub fn render_mini_bee(kind: BeeKind, palette: BeePalette) -> [SpriteGlyph; MINI_BEE_WIDTH] {
    match kind {
        BeeKind::Queen { .. } => [
            SpriteGlyph {
                ch: '▀',
                fg: Some(CROWN_BRIGHT),
                bg: Some(palette.body),
            },
            SpriteGlyph {
                ch: '▀',
                fg: Some(WING_LIGHT),
                bg: Some(palette.stripe),
            },
        ],
        BeeKind::Worker { state, .. } => match state {
            AgentState::Running => [
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(palette.light),
                    bg: Some(palette.body),
                },
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(WING_LIGHT),
                    bg: Some(palette.stripe),
                },
            ],
            AgentState::Completed => [
                SpriteGlyph {
                    ch: 'z',
                    fg: Some(SLEEP_MUTED),
                    bg: None,
                },
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(palette.body),
                    bg: Some(palette.stripe),
                },
            ],
            AgentState::Interrupted | AgentState::Unknown => [
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(palette.body),
                    bg: Some(palette.stripe),
                },
                SpriteGlyph {
                    ch: '▄',
                    fg: Some(palette.stripe),
                    bg: None,
                },
            ],
        },
    }
}

/// Human-readable status text and accent color for a swarm worker's lifecycle state.
pub fn worker_status_badge(state: AgentState) -> (&'static str, &'static str, Color) {
    match state {
        AgentState::Running => ("●", "working", WORKING_GREEN),
        AgentState::Completed => ("○", "waiting", SLEEP_MUTED),
        AgentState::Interrupted => ("×", "stopped", STOPPED_COLOR),
        AgentState::Unknown => ("?", "unknown", SLEEP_MUTED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_palette_is_deterministic_and_spreads_across_names() {
        let names = [
            "cli-dev",
            "discovery-dev",
            "monitor",
            "swarm-tree-dev",
            "swarm-ui-dev",
            "verifier",
        ];
        for name in names {
            assert_eq!(worker_palette(name), worker_palette(name));
        }
        let distinct: std::collections::HashSet<usize> =
            names.iter().map(|n| worker_palette_index(n)).collect();
        assert!(
            distinct.len() >= 3,
            "palette should spread across roster names: {distinct:?}"
        );
    }

    #[test]
    fn queen_bee_has_crown_wing_and_half_blocks() {
        let sprite = render_bee(
            BeeKind::Queen {
                busy: true,
                tick: 0,
            },
            QUEEN_PALETTE,
        );
        // Crown sits on top row cols 1..=3.
        assert_eq!(sprite[0][1].fg, Some(CROWN_BRIGHT));
        assert_eq!(sprite[0][2].fg, Some(CROWN_BRIGHT));
        assert_eq!(sprite[0][3].fg, Some(CROWN_BRIGHT));
        // Uses half-block characters.
        let chars: Vec<char> = sprite.iter().flatten().map(|g| g.ch).collect();
        assert!(chars.contains(&'▀') && chars.contains(&'▄') && chars.contains(&'█'));
    }

    #[test]
    fn sleeping_worker_has_z_mark_and_awake_worker_does_not() {
        let palette = worker_palette("cli-dev");
        let awake = render_bee(
            BeeKind::Worker {
                state: AgentState::Running,
                tick: 0,
            },
            palette,
        );
        let asleep = render_bee(
            BeeKind::Worker {
                state: AgentState::Completed,
                tick: 0,
            },
            palette,
        );
        assert_eq!(awake[0][0].ch, ' ');
        assert_eq!(asleep[0][0].ch, 'z');
        assert_eq!(asleep[0][0].fg, Some(SLEEP_MUTED));
    }

    #[test]
    fn stopped_worker_palette_is_dimmed_relative_to_running() {
        let running = effective_worker_palette("cli-dev", AgentState::Running);
        let stopped = effective_worker_palette("cli-dev", AgentState::Interrupted);
        assert_ne!(running.accent, stopped.accent);
        if let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (running.accent, stopped.accent) {
            let sum_run = u16::from(r1) + u16::from(g1) + u16::from(b1);
            let sum_stop = u16::from(r2) + u16::from(g2) + u16::from(b2);
            assert!(
                sum_stop < sum_run,
                "stopped accent should be dimmer: {sum_stop} < {sum_run}"
            );
        }
    }
}
