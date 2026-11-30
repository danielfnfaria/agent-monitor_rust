//! Pixel-art mascot sprites (Antigravity Swarm Bees & Claude Code Octopuses)
//! and deterministic per-agent color palettes.
//!
//! Pure data and const pixel grids (zero I/O, zero per-frame allocations for
//! sprite rendering). Activated when observing an Antigravity session with at
//! least one `kind == Some("swarm")` node (Bees) or a Claude Code session with
//! at least one agent/subagent in the tree (Octopuses).

use super::graph::sanitize;
use super::layout::{Snapshot, short_id};
use domain::{AgentState, AgentView, SessionPlatform};
use ratatui::style::Color;

/// Width of a full pixel-art bee sprite in terminal cells.
pub const SPRITE_WIDTH: usize = 5;
/// Height of a full pixel-art bee sprite in terminal rows (4 pixel rows via half-blocks).
pub const SPRITE_HEIGHT: usize = 2;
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

/// Claude Lead Octopus warm coral-terracotta/amber palette.
pub const CLAUDE_LEAD_PALETTE: BeePalette = BeePalette {
    accent: Color::Rgb(0xE8, 0x82, 0x5A),
    light: Color::Rgb(0xFF, 0xCC, 0xB3),
    body: Color::Rgb(0xE8, 0x82, 0x5A),
    shade: Color::Rgb(0xC0, 0x56, 0x36),
    stripe: Color::Rgb(0x4D, 0x1D, 0x12),
};

/// Antigravity / Gemini solo-session vibrant sparkle gradient palette
/// (`#ffffff` center -> `#60c5ff` sky cyan -> `#4285f4` electric blue -> `#8b5cf6` violet tips).
pub const GEMINI_PALETTE: BeePalette = BeePalette {
    accent: Color::Rgb(0x60, 0xC5, 0xFF),
    light: Color::Rgb(0xFF, 0xFF, 0xFF),
    body: Color::Rgb(0x60, 0xC5, 0xFF),
    shade: Color::Rgb(0x42, 0x85, 0xF4),
    stripe: Color::Rgb(0x8B, 0x5C, 0xF6),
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

/// Mascot theme active for the current session's unified tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MascotKind {
    Bee,
    Octopus,
}

/// Platform-specific root icon for sessions that do not activate a full
/// multi-agent mascot tree (Antigravity/Gemini without swarm workers, or
/// Claude Code solo session with an empty agent tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoloRootIcon {
    Gemini,
    Claude,
}

/// Shared contract: selects the active mascot tree for `snapshot`:
/// - Antigravity session with at least one `kind == Some("swarm")` node -> `Bee`
/// - Claude Code session with at least one agent/subagent in the tree -> `Octopus`
/// - Otherwise `None` (standard single `main session` view).
pub fn active_mascot(snapshot: &Snapshot) -> Option<MascotKind> {
    match snapshot.session.platform {
        Some(SessionPlatform::Antigravity) if snapshot.tree.agents().any(is_swarm_worker) => {
            Some(MascotKind::Bee)
        }
        Some(SessionPlatform::ClaudeCode) if !snapshot.tree.is_empty() => Some(MascotKind::Octopus),
        _ => None,
    }
}

/// Selects the solo-session root icon when [`active_mascot`] is `None`:
/// - Antigravity without swarm workers -> `Gemini`
/// - Claude Code with empty tree -> `Claude`
/// - Unknown platform (`None`) -> `None`
pub fn solo_root_icon(snapshot: &Snapshot) -> Option<SoloRootIcon> {
    if active_mascot(snapshot).is_some() {
        return None;
    }
    match snapshot.session.platform {
        Some(SessionPlatform::Antigravity) => Some(SoloRootIcon::Gemini),
        Some(SessionPlatform::ClaudeCode) => Some(SoloRootIcon::Claude),
        None => None,
    }
}

/// Shared contract: Antigravity Swarm visuals activate ONLY when observing an
/// Antigravity session that contains at least one swarm worker node.
pub fn is_swarm_session(snapshot: &Snapshot) -> bool {
    active_mascot(snapshot) == Some(MascotKind::Bee)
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

/// Display title of a Claude Code subagent in Octopus mode: sanitized `kind`,
/// falling back to `description`, then short agent id when missing or blank.
pub fn octopus_label(agent: &AgentView) -> String {
    [agent.kind.as_deref(), agent.description.as_deref()]
        .into_iter()
        .flatten()
        .map(|s| sanitize(s).trim().to_owned())
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| short_id(agent.id.as_str()))
}

/// Deterministic palette lookup key for a Claude Code subagent.
pub fn octopus_palette_key(agent: &AgentView) -> &str {
    agent.id.as_str()
}

/// Deterministic vibrant palette for a Claude Code subagent.
pub fn octopus_palette(agent: &AgentView) -> BeePalette {
    worker_palette(octopus_palette_key(agent))
}

/// Effective palette for a Claude Code subagent given its lifecycle state.
pub fn effective_octopus_palette(agent: &AgentView) -> BeePalette {
    effective_worker_palette(octopus_palette_key(agent), agent.state)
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
    [C, O, C, W, V],
    [K, C, K, W, S],
    [L, E, B, S, B],
    [O, D, S, D, O],
];

/// Queen Bee (wings mid / frame 1 or idle): steady crown + gently lowered wing.
const QUEEN_MID: PixelGrid = [
    [C, O, C, O, W],
    [K, C, K, W, V],
    [L, E, B, S, B],
    [O, D, S, D, O],
];

/// Awake worker bee (wings high / frame 0).
const WORKER_UP: PixelGrid = [
    [O, O, W, V, O],
    [L, L, W, W, S],
    [L, E, B, S, B],
    [O, D, S, D, O],
];

/// Awake worker bee (wings fluttered / frame 1).
const WORKER_FLUTTER: PixelGrid = [
    [O, O, O, W, V],
    [L, L, B, W, S],
    [L, E, B, S, B],
    [O, D, S, D, O],
];

/// Sleeping / waiting worker bee (tucked wing + closed eye; `z` drawn at cell (0, 0)).
const WORKER_SLEEP: PixelGrid = [
    [O, O, O, V, O],
    [O, L, B, W, S],
    [L, S, B, S, B],
    [O, D, S, D, O],
];

/// Stopped / unknown worker bee (folded wing, no `z`).
const WORKER_STOPPED: PixelGrid = [
    [O, O, O, V, O],
    [L, B, B, W, S],
    [L, E, B, S, B],
    [O, D, S, D, O],
];

/// Lead Octopus (busy, tentacles pose 0): 3-prong gold crown + dome + eyes + waving tentacles.
const OCTOPUS_LEAD_0: PixelGrid = [
    [O, C, K, C, O],
    [S, L, B, B, S],
    [S, E, B, E, S],
    [B, O, D, O, B],
];

/// Lead Octopus (busy, tentacles pose 1): 3-prong gold crown + shifted waving tentacles.
const OCTOPUS_LEAD_1: PixelGrid = [
    [O, C, K, C, O],
    [S, L, B, B, S],
    [S, E, B, E, S],
    [O, B, O, D, O],
];

/// Lead Octopus (idle / sleeping: closed eyes, tucked tentacles; `z` at cell (0, 0)).
const OCTOPUS_LEAD_SLEEP: PixelGrid = [
    [O, C, K, C, O],
    [O, L, B, B, S],
    [S, S, B, S, S],
    [B, D, B, D, B],
];

/// Awake agent Octopus (tentacles pose 0).
const OCTOPUS_AGENT_0: PixelGrid = [
    [O, L, L, B, O],
    [S, L, B, B, S],
    [S, E, B, E, S],
    [B, O, D, O, B],
];

/// Awake agent Octopus (tentacles pose 1).
const OCTOPUS_AGENT_1: PixelGrid = [
    [O, L, L, B, O],
    [S, L, B, B, S],
    [S, E, B, E, S],
    [O, B, O, D, O],
];

/// Sleeping / waiting agent Octopus (`z` drawn at cell (0, 0)).
const OCTOPUS_AGENT_SLEEP: PixelGrid = [
    [O, L, L, B, O],
    [O, S, B, B, S],
    [S, S, B, S, S],
    [B, D, B, D, B],
];

/// Stopped / unknown agent Octopus (no `z`, tucked tentacles).
const OCTOPUS_AGENT_STOPPED: PixelGrid = [
    [O, L, B, B, O],
    [S, B, B, B, S],
    [S, E, B, E, S],
    [D, O, D, O, D],
];

/// Which bee variant to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeeKind {
    Queen { busy: bool, tick: u64 },
    Worker { state: AgentState, tick: u64 },
}

/// Which octopus variant to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctopusKind {
    Lead { busy: bool, tick: u64 },
    Agent { state: AgentState, tick: u64 },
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

/// Renders a full 5x2 half-block pixel-art bee sprite onto a stack-allocated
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

fn render_pixel_grid(
    grid: &PixelGrid,
    palette: BeePalette,
    muted_wing: bool,
    sleeping: bool,
) -> [[SpriteGlyph; SPRITE_WIDTH]; SPRITE_HEIGHT] {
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
        // Floating `z` sleeping mark above the head (top-left cell).
        out[0][0] = SpriteGlyph {
            ch: 'z',
            fg: Some(SLEEP_MUTED),
            bg: None,
        };
    }

    out
}

/// Renders a full 5x2 half-block pixel-art octopus sprite onto a stack-allocated
/// matrix (zero heap allocations).
pub fn render_octopus(
    kind: OctopusKind,
    palette: BeePalette,
) -> [[SpriteGlyph; SPRITE_WIDTH]; SPRITE_HEIGHT] {
    let (grid, sleeping) = match kind {
        OctopusKind::Lead { busy, tick } => {
            if busy {
                let g = if tick % 2 == 0 {
                    &OCTOPUS_LEAD_0
                } else {
                    &OCTOPUS_LEAD_1
                };
                (g, false)
            } else {
                (&OCTOPUS_LEAD_SLEEP, true)
            }
        }
        OctopusKind::Agent { state, tick } => match state {
            AgentState::Running => {
                let g = if tick % 2 == 0 {
                    &OCTOPUS_AGENT_0
                } else {
                    &OCTOPUS_AGENT_1
                };
                (g, false)
            }
            AgentState::Completed => (&OCTOPUS_AGENT_SLEEP, true),
            AgentState::Interrupted | AgentState::Unknown => (&OCTOPUS_AGENT_STOPPED, false),
        },
    };
    render_pixel_grid(grid, palette, false, sleeping)
}

/// Compact 2-cell half-block micro-octopus for degraded 3-line cards.
pub fn render_mini_octopus(
    kind: OctopusKind,
    palette: BeePalette,
) -> [SpriteGlyph; MINI_BEE_WIDTH] {
    match kind {
        OctopusKind::Lead { .. } => [
            SpriteGlyph {
                ch: '▀',
                fg: Some(CROWN_BRIGHT),
                bg: Some(palette.body),
            },
            SpriteGlyph {
                ch: '▀',
                fg: Some(CROWN_BRIGHT),
                bg: Some(palette.shade),
            },
        ],
        OctopusKind::Agent { state, tick } => match state {
            AgentState::Running => [
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(palette.light),
                    bg: Some(palette.body),
                },
                SpriteGlyph {
                    ch: if tick % 2 == 0 { '▄' } else { '▀' },
                    fg: Some(palette.shade),
                    bg: Some(palette.body),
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
                    bg: Some(palette.shade),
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
        BeeKind::Worker { state, tick } => match state {
            AgentState::Running => [
                SpriteGlyph {
                    ch: '▀',
                    fg: Some(palette.light),
                    bg: Some(palette.body),
                },
                SpriteGlyph {
                    ch: if tick % 2 == 0 { '▀' } else { '▄' },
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

const GEMINI_SPARKLE_0: PixelGrid = [
    [
        Pixel::Light,
        Pixel::Empty,
        Pixel::Stripe,
        Pixel::Empty,
        Pixel::Empty,
    ],
    [
        Pixel::Shade,
        Pixel::Body,
        Pixel::Light,
        Pixel::Body,
        Pixel::Shade,
    ],
    [
        Pixel::Empty,
        Pixel::Shade,
        Pixel::Body,
        Pixel::Shade,
        Pixel::Light,
    ],
    [
        Pixel::Empty,
        Pixel::Empty,
        Pixel::Stripe,
        Pixel::Empty,
        Pixel::Empty,
    ],
];

const GEMINI_SPARKLE_1: PixelGrid = [
    [
        Pixel::Empty,
        Pixel::Empty,
        Pixel::Shade,
        Pixel::Empty,
        Pixel::Light,
    ],
    [
        Pixel::Body,
        Pixel::Light,
        Pixel::Light,
        Pixel::Light,
        Pixel::Body,
    ],
    [
        Pixel::Light,
        Pixel::Shade,
        Pixel::Body,
        Pixel::Shade,
        Pixel::Empty,
    ],
    [
        Pixel::Empty,
        Pixel::Empty,
        Pixel::Shade,
        Pixel::Empty,
        Pixel::Empty,
    ],
];

const GEMINI_SPARKLE_IDLE: PixelGrid = [
    [
        Pixel::Empty,
        Pixel::Empty,
        Pixel::Stripe,
        Pixel::Empty,
        Pixel::Empty,
    ],
    [
        Pixel::Stripe,
        Pixel::Shade,
        Pixel::Body,
        Pixel::Shade,
        Pixel::Stripe,
    ],
    [
        Pixel::Empty,
        Pixel::Stripe,
        Pixel::Shade,
        Pixel::Stripe,
        Pixel::Empty,
    ],
    [
        Pixel::Empty,
        Pixel::Empty,
        Pixel::Stripe,
        Pixel::Empty,
        Pixel::Empty,
    ],
];

/// Renders a full 5x2 half-block Gemini 4-point sparkle (`✦`) sprite.
pub fn render_gemini_logo(busy: bool, tick: u64) -> [[SpriteGlyph; SPRITE_WIDTH]; SPRITE_HEIGHT] {
    let grid = if !busy {
        &GEMINI_SPARKLE_IDLE
    } else if tick % 2 == 0 {
        &GEMINI_SPARKLE_0
    } else {
        &GEMINI_SPARKLE_1
    };
    render_pixel_grid(grid, GEMINI_PALETTE, false, false)
}

/// Compact 2-cell Gemini sparkle badge for degraded 3-line cards.
pub fn render_mini_gemini_logo(busy: bool, tick: u64) -> [SpriteGlyph; MINI_BEE_WIDTH] {
    [
        SpriteGlyph {
            ch: '✦',
            fg: Some(if busy {
                GEMINI_PALETTE.light
            } else {
                GEMINI_PALETTE.accent
            }),
            bg: None,
        },
        SpriteGlyph {
            ch: if busy && tick % 2 == 1 { '✧' } else { ' ' },
            fg: Some(GEMINI_PALETTE.stripe),
            bg: None,
        },
    ]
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

// ---------------------------------------------------------------------------
// High-definition RGBA sprites (20x16 -> 80x64, mini 8x8 -> 32x32)
// ---------------------------------------------------------------------------

/// Nearest-neighbor upscale factor for crisp Retina/HiDPI pixel edges.
pub const HD_SCALE: u32 = 4;
/// Logical dimensions of a full `5x2` bee sprite.
pub const HD_LOGICAL_WIDTH: usize = 20;
pub const HD_LOGICAL_HEIGHT: usize = 16;
/// Rasterized RGBA dimensions of a full `5x2` bee sprite (`80x64`).
pub const HD_PIXEL_WIDTH: u32 = (HD_LOGICAL_WIDTH as u32) * HD_SCALE;
pub const HD_PIXEL_HEIGHT: u32 = (HD_LOGICAL_HEIGHT as u32) * HD_SCALE;
/// Logical dimensions of a compact `2x1` mini-bee sprite.
pub const MINI_LOGICAL_SIZE: usize = 8;
/// Rasterized RGBA dimensions of a compact `2x1` mini-bee sprite (`32x32`).
pub const MINI_PIXEL_SIZE: u32 = (MINI_LOGICAL_SIZE as u32) * HD_SCALE;

/// Coral-ruby center gem accent on the Queen Bee's crown.
const CROWN_RUBY_RGBA: [u8; 4] = [0xFF, 0x6B, 0x4A, 0xFF];
/// Rosy blush cheek accent.
const BLUSH_RGBA: [u8; 4] = [0xFF, 0x7A, 0x8A, 0xFF];
/// Pure white 1x1 eye highlight glint.
const EYE_GLINT_RGBA: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
/// Translucent cloud-wing tones (pure white -> pale icy blue -> sky -> slate edge).
const CLOUD_WING_0: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xF2];
const CLOUD_WING_1: [u8; 4] = [0xE2, 0xEE, 0xFF, 0xE2];
const CLOUD_WING_2: [u8; 4] = [0xB8, 0xD0, 0xF0, 0xD0];
const CLOUD_WING_3: [u8; 4] = [0x8D, 0xA8, 0xCC, 0xBC];

/// Per-palette Kitty ID stride; must exceed every `SpriteVariant::slot_index`.
pub const SPRITE_VARIANT_STRIDE: u32 = 32;

/// Specific mascot animation/pose variant for HD terminal graphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpriteVariant {
    QueenWorking0,
    QueenWorking1,
    QueenWaiting,
    WorkerWorking0,
    WorkerWorking1,
    WorkerWaiting,
    WorkerStopped,
    MiniQueen,
    MiniWorkerWorking0,
    MiniWorkerWorking1,
    MiniWorkerWaiting,
    MiniWorkerStopped,
    OctopusLeadWorking0,
    OctopusLeadWorking1,
    OctopusLeadWaiting,
    OctopusAgentWorking0,
    OctopusAgentWorking1,
    OctopusAgentWaiting,
    OctopusAgentStopped,
    MiniOctopusLead,
    MiniOctopusWorking0,
    MiniOctopusWorking1,
    MiniOctopusWaiting,
    MiniOctopusStopped,
    GeminiLogoWorking0,
    GeminiLogoWorking1,
    GeminiLogoIdle,
    MiniGeminiLogo,
}

impl SpriteVariant {
    /// Stable slot index (`0..28`, strictly below [`SPRITE_VARIANT_STRIDE`]) used to derive collision-free Kitty image IDs.
    pub const fn slot_index(self) -> u32 {
        match self {
            Self::QueenWorking0 => 0,
            Self::QueenWorking1 => 1,
            Self::QueenWaiting => 2,
            Self::WorkerWorking0 => 3,
            Self::WorkerWorking1 => 4,
            Self::WorkerWaiting => 5,
            Self::WorkerStopped => 6,
            Self::MiniQueen => 7,
            Self::MiniWorkerWorking0 => 8,
            Self::MiniWorkerWaiting => 9,
            Self::MiniWorkerStopped => 10,
            Self::OctopusLeadWorking0 => 11,
            Self::OctopusLeadWorking1 => 12,
            Self::OctopusLeadWaiting => 13,
            Self::OctopusAgentWorking0 => 14,
            Self::OctopusAgentWorking1 => 15,
            Self::OctopusAgentWaiting => 16,
            Self::OctopusAgentStopped => 17,
            Self::MiniOctopusLead => 18,
            Self::MiniOctopusWorking0 => 19,
            Self::MiniOctopusWaiting => 20,
            Self::MiniOctopusStopped => 21,
            Self::MiniWorkerWorking1 => 22,
            Self::MiniOctopusWorking1 => 23,
            Self::GeminiLogoWorking0 => 24,
            Self::GeminiLogoWorking1 => 25,
            Self::GeminiLogoIdle => 26,
            Self::MiniGeminiLogo => 27,
        }
    }

    pub const fn is_mini(self) -> bool {
        matches!(
            self,
            Self::MiniQueen
                | Self::MiniWorkerWorking0
                | Self::MiniWorkerWorking1
                | Self::MiniWorkerWaiting
                | Self::MiniWorkerStopped
                | Self::MiniOctopusLead
                | Self::MiniOctopusWorking0
                | Self::MiniOctopusWorking1
                | Self::MiniOctopusWaiting
                | Self::MiniOctopusStopped
                | Self::MiniGeminiLogo
        )
    }
}

const _: () = assert!(SpriteVariant::MiniGeminiLogo.slot_index() < SPRITE_VARIANT_STRIDE);

/// Lifecycle brightness/saturation modifier for a worker palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteTone {
    Vibrant,
    Muted,
    Dimmed,
}

impl PaletteTone {
    pub const fn from_state(state: AgentState) -> Self {
        match state {
            AgentState::Running | AgentState::Completed => Self::Vibrant,
            AgentState::Unknown => Self::Muted,
            AgentState::Interrupted => Self::Dimmed,
        }
    }

    const fn slot_offset(self) -> u32 {
        match self {
            Self::Vibrant => 0,
            Self::Muted => 1,
            Self::Dimmed => 2,
        }
    }
}

/// Compact, hashable palette identifier for caching HD sprites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteKey {
    Queen,
    ClaudeLead,
    Gemini,
    Worker { index: u8, tone: PaletteTone },
}

impl PaletteKey {
    pub fn for_worker(name: &str, state: AgentState) -> Self {
        Self::Worker {
            index: worker_palette_index(name) as u8,
            tone: PaletteTone::from_state(state),
        }
    }

    /// Stable palette index (`0..=26`) used to derive collision-free Kitty image IDs.
    pub const fn slot_index(self) -> u32 {
        match self {
            Self::Queen => 0,
            Self::ClaudeLead => 1,
            Self::Gemini => 2,
            Self::Worker { index, tone } => 3 + (index as u32) * 3 + tone.slot_offset(),
        }
    }

    /// Resolves the five-shade [`BeePalette`] represented by this key.
    pub const fn resolve(self) -> BeePalette {
        match self {
            Self::Queen => QUEEN_PALETTE,
            Self::ClaudeLead => CLAUDE_LEAD_PALETTE,
            Self::Gemini => GEMINI_PALETTE,
            Self::Worker { index, tone } => {
                let base = WORKER_PALETTES[(index as usize) % WORKER_PALETTES.len()];
                match tone {
                    PaletteTone::Vibrant => base,
                    PaletteTone::Muted => desaturate_palette(base, 50, 75),
                    PaletteTone::Dimmed => desaturate_palette(base, 25, 55),
                }
            }
        }
    }
}

/// Unique key identifying one rasterized HD sprite image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpriteKey {
    pub variant: SpriteVariant,
    pub palette: PaletteKey,
}

/// Screen-space placement for an HD bee sprite, computed purely during `layout()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpritePlacement {
    pub col: u16,
    pub row: u16,
    pub cols: u16,
    pub rows: u16,
    pub sprite: SpriteKey,
}

/// Rasterized RGBA8888 image ready for upload or PNG encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterizedSprite {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HdPx {
    Empty,
    Light,
    Body,
    Shade,
    Stripe,
    Eye,
    Glint,
    Blush,
    Wing0,
    Wing1,
    Wing2,
    Wing3,
    CrownBright,
    CrownDark,
    CrownRuby,
    SleepZ,
}

const fn color_to_rgba(color: Color, alpha: u8) -> [u8; 4] {
    match color {
        Color::Rgb(r, g, b) => [r, g, b, alpha],
        _ => [0, 0, 0, alpha],
    }
}

const fn resolve_hd_px(px: HdPx, palette: BeePalette, muted_wing: bool) -> [u8; 4] {
    match px {
        HdPx::Empty => [0, 0, 0, 0],
        HdPx::Light => color_to_rgba(palette.light, 0xFF),
        HdPx::Body => color_to_rgba(palette.body, 0xFF),
        HdPx::Shade => color_to_rgba(palette.shade, 0xFF),
        HdPx::Stripe => color_to_rgba(palette.stripe, 0xFF),
        HdPx::Eye => color_to_rgba(EYE_DARK, 0xFF),
        HdPx::Glint => EYE_GLINT_RGBA,
        HdPx::Blush => BLUSH_RGBA,
        HdPx::Wing0 => {
            if muted_wing {
                color_to_rgba(WING_MUTED_LIGHT, 0xD8)
            } else {
                CLOUD_WING_0
            }
        }
        HdPx::Wing1 => {
            if muted_wing {
                color_to_rgba(WING_MUTED_LIGHT, 0xD0)
            } else {
                CLOUD_WING_1
            }
        }
        HdPx::Wing2 => {
            if muted_wing {
                color_to_rgba(WING_MUTED_SHADE, 0xC8)
            } else {
                CLOUD_WING_2
            }
        }
        HdPx::Wing3 => {
            if muted_wing {
                color_to_rgba(WING_MUTED_SHADE, 0xB8)
            } else {
                CLOUD_WING_3
            }
        }
        HdPx::CrownBright => color_to_rgba(CROWN_BRIGHT, 0xFF),
        HdPx::CrownDark => color_to_rgba(CROWN_DARK, 0xFF),
        HdPx::CrownRuby => CROWN_RUBY_RGBA,
        HdPx::SleepZ => color_to_rgba(SLEEP_MUTED, 0xFF),
    }
}

mod hd_grids {
    use super::{
        HD_LOGICAL_HEIGHT, HD_LOGICAL_WIDTH, HdPx,
        HdPx::{
            Blush as R, Body as B, CrownBright as C, CrownDark as K, CrownRuby as J, Empty as O,
            Eye as E, Glint as G, Light as L, Shade as D, SleepZ as Z, Stripe as S, Wing0 as W0,
            Wing1 as W1, Wing2 as W2, Wing3 as W3,
        },
        MINI_LOGICAL_SIZE,
    };

    pub(super) type HdGrid = [[HdPx; HD_LOGICAL_WIDTH]; HD_LOGICAL_HEIGHT];
    pub(super) type MiniHdGrid = [[HdPx; MINI_LOGICAL_SIZE]; MINI_LOGICAL_SIZE];

    /// Base chubby left-facing bee body on a `20x16` logical grid (`x=3..18, y=5..14`).
    const fn base_bee_grid() -> HdGrid {
        [
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O, O, O, O, O, O, S, S, S, S, S, S, S, S, S, O, O, O, O, O],
            [O, O, O, O, O, S, L, L, S, S, L, L, S, S, B, S, O, O, O, O],
            [O, O, O, O, S, L, L, L, S, S, L, L, S, S, B, B, S, O, O, O],
            [O, O, O, S, L, G, E, L, S, S, B, B, S, S, B, B, S, O, O, O],
            [O, O, O, S, B, E, E, B, S, S, B, B, S, S, B, B, S, S, S, O],
            [O, O, O, S, B, R, R, B, S, S, B, B, S, S, D, D, S, O, O, O],
            [O, O, O, O, S, B, D, D, S, S, D, D, S, S, D, S, O, O, O, O],
            [O, O, O, O, O, S, D, D, S, S, D, D, S, S, S, O, O, O, O, O],
            [O, O, O, O, O, O, S, S, S, S, S, S, S, S, O, O, O, O, O, O],
            [O, O, O, O, O, O, O, S, O, O, O, S, O, O, O, O, O, O, O, O],
            [O; HD_LOGICAL_WIDTH],
        ]
    }

    const fn overlay_queen_crown(mut g: HdGrid) -> HdGrid {
        g[2][5] = C;
        g[2][7] = C;
        g[2][9] = C;
        g[3][5] = C;
        g[3][6] = K;
        g[3][7] = J;
        g[3][8] = K;
        g[3][9] = C;
        g[4][5] = K;
        g[4][6] = K;
        g[4][7] = K;
        g[4][8] = K;
        g[4][9] = K;
        g
    }

    const fn overlay_worker_antennae(mut g: HdGrid) -> HdGrid {
        g[4][6] = S;
        g[3][5] = S;
        g[2][4] = L;
        g[4][9] = S;
        g[3][8] = S;
        g[2][7] = L;
        g
    }

    const fn overlay_cloud_wing(mut g: HdGrid, frame1: bool) -> HdGrid {
        if !frame1 {
            g[1][11] = W0;
            g[1][12] = W0;
            g[1][13] = W1;
            g[1][14] = W1;
            g[2][10] = W0;
            g[2][11] = W0;
            g[2][12] = W0;
            g[2][13] = W1;
            g[2][14] = W1;
            g[2][15] = W2;
            g[3][10] = W1;
            g[3][11] = W0;
            g[3][12] = W1;
            g[3][13] = W1;
            g[3][14] = W2;
            g[3][15] = W2;
            g[3][16] = W3;
            g[4][10] = W2;
            g[4][11] = W1;
            g[4][12] = W2;
            g[4][13] = W2;
            g[4][14] = W2;
            g[4][15] = W3;
            g[4][16] = W3;
            g[5][11] = W3;
            g[5][12] = W2;
            g[5][13] = W3;
            g[5][14] = W3;
            g[5][15] = W3;
        } else {
            g[2][11] = W0;
            g[2][12] = W0;
            g[2][13] = W1;
            g[2][14] = W1;
            g[2][15] = W2;
            g[3][10] = W0;
            g[3][11] = W0;
            g[3][12] = W0;
            g[3][13] = W1;
            g[3][14] = W1;
            g[3][15] = W2;
            g[3][16] = W3;
            g[4][10] = W1;
            g[4][11] = W1;
            g[4][12] = W2;
            g[4][13] = W2;
            g[4][14] = W2;
            g[4][15] = W3;
            g[4][16] = W3;
            g[5][11] = W2;
            g[5][12] = W2;
            g[5][13] = W3;
            g[5][14] = W3;
            g[5][15] = W3;
            g[5][16] = W3;
            g[6][12] = W3;
            g[6][13] = W3;
            g[6][14] = W3;
        }
        g
    }

    const fn overlay_tucked_wing(mut g: HdGrid) -> HdGrid {
        g[4][12] = W1;
        g[4][13] = W1;
        g[4][14] = W2;
        g[4][15] = W2;
        g[5][11] = W2;
        g[5][12] = W1;
        g[5][13] = W2;
        g[5][14] = W2;
        g[5][15] = W3;
        g[5][16] = W3;
        g[6][12] = W3;
        g[6][13] = W3;
        g[6][14] = W3;
        g[6][15] = W3;
        g
    }

    const fn overlay_sleeping_face(mut g: HdGrid, with_z: bool) -> HdGrid {
        // Replace 2x2 open eye with closed `-` horizontal eye (`2x1` dark).
        g[8][5] = L;
        g[8][6] = L;
        g[9][5] = E;
        g[9][6] = E;
        if with_z {
            g[0][0] = Z;
            g[0][1] = Z;
            g[0][2] = Z;
            g[1][2] = Z;
            g[2][1] = Z;
            g[3][0] = Z;
            g[3][1] = Z;
            g[3][2] = Z;
        }
        g
    }

    pub(super) const HD_QUEEN_WORKING_0: HdGrid =
        overlay_cloud_wing(overlay_queen_crown(base_bee_grid()), false);
    pub(super) const HD_QUEEN_WORKING_1: HdGrid =
        overlay_cloud_wing(overlay_queen_crown(base_bee_grid()), true);
    pub(super) const HD_QUEEN_WAITING: HdGrid = overlay_sleeping_face(
        overlay_tucked_wing(overlay_queen_crown(base_bee_grid())),
        true,
    );
    pub(super) const HD_WORKER_WORKING_0: HdGrid =
        overlay_cloud_wing(overlay_worker_antennae(base_bee_grid()), false);
    pub(super) const HD_WORKER_WORKING_1: HdGrid =
        overlay_cloud_wing(overlay_worker_antennae(base_bee_grid()), true);
    pub(super) const HD_WORKER_WAITING: HdGrid = overlay_sleeping_face(
        overlay_tucked_wing(overlay_worker_antennae(base_bee_grid())),
        true,
    );
    pub(super) const HD_WORKER_STOPPED: HdGrid = overlay_sleeping_face(
        overlay_tucked_wing(overlay_worker_antennae(base_bee_grid())),
        false,
    );

    pub(super) const HD_MINI_QUEEN: MiniHdGrid = [
        [O, C, O, C, O, C, O, O],
        [O, K, K, J, K, K, W1, O],
        [O, S, L, L, S, B, W2, O],
        [S, L, G, E, S, B, S, O],
        [S, B, R, B, S, D, S, S],
        [O, S, D, D, S, S, O, O],
        [O, O, S, O, S, O, O, O],
        [O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_MINI_WORKER_WORKING: MiniHdGrid = [
        [O, L, O, L, O, W0, W1, O],
        [O, O, S, O, S, W1, W2, O],
        [O, S, L, L, S, B, S, O],
        [S, L, G, E, S, B, S, O],
        [S, B, R, B, S, D, S, S],
        [O, S, D, D, S, S, O, O],
        [O, O, S, O, S, O, O, O],
        [O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_MINI_WORKER_WORKING_1: MiniHdGrid = [
        [O, L, O, L, O, O, W0, W1],
        [O, O, S, O, S, O, W1, W2],
        [O, S, L, L, S, B, S, O],
        [S, L, G, E, S, B, S, O],
        [S, B, R, B, S, D, S, S],
        [O, S, D, D, S, S, O, O],
        [O, O, S, O, S, O, O, O],
        [O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_MINI_WORKER_WAITING: MiniHdGrid = [
        [Z, Z, Z, O, O, O, O, O],
        [O, Z, O, O, L, O, O, O],
        [Z, Z, Z, O, S, W1, W2, O],
        [O, S, L, L, S, B, S, O],
        [S, L, E, E, S, B, S, O],
        [S, B, R, B, S, D, S, S],
        [O, S, D, D, S, S, O, O],
        [O, O, S, O, S, O, O, O],
    ];

    pub(super) const HD_MINI_WORKER_STOPPED: MiniHdGrid = [
        [O, O, O, O, O, O, O, O],
        [O, O, L, O, L, O, O, O],
        [O, O, O, S, O, W1, W2, O],
        [O, S, L, L, S, B, S, O],
        [S, L, E, E, S, B, S, O],
        [S, B, R, B, S, D, S, S],
        [O, S, D, D, S, S, O, O],
        [O, O, S, O, S, O, O, O],
    ];

    /// Chubby Octopus head (`x=4..16, y=3..10`) + 5 curled tentacles (`y=11..15, x=2..18`).
    const fn base_octopus_grid(pose1: bool) -> HdGrid {
        let head: [[HdPx; HD_LOGICAL_WIDTH]; 11] = [
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O; HD_LOGICAL_WIDTH],
            [O, O, O, O, O, O, O, S, S, S, S, S, S, S, O, O, O, O, O, O],
            [O, O, O, O, O, S, S, L, L, L, B, B, B, B, S, S, O, O, O, O],
            [O, O, O, O, S, L, L, L, B, B, B, B, B, B, B, D, S, O, O, O],
            [O, O, O, O, S, L, L, B, B, B, B, B, B, B, B, D, S, O, O, O],
            [O, O, O, O, S, L, G, E, B, B, B, B, B, G, E, D, S, O, O, O],
            [O, O, O, O, S, B, E, E, B, B, B, B, B, E, E, D, S, O, O, O],
            [O, O, O, O, S, R, R, B, B, B, B, B, B, D, R, R, S, O, O, O],
            [O, O, O, O, O, S, B, B, D, D, D, D, D, D, D, S, O, O, O, O],
        ];
        let tentacles: [[HdPx; HD_LOGICAL_WIDTH]; 5] = if !pose1 {
            [
                [O, O, O, S, B, B, S, B, D, S, B, D, S, B, D, S, B, S, O, O],
                [O, O, S, L, B, S, O, S, D, S, B, D, S, D, S, B, L, S, O, O],
                [O, O, S, B, S, O, S, L, D, S, L, D, S, D, L, S, B, S, O, O],
                [O, O, O, S, O, O, S, B, S, O, S, B, S, O, S, B, S, O, O, O],
                [O, O, O, O, O, O, O, S, O, O, O, S, O, O, O, S, O, O, O, O],
            ]
        } else {
            [
                [O, O, S, L, B, S, O, B, D, S, B, D, S, B, D, O, S, B, L, S],
                [O, O, S, B, S, O, S, D, S, O, B, D, O, S, D, S, O, S, B, S],
                [O, O, O, S, O, O, S, B, L, S, B, L, S, L, B, S, O, O, S, O],
                [O, O, O, O, O, O, O, S, B, S, S, B, S, B, S, O, O, O, O, O],
                [O, O, O, O, O, O, O, O, S, O, O, S, O, S, O, O, O, O, O, O],
            ]
        };
        [
            head[0],
            head[1],
            head[2],
            head[3],
            head[4],
            head[5],
            head[6],
            head[7],
            head[8],
            head[9],
            head[10],
            tentacles[0],
            tentacles[1],
            tentacles[2],
            tentacles[3],
            tentacles[4],
        ]
    }

    const fn overlay_octopus_crown(mut g: HdGrid) -> HdGrid {
        g[0][8] = C;
        g[0][10] = C;
        g[0][12] = C;
        g[1][8] = C;
        g[1][9] = K;
        g[1][10] = J;
        g[1][11] = K;
        g[1][12] = C;
        g[2][8] = K;
        g[2][9] = K;
        g[2][10] = K;
        g[2][11] = K;
        g[2][12] = K;
        g
    }

    const fn overlay_octopus_sleeping(mut g: HdGrid, with_z: bool) -> HdGrid {
        // Closed `-` horizontal eyes (2x1 dark).
        g[7][6] = L;
        g[7][7] = B;
        g[8][6] = E;
        g[8][7] = E;
        g[7][13] = B;
        g[7][14] = B;
        g[8][13] = E;
        g[8][14] = E;
        // Tucked compact tentacles.
        g[11] = [O, O, O, O, S, B, B, S, B, D, S, B, D, S, B, S, O, O, O, O];
        g[12] = [O, O, O, O, S, L, S, S, L, D, S, D, L, S, B, S, O, O, O, O];
        g[13] = [O, O, O, O, O, S, O, O, S, S, O, S, S, O, S, O, O, O, O, O];
        g[14] = [O; HD_LOGICAL_WIDTH];
        g[15] = [O; HD_LOGICAL_WIDTH];
        if with_z {
            g[0][0] = Z;
            g[0][1] = Z;
            g[0][2] = Z;
            g[1][2] = Z;
            g[2][1] = Z;
            g[3][0] = Z;
            g[3][1] = Z;
            g[3][2] = Z;
        }
        g
    }

    pub(super) const HD_OCTOPUS_LEAD_WORKING_0: HdGrid =
        overlay_octopus_crown(base_octopus_grid(false));
    pub(super) const HD_OCTOPUS_LEAD_WORKING_1: HdGrid =
        overlay_octopus_crown(base_octopus_grid(true));
    pub(super) const HD_OCTOPUS_LEAD_WAITING: HdGrid =
        overlay_octopus_sleeping(overlay_octopus_crown(base_octopus_grid(false)), true);
    pub(super) const HD_OCTOPUS_AGENT_WORKING_0: HdGrid = base_octopus_grid(false);
    pub(super) const HD_OCTOPUS_AGENT_WORKING_1: HdGrid = base_octopus_grid(true);
    pub(super) const HD_OCTOPUS_AGENT_WAITING: HdGrid =
        overlay_octopus_sleeping(base_octopus_grid(false), true);
    pub(super) const HD_OCTOPUS_AGENT_STOPPED: HdGrid =
        overlay_octopus_sleeping(base_octopus_grid(false), false);

    pub(super) const HD_MINI_OCTOPUS_LEAD: MiniHdGrid = [
        [O, O, C, O, C, O, C, O],
        [O, O, K, K, J, K, K, O],
        [O, O, S, L, L, B, S, O],
        [O, S, L, G, B, E, D, S],
        [O, S, R, B, B, B, R, S],
        [O, O, S, B, D, D, S, O],
        [O, S, L, S, B, S, L, S],
        [O, S, O, S, O, S, O, O],
    ];

    pub(super) const HD_MINI_OCTOPUS_WORKING: MiniHdGrid = [
        [O, O, O, O, O, O, O, O],
        [O, O, S, L, L, B, S, O],
        [O, S, L, L, B, B, D, S],
        [O, S, L, G, B, E, D, S],
        [O, S, R, B, B, B, R, S],
        [O, O, S, B, D, D, S, O],
        [O, S, L, S, B, S, L, S],
        [O, S, O, S, O, S, O, O],
    ];

    pub(super) const HD_MINI_OCTOPUS_WORKING_1: MiniHdGrid = [
        [O, O, O, O, O, O, O, O],
        [O, O, S, L, L, B, S, O],
        [O, S, L, L, B, B, D, S],
        [O, S, L, G, B, E, D, S],
        [O, S, R, B, B, B, R, S],
        [O, O, S, B, D, D, S, O],
        [S, L, S, B, S, L, S, O],
        [S, O, S, O, S, O, S, O],
    ];

    pub(super) const HD_MINI_OCTOPUS_WAITING: MiniHdGrid = [
        [Z, Z, Z, O, O, O, O, O],
        [O, Z, O, S, L, B, S, O],
        [Z, Z, Z, L, B, B, D, S],
        [O, S, L, E, B, E, D, S],
        [O, S, R, B, B, B, R, S],
        [O, O, S, B, D, D, S, O],
        [O, O, S, L, S, L, S, O],
        [O, O, O, S, O, S, O, O],
    ];

    pub(super) const HD_MINI_OCTOPUS_STOPPED: MiniHdGrid = [
        [O, O, O, O, O, O, O, O],
        [O, O, O, S, L, B, S, O],
        [O, O, S, L, B, B, D, S],
        [O, S, L, E, B, E, D, S],
        [O, S, R, B, B, B, R, S],
        [O, O, S, B, D, D, S, O],
        [O, O, S, L, S, L, S, O],
        [O, O, O, S, O, S, O, O],
    ];

    // Smooth curved 4-point Gemini sparkle (`✦`, 20x16 -> 80x64 RGBA)
    // Gradient: L (#ffffff) -> B (#60c5ff) -> D (#4285f4) -> S (#8b5cf6)
    pub(super) const HD_GEMINI_WORKING_0: HdGrid = [
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, G, O, O, O, O, S, D, D, S, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, D, B, B, D, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, D, B, L, L, B, D, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, D, B, L, L, L, L, B, D, O, O, O, O, O, O],
        [O, O, O, O, D, D, B, L, L, L, L, L, L, B, D, D, O, O, O, O],
        [S, S, S, D, B, B, L, L, L, L, L, L, L, L, B, B, D, S, S, S],
        [S, S, S, D, B, B, L, L, L, L, L, L, L, L, B, B, D, S, S, S],
        [O, O, O, O, D, D, B, L, L, L, L, L, L, B, D, D, O, O, O, O],
        [O, O, O, O, O, O, D, B, L, L, L, L, B, D, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, D, B, L, L, B, D, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, D, B, B, D, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, S, D, D, S, O, O, O, O, G, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_GEMINI_WORKING_1: HdGrid = [
        [O, O, O, O, O, O, O, O, O, D, D, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, B, B, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, D, B, B, D, O, O, O, O, G, O, O, O],
        [O, O, O, O, O, O, O, O, B, L, L, B, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, B, L, L, L, L, B, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, B, L, L, L, L, L, L, B, O, O, O, O, O, O],
        [O, O, O, O, B, B, L, L, L, L, L, L, L, L, B, B, O, O, O, O],
        [D, D, B, B, L, L, L, L, L, L, L, L, L, L, L, L, B, B, D, D],
        [D, D, B, B, L, L, L, L, L, L, L, L, L, L, L, L, B, B, D, D],
        [O, O, O, O, B, B, L, L, L, L, L, L, L, L, B, B, O, O, O, O],
        [O, O, O, O, O, O, B, L, L, L, L, L, L, B, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, B, L, L, L, L, B, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, B, L, L, B, O, O, O, O, O, O, O, O],
        [O, O, O, G, O, O, O, O, D, B, B, D, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, B, B, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, D, D, O, O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_GEMINI_IDLE: HdGrid = [
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, S, S, S, S, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, S, D, D, S, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, S, D, B, B, D, S, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, S, D, B, B, B, B, D, S, O, O, O, O, O, O],
        [O, O, O, O, S, S, D, B, B, L, L, B, B, D, S, S, O, O, O, O],
        [S, S, S, S, D, D, B, B, L, L, L, L, B, B, D, D, S, S, S, S],
        [S, S, S, S, D, D, B, B, L, L, L, L, B, B, D, D, S, S, S, S],
        [O, O, O, O, S, S, D, B, B, L, L, B, B, D, S, S, O, O, O, O],
        [O, O, O, O, O, O, S, D, B, B, B, B, D, S, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, S, D, B, B, D, S, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, S, D, D, S, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, S, S, S, S, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, S, S, O, O, O, O, O, O, O, O, O],
    ];

    pub(super) const HD_MINI_GEMINI: MiniHdGrid = [
        [O, O, O, S, S, O, O, O],
        [O, O, O, D, D, O, O, O],
        [O, O, D, B, B, D, O, O],
        [S, D, B, L, L, B, D, S],
        [S, D, B, L, L, B, D, S],
        [O, O, D, B, B, D, O, O],
        [O, O, O, D, D, O, O, O],
        [O, O, O, S, S, O, O, O],
    ];
}

fn upscale_nearest<const W: usize, const H: usize>(
    grid: &[[HdPx; W]; H],
    palette: BeePalette,
    muted_wing: bool,
) -> RasterizedSprite {
    let scale = HD_SCALE as usize;
    let out_w = W * scale;
    let out_h = H * scale;
    let mut rgba = vec![0u8; out_w * out_h * 4];
    for (ly, row) in grid.iter().enumerate() {
        for (lx, &px) in row.iter().enumerate() {
            let color = resolve_hd_px(px, palette, muted_wing);
            if color[3] == 0 {
                continue;
            }
            for sy in 0..scale {
                let py = ly * scale + sy;
                let row_off = py * out_w * 4;
                for sx in 0..scale {
                    let px_idx = row_off + (lx * scale + sx) * 4;
                    rgba[px_idx..px_idx + 4].copy_from_slice(&color);
                }
            }
        }
    }
    RasterizedSprite {
        width: out_w as u32,
        height: out_h as u32,
        rgba,
    }
}

/// Lazily rasterizes an HD sprite into `4x` nearest-neighbor RGBA8888 pixels
/// (`80x64` for full bees, `32x32` for mini-bees).
///
/// Called only by `GfxSession` on cache miss (never during `layout()`).
pub fn rasterize_sprite_rgba(key: SpriteKey) -> RasterizedSprite {
    let palette = key.palette.resolve();
    let muted_wing = matches!(
        key.variant,
        SpriteVariant::WorkerStopped | SpriteVariant::MiniWorkerStopped
    );
    match key.variant {
        SpriteVariant::QueenWorking0 => {
            upscale_nearest(&hd_grids::HD_QUEEN_WORKING_0, palette, muted_wing)
        }
        SpriteVariant::QueenWorking1 => {
            upscale_nearest(&hd_grids::HD_QUEEN_WORKING_1, palette, muted_wing)
        }
        SpriteVariant::QueenWaiting => {
            upscale_nearest(&hd_grids::HD_QUEEN_WAITING, palette, muted_wing)
        }
        SpriteVariant::WorkerWorking0 => {
            upscale_nearest(&hd_grids::HD_WORKER_WORKING_0, palette, muted_wing)
        }
        SpriteVariant::WorkerWorking1 => {
            upscale_nearest(&hd_grids::HD_WORKER_WORKING_1, palette, muted_wing)
        }
        SpriteVariant::WorkerWaiting => {
            upscale_nearest(&hd_grids::HD_WORKER_WAITING, palette, muted_wing)
        }
        SpriteVariant::WorkerStopped => {
            upscale_nearest(&hd_grids::HD_WORKER_STOPPED, palette, muted_wing)
        }
        SpriteVariant::MiniQueen => upscale_nearest(&hd_grids::HD_MINI_QUEEN, palette, muted_wing),
        SpriteVariant::MiniWorkerWorking0 => {
            upscale_nearest(&hd_grids::HD_MINI_WORKER_WORKING, palette, muted_wing)
        }
        SpriteVariant::MiniWorkerWorking1 => {
            upscale_nearest(&hd_grids::HD_MINI_WORKER_WORKING_1, palette, muted_wing)
        }
        SpriteVariant::MiniWorkerWaiting => {
            upscale_nearest(&hd_grids::HD_MINI_WORKER_WAITING, palette, muted_wing)
        }
        SpriteVariant::MiniWorkerStopped => {
            upscale_nearest(&hd_grids::HD_MINI_WORKER_STOPPED, palette, muted_wing)
        }
        SpriteVariant::OctopusLeadWorking0 => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_LEAD_WORKING_0, palette, false)
        }
        SpriteVariant::OctopusLeadWorking1 => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_LEAD_WORKING_1, palette, false)
        }
        SpriteVariant::OctopusLeadWaiting => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_LEAD_WAITING, palette, false)
        }
        SpriteVariant::OctopusAgentWorking0 => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_AGENT_WORKING_0, palette, false)
        }
        SpriteVariant::OctopusAgentWorking1 => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_AGENT_WORKING_1, palette, false)
        }
        SpriteVariant::OctopusAgentWaiting => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_AGENT_WAITING, palette, false)
        }
        SpriteVariant::OctopusAgentStopped => {
            upscale_nearest(&hd_grids::HD_OCTOPUS_AGENT_STOPPED, palette, false)
        }
        SpriteVariant::MiniOctopusLead => {
            upscale_nearest(&hd_grids::HD_MINI_OCTOPUS_LEAD, palette, false)
        }
        SpriteVariant::MiniOctopusWorking0 => {
            upscale_nearest(&hd_grids::HD_MINI_OCTOPUS_WORKING, palette, false)
        }
        SpriteVariant::MiniOctopusWorking1 => {
            upscale_nearest(&hd_grids::HD_MINI_OCTOPUS_WORKING_1, palette, false)
        }
        SpriteVariant::MiniOctopusWaiting => {
            upscale_nearest(&hd_grids::HD_MINI_OCTOPUS_WAITING, palette, false)
        }
        SpriteVariant::MiniOctopusStopped => {
            upscale_nearest(&hd_grids::HD_MINI_OCTOPUS_STOPPED, palette, false)
        }
        SpriteVariant::GeminiLogoWorking0 => {
            upscale_nearest(&hd_grids::HD_GEMINI_WORKING_0, palette, false)
        }
        SpriteVariant::GeminiLogoWorking1 => {
            upscale_nearest(&hd_grids::HD_GEMINI_WORKING_1, palette, false)
        }
        SpriteVariant::GeminiLogoIdle => upscale_nearest(&hd_grids::HD_GEMINI_IDLE, palette, false),
        SpriteVariant::MiniGeminiLogo => upscale_nearest(&hd_grids::HD_MINI_GEMINI, palette, false),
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
        // Crown sits on top row cols 0..=2.
        assert_eq!(sprite[0][0].fg, Some(CROWN_BRIGHT));
        assert_eq!(sprite[0][1].fg, Some(CROWN_BRIGHT));
        assert_eq!(sprite[0][2].fg, Some(CROWN_BRIGHT));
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
        assert_ne!(awake[0][0].ch, 'z');
        assert!(awake.iter().flatten().all(|g| g.ch != 'z'));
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

    fn hd_pixel_at(sprite: &RasterizedSprite, lx: usize, ly: usize) -> [u8; 4] {
        let px = lx * HD_SCALE as usize;
        let py = ly * HD_SCALE as usize;
        let idx = (py * sprite.width as usize + px) * 4;
        [
            sprite.rgba[idx],
            sprite.rgba[idx + 1],
            sprite.rgba[idx + 2],
            sprite.rgba[idx + 3],
        ]
    }

    #[test]
    fn hd_full_and_mini_sprites_rasterize_to_expected_dimensions_and_4x_blocks() {
        let queen = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::QueenWorking0,
            palette: PaletteKey::Queen,
        });
        assert_eq!(queen.width, 80);
        assert_eq!(queen.height, 64);
        assert_eq!(queen.rgba.len(), 80 * 64 * 4);
        // Top-left corner is transparent, and every 4x4 block is uniform (nearest-neighbor).
        assert_eq!(hd_pixel_at(&queen, 0, 0), [0, 0, 0, 0]);
        for ly in 0..HD_LOGICAL_HEIGHT {
            for lx in 0..HD_LOGICAL_WIDTH {
                let first = hd_pixel_at(&queen, lx, ly);
                for dy in 0..4 {
                    for dx in 0..4 {
                        let px = lx * 4 + dx;
                        let py = ly * 4 + dy;
                        let idx = (py * 80 + px) * 4;
                        assert_eq!(&queen.rgba[idx..idx + 4], &first);
                    }
                }
            }
        }

        let mini = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::MiniQueen,
            palette: PaletteKey::Queen,
        });
        assert_eq!(mini.width, 32);
        assert_eq!(mini.height, 32);
        assert_eq!(mini.rgba.len(), 32 * 32 * 4);
    }

    #[test]
    fn hd_queen_working_vs_waiting_and_flutter_frames_match_anatomy() {
        let q0 = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::QueenWorking0,
            palette: PaletteKey::Queen,
        });
        let q1 = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::QueenWorking1,
            palette: PaletteKey::Queen,
        });
        let qw = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::QueenWaiting,
            palette: PaletteKey::Queen,
        });
        // Crown ruby accent + bright crown tips present on all Queen variants.
        assert_eq!(hd_pixel_at(&q0, 7, 3), CROWN_RUBY_RGBA);
        assert_eq!(hd_pixel_at(&qw, 7, 3), CROWN_RUBY_RGBA);
        assert_eq!(hd_pixel_at(&qw, 5, 2), color_to_rgba(CROWN_BRIGHT, 0xFF));
        // Working has 1x1 white glint in 2x2 eye and no `z`; flutter frames differ.
        assert_eq!(hd_pixel_at(&q0, 5, 8), EYE_GLINT_RGBA);
        assert_eq!(hd_pixel_at(&q0, 0, 0), [0, 0, 0, 0]);
        assert_ne!(q0.rgba, q1.rgba);
        // Waiting Queen has sleeping `z` in top-left and closed horizontal `-` eye.
        assert_eq!(hd_pixel_at(&qw, 0, 0), color_to_rgba(SLEEP_MUTED, 0xFF));
        assert_eq!(hd_pixel_at(&qw, 5, 9), color_to_rgba(EYE_DARK, 0xFF));
        assert_eq!(hd_pixel_at(&qw, 6, 9), color_to_rgba(EYE_DARK, 0xFF));
        assert_eq!(hd_pixel_at(&qw, 5, 10), BLUSH_RGBA);
    }

    #[test]
    fn hd_worker_uses_deterministic_palette_and_unique_slot_ids() {
        let key_a = PaletteKey::for_worker("swarm-align-dev", AgentState::Running);
        let key_b = PaletteKey::for_worker("swarm-align-dev", AgentState::Interrupted);
        assert_eq!(
            key_a.resolve(),
            effective_worker_palette("swarm-align-dev", AgentState::Running)
        );
        assert_eq!(
            key_b.resolve(),
            effective_worker_palette("swarm-align-dev", AgentState::Interrupted)
        );
        let mut seen = std::collections::HashSet::new();
        let variants = [
            SpriteVariant::QueenWorking0,
            SpriteVariant::QueenWorking1,
            SpriteVariant::QueenWaiting,
            SpriteVariant::WorkerWorking0,
            SpriteVariant::WorkerWorking1,
            SpriteVariant::WorkerWaiting,
            SpriteVariant::WorkerStopped,
            SpriteVariant::MiniQueen,
            SpriteVariant::MiniWorkerWorking0,
            SpriteVariant::MiniWorkerWorking1,
            SpriteVariant::MiniWorkerWaiting,
            SpriteVariant::MiniWorkerStopped,
            SpriteVariant::OctopusLeadWorking0,
            SpriteVariant::OctopusLeadWorking1,
            SpriteVariant::OctopusLeadWaiting,
            SpriteVariant::OctopusAgentWorking0,
            SpriteVariant::OctopusAgentWorking1,
            SpriteVariant::OctopusAgentWaiting,
            SpriteVariant::OctopusAgentStopped,
            SpriteVariant::MiniOctopusLead,
            SpriteVariant::MiniOctopusWorking0,
            SpriteVariant::MiniOctopusWorking1,
            SpriteVariant::MiniOctopusWaiting,
            SpriteVariant::MiniOctopusStopped,
            SpriteVariant::GeminiLogoWorking0,
            SpriteVariant::GeminiLogoWorking1,
            SpriteVariant::GeminiLogoIdle,
            SpriteVariant::MiniGeminiLogo,
        ];
        for idx in 0..WORKER_PALETTES.len() as u8 {
            for tone in [
                PaletteTone::Vibrant,
                PaletteTone::Muted,
                PaletteTone::Dimmed,
            ] {
                let p = PaletteKey::Worker { index: idx, tone };
                for v in variants {
                    let id = p.slot_index() * SPRITE_VARIANT_STRIDE + v.slot_index();
                    assert!(seen.insert(id), "duplicate slot id {id}");
                }
            }
        }
        for p in [
            PaletteKey::Queen,
            PaletteKey::ClaudeLead,
            PaletteKey::Gemini,
        ] {
            for v in variants {
                let id = p.slot_index() * SPRITE_VARIANT_STRIDE + v.slot_index();
                assert!(seen.insert(id), "duplicate lead slot id {id}");
            }
        }
    }

    #[test]
    fn hd_and_halfblock_octopus_sprites_render_crown_tentacles_and_z() {
        let lead_hb = render_octopus(
            OctopusKind::Lead {
                busy: true,
                tick: 0,
            },
            CLAUDE_LEAD_PALETTE,
        );
        assert_eq!(lead_hb[0][1].fg, Some(CROWN_BRIGHT));
        assert_eq!(lead_hb[0][3].fg, Some(CROWN_BRIGHT));
        let lead_hb1 = render_octopus(
            OctopusKind::Lead {
                busy: true,
                tick: 1,
            },
            CLAUDE_LEAD_PALETTE,
        );
        assert_ne!(lead_hb, lead_hb1, "tentacles should wiggle across ticks");

        let idle_hb = render_octopus(
            OctopusKind::Lead {
                busy: false,
                tick: 0,
            },
            CLAUDE_LEAD_PALETTE,
        );
        assert_eq!(idle_hb[0][0].ch, 'z');
        assert_eq!(idle_hb[0][0].fg, Some(SLEEP_MUTED));

        let o0 = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::OctopusLeadWorking0,
            palette: PaletteKey::ClaudeLead,
        });
        let o1 = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::OctopusLeadWorking1,
            palette: PaletteKey::ClaudeLead,
        });
        let ow = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::OctopusLeadWaiting,
            palette: PaletteKey::ClaudeLead,
        });
        assert_eq!((o0.width, o0.height), (80, 64));
        assert_ne!(o0.rgba, o1.rgba);
        assert_eq!(hd_pixel_at(&o0, 10, 1), CROWN_RUBY_RGBA);
        assert_eq!(hd_pixel_at(&o0, 6, 7), EYE_GLINT_RGBA);
        assert_eq!(hd_pixel_at(&o0, 0, 0), [0, 0, 0, 0]);
        assert_eq!(hd_pixel_at(&ow, 0, 0), color_to_rgba(SLEEP_MUTED, 0xFF));
        assert_eq!(hd_pixel_at(&ow, 6, 8), color_to_rgba(EYE_DARK, 0xFF));
        assert_eq!(hd_pixel_at(&ow, 5, 9), BLUSH_RGBA);

        for variant in [
            SpriteVariant::MiniOctopusLead,
            SpriteVariant::MiniOctopusWorking0,
            SpriteVariant::MiniOctopusWorking1,
            SpriteVariant::MiniOctopusWaiting,
            SpriteVariant::MiniOctopusStopped,
        ] {
            let mini = rasterize_sprite_rgba(SpriteKey {
                variant,
                palette: PaletteKey::ClaudeLead,
            });
            assert_eq!((mini.width, mini.height), (32, 32));
            assert!(mini.rgba.iter().any(|&b| b != 0));
        }
    }
}
