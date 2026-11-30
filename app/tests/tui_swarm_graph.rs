//! Antigravity Swarm TUI visuals: Queen Bee coordinator, tinted per-worker
//! pixel-art bees, lifecycle states (working / waiting / stopped / unknown),
//! hierarchical tree preservation (depth 2+), non-swarm non-regression, and
//! graceful degradation across narrow/short terminal sizes.

mod common;

use app::tui::console::Console;
use app::tui::draw::draw;
use app::tui::frame::{Frame, Region, width_by_grapheme};
use app::tui::graph::{FrameNode, Stage};
use app::tui::layout::{MainSession, Snapshot, View, layout, layout_with_stage};
use app::tui::swarm_art::{
    CROWN_BRIGHT, QUEEN_PALETTE, SLEEP_MUTED, STOPPED_COLOR, WORKING_GREEN,
    effective_worker_palette, is_swarm_session, worker_palette,
};
use app::tui::theme::Theme;
use chrono::{DateTime, TimeDelta, Utc};
use domain::{
    AgentId, AgentMeta, AgentNode, LogEntry, LogKind, Origin, SessionPlatform, Tokens, Tree,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkerState {
    Working,
    Waiting,
    Stopped,
    Unknown,
}

struct NodeSpec<'a> {
    id: &'a str,
    parent: Option<&'a str>,
    kind: Option<&'a str>,
    description: Option<&'a str>,
    model: Option<&'a str>,
    state: WorkerState,
}

fn fixed_now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).expect("valid instant")
}

fn build_snapshot(
    platform: Option<SessionPlatform>,
    busy: bool,
    advisor: Option<&str>,
    specs: &[NodeSpec<'_>],
    logs: Vec<LogEntry>,
) -> Snapshot {
    let now = fixed_now();
    let nodes: Vec<AgentNode> = specs
        .iter()
        .map(|s| AgentNode {
            id: AgentId::new(s.id),
            meta: Some(AgentMeta {
                kind: s.kind.map(str::to_owned),
                description: s.description.map(str::to_owned),
                tool_use_id: None,
                depth: None,
                parent: s.parent.map(AgentId::new),
                model: s.model.map(str::to_owned),
                finished: (s.state == WorkerState::Waiting).then_some(true),
                stopped_by_user: (s.state == WorkerState::Stopped).then_some(true),
            }),
            meta_mtime: None,
            transcript_mtime: (s.state == WorkerState::Working)
                .then(|| now - TimeDelta::seconds(1)),
        })
        .collect();
    let tree = Tree::build(
        &nodes,
        &HashMap::new(),
        &HashMap::new(),
        now,
        TimeDelta::seconds(300),
    );
    Snapshot {
        session: MainSession {
            id: Some("swarm-session-1234".into()),
            directory: Some("/work/agent-monitor".into()),
            git_branch: Some("feat/swarm-ui".into()),
            version: Some("2.1.0".into()),
            platform,
            model: Some("gemini-4-neon-high".into()),
            effort: Some("high".into()),
            advisor: advisor.map(str::to_owned),
            busy,
        },
        counts: tree.counts(),
        tree,
        log_entries: logs,
        tokens: Tokens::ZERO,
        warnings: Vec::new(),
        config_warnings: Vec::new(),
        unrecognized: 0,
        malformed: 0,
        view: View::default(),
        theme: Theme::default(),
        now,
        cpu: Some(1.2),
        tick: 0,
        graph_height: None,
        session_color: None,
        console: Console::Closed,
    }
}

fn sample_swarm_snapshot() -> Snapshot {
    let now = fixed_now();
    let specs = [
        NodeSpec {
            id: "w-cli-dev",
            parent: None,
            kind: Some("swarm"),
            description: Some("cli-dev"),
            model: Some("gemini-4-neon-high"),
            state: WorkerState::Waiting,
        },
        NodeSpec {
            id: "w-discovery",
            parent: None,
            kind: Some("swarm"),
            description: Some("discovery-dev"),
            model: Some("gemini-4-neon-high"),
            state: WorkerState::Working,
        },
        NodeSpec {
            id: "w-monitor",
            parent: None,
            kind: Some("swarm"),
            description: Some("monitor"),
            model: Some("gemini-4-hydrogen-high"),
            state: WorkerState::Stopped,
        },
        NodeSpec {
            id: "w-tree-dev",
            parent: None,
            kind: Some("swarm"),
            description: Some("swarm-tree-dev"),
            model: Some("gemini-4-neon-high"),
            state: WorkerState::Working,
        },
        NodeSpec {
            id: "w-unknown",
            parent: None,
            kind: Some("swarm"),
            description: Some("scout"),
            model: None,
            state: WorkerState::Unknown,
        },
    ];
    let logs = vec![
        LogEntry {
            timestamp: now,
            seq: 1,
            origin: Origin::Main,
            kind: LogKind::Tool,
            text: "swarm add workers".into(),
        },
        LogEntry {
            timestamp: now,
            seq: 2,
            origin: Origin::Subagent(AgentId::new("w-discovery")),
            kind: LogKind::Tool,
            text: "read discovery.rs".into(),
        },
    ];
    build_snapshot(Some(SessionPlatform::Antigravity), true, None, &specs, logs)
}

fn drawn_buffer(frame: &Frame) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(frame.width, frame.height)).expect("term");
    terminal.draw(|f| draw(f, frame)).expect("draw");
    terminal.backend().buffer().clone()
}

fn node_text(frame: &Frame, node: &FrameNode) -> Vec<String> {
    let block = frame.block(Region::Graph).expect("graph");
    (0..node.area.height)
        .map(|r| {
            let line = &block.lines[(node.area.y - block.area.y + r) as usize];
            line.chars()
                .skip((node.area.x - block.area.x) as usize)
                .take(node.area.width as usize)
                .collect()
        })
        .collect()
}

fn root_text(frame: &Frame) -> Vec<String> {
    let block = frame.block(Region::Graph).expect("graph");
    let root = frame.graph.root.expect("root");
    (0..root.height)
        .map(|r| {
            let line = &block.lines[(root.y - block.area.y + r) as usize];
            line.chars()
                .skip((root.x - block.area.x) as usize)
                .take(root.width as usize)
                .collect()
        })
        .collect()
}

fn assert_frame_geometry(frame: &Frame) {
    let (rx, ry): (u16, u16) = if frame.outline.is_some() {
        (2, 1)
    } else {
        (0, 0)
    };
    let mut y = ry;
    for b in &frame.blocks {
        assert_eq!(b.area.y, y, "{:?} y mismatch", b.region);
        assert_eq!(b.area.x, rx, "{:?} x mismatch", b.region);
        assert_eq!(b.area.width, frame.width - 2 * rx);
        assert!(b.lines.len() <= b.area.height as usize);
        for line in &b.lines {
            assert!(
                width_by_grapheme(line) <= b.area.width as usize,
                "{:?} overflow ({} > {}): {line:?}",
                b.region,
                width_by_grapheme(line),
                b.area.width
            );
        }
        y += b.area.height;
    }
    assert_eq!(y, frame.height - ry);
    for p in &frame.graph.pixel_cells {
        assert!(
            p.x < frame.width && p.y < frame.height,
            "pixel cell out of bounds: {p:?} for {}x{}",
            frame.width,
            frame.height
        );
    }
}

#[test]
fn swarm_visuals_activate_only_for_antigravity_with_swarm_kind() {
    let swarm_snap = sample_swarm_snapshot();
    assert!(is_swarm_session(&swarm_snap));
    let swarm_frame = layout(&swarm_snap, 140, 45);
    assert!(swarm_frame.text(Region::Graph).contains("coordinator"));
    assert!(swarm_frame.text(Region::Graph).contains('♛'));
    assert!(!swarm_frame.graph.pixel_cells.is_empty());

    // Claude Code session even with kind == "swarm" must NOT activate Swarm visuals.
    let claude_snap = build_snapshot(
        Some(SessionPlatform::ClaudeCode),
        true,
        None,
        &[NodeSpec {
            id: "c1",
            parent: None,
            kind: Some("swarm"),
            description: Some("worker"),
            model: Some("claude-sonnet-4-5"),
            state: WorkerState::Working,
        }],
        Vec::new(),
    );
    assert!(!is_swarm_session(&claude_snap));
    let claude_frame = layout(&claude_snap, 140, 40);
    assert!(claude_frame.text(Region::Graph).contains("main session"));
    assert!(!claude_frame.text(Region::Graph).contains("coordinator"));
    assert!(claude_frame.graph.pixel_cells.is_empty());

    // Regular Antigravity session without any kind == "swarm" node must NOT activate Swarm visuals.
    let regular_ag = build_snapshot(
        Some(SessionPlatform::Antigravity),
        true,
        None,
        &[NodeSpec {
            id: "ag1",
            parent: None,
            kind: Some("Explore"),
            description: Some("scan repo"),
            model: Some("gemini-4-neon-high"),
            state: WorkerState::Working,
        }],
        Vec::new(),
    );
    assert!(!is_swarm_session(&regular_ag));
    let ag_frame = layout(&regular_ag, 140, 40);
    assert!(ag_frame.text(Region::Graph).contains("main session"));
    assert!(!ag_frame.text(Region::Graph).contains('♛'));
    assert!(ag_frame.graph.pixel_cells.is_empty());

    // Unknown platform with kind == "swarm" must NOT activate Swarm visuals.
    let unknown_plat = build_snapshot(
        None,
        true,
        None,
        &[NodeSpec {
            id: "u1",
            parent: None,
            kind: Some("swarm"),
            description: Some("worker"),
            model: None,
            state: WorkerState::Working,
        }],
        Vec::new(),
    );
    assert!(!is_swarm_session(&unknown_plat));
}

#[test]
fn coordinator_queen_bee_renders_crown_half_blocks_and_session_info() {
    let snap = sample_swarm_snapshot();
    let frame = layout(&snap, 140, 45);
    assert_frame_geometry(&frame);
    let root_lines = root_text(&frame);
    let joined = root_lines.join("\n");

    // Coordinator title + crown badge, model, effort graphic, and working indicator.
    assert!(root_lines[0].contains("coordinator ♛"), "{joined}");
    assert!(joined.contains("gem-4-neon"), "{joined}");
    assert!(joined.contains("▮▮▮▯▯ high"), "{joined}");
    assert!(joined.contains("● working"), "{joined}");
    // Pixel-art half-block bee silhouette present inside the coordinator card.
    assert!(
        joined.contains('▀') && joined.contains('▄') && joined.contains('█'),
        "queen bee half-blocks missing:\n{joined}"
    );

    // Drawn buffer paints gold coordinator border/crown and RGB half-block fg/bg cells.
    let buf = drawn_buffer(&frame);
    let root = frame.graph.root.expect("root");
    assert_eq!(buf[(root.x, root.y)].fg, QUEEN_PALETTE.accent);

    let mut saw_crown_rgb = false;
    let mut saw_half_block_fg_bg = false;
    for y in root.y..root.y + root.height {
        for x in root.x..root.x + root.width {
            let cell = &buf[(x, y)];
            if cell.fg == CROWN_BRIGHT {
                saw_crown_rgb = true;
            }
            if cell.symbol() == "▀"
                && matches!(cell.fg, Color::Rgb(_, _, _))
                && matches!(cell.bg, Color::Rgb(_, _, _))
            {
                saw_half_block_fg_bg = true;
            }
        }
    }
    assert!(saw_crown_rgb, "queen bee gold crown color missing");
    assert!(
        saw_half_block_fg_bg,
        "queen bee half-block dual fg/bg pixel cell missing"
    );

    // Idle coordinator shows `○ waiting` instead of `● working`.
    let mut idle_snap = snap;
    idle_snap.session.busy = false;
    let idle_root = root_text(&layout(&idle_snap, 140, 45)).join("\n");
    assert!(idle_root.contains("○ waiting"), "{idle_root}");
}

#[test]
fn worker_bees_display_all_four_lifecycle_states_and_per_worker_colors() {
    let snap = sample_swarm_snapshot();
    let frame = layout(&snap, 140, 50);
    assert_frame_geometry(&frame);
    assert_eq!(frame.graph.stage, Stage::Full);
    assert_eq!(frame.graph.nodes.len(), 5, "all 5 swarm workers rendered");

    let buf = drawn_buffer(&frame);
    let by_id = |id: &str| {
        frame
            .graph
            .nodes
            .iter()
            .find(|n| n.id.as_str() == id)
            .expect(id)
    };

    // 1. Running worker (`discovery-dev`): awake bee, solid border, green `● working`, vibrant border+label.
    let running = by_id("w-discovery");
    let running_txt = node_text(&frame, running).join("\n");
    assert!(running_txt.contains("discovery-dev"), "{running_txt}");
    assert!(running_txt.contains("● working"), "{running_txt}");
    assert!(running_txt.contains('▀') && running_txt.contains('█'));
    assert!(!running_txt.contains(" z "));
    assert_eq!(
        buf[(running.area.x, running.area.y)].fg,
        worker_palette("discovery-dev").accent
    );

    // 2. Waiting worker (`cli-dev`, Completed): sleeping `z` mark above head, `○ waiting`, vibrant border color.
    let waiting = by_id("w-cli-dev");
    let waiting_lines = node_text(&frame, waiting);
    let waiting_txt = waiting_lines.join("\n");
    assert!(waiting_txt.contains("cli-dev"), "{waiting_txt}");
    assert!(waiting_txt.contains("○ waiting"), "{waiting_txt}");
    assert!(
        waiting_lines[1].contains('z'),
        "sleeping worker must show `z` above bee head:\n{waiting_txt}"
    );
    assert_eq!(
        buf[(waiting.area.x, waiting.area.y)].fg,
        worker_palette("cli-dev").accent
    );

    // 3. Stopped worker (`monitor`, Interrupted): dimmed/desaturated border + `× stopped`.
    let stopped = by_id("w-monitor");
    let stopped_txt = node_text(&frame, stopped).join("\n");
    assert!(stopped_txt.contains("monitor"), "{stopped_txt}");
    assert!(stopped_txt.contains("× stopped"), "{stopped_txt}");
    let stopped_border = buf[(stopped.area.x, stopped.area.y)].fg;
    assert_eq!(
        stopped_border,
        effective_worker_palette("monitor", domain::AgentState::Interrupted).accent
    );
    assert_ne!(stopped_border, worker_palette("monitor").accent);

    // 4. Unknown worker (`scout`): muted bee + `? unknown`.
    let unknown = by_id("w-unknown");
    let unknown_txt = node_text(&frame, unknown).join("\n");
    assert!(unknown_txt.contains("scout"), "{unknown_txt}");
    assert!(unknown_txt.contains("? unknown"), "{unknown_txt}");
    assert_eq!(
        buf[(unknown.area.x, unknown.area.y)].fg,
        effective_worker_palette("scout", domain::AgentState::Unknown).accent
    );

    // Legend reflects swarm coordinator + working/waiting/stopped counts.
    let legend = frame.text(Region::Legend);
    assert!(legend.contains("♛ coordinator"), "{legend}");
    assert!(legend.contains("● 2 working"), "{legend}");
    assert!(legend.contains("○ 1 waiting"), "{legend}");
    assert!(legend.contains("× 1 stopped"), "{legend}");

    // Log actors use coordinator gold and worker accent color.
    let log_text = frame.text(Region::Log);
    assert!(log_text.contains("coordinator"), "{log_text}");
    assert!(log_text.contains("discovery-dev"), "{log_text}");
    let log_block = frame.block(Region::Log).expect("log");
    let mut saw_coord_gold = false;
    let mut saw_worker_accent = false;
    let disc_accent = worker_palette("discovery-dev").accent;
    for y in log_block.area.y..log_block.area.y + log_block.area.height {
        for x in log_block.area.x..log_block.area.x + log_block.area.width {
            let fg = buf[(x, y)].fg;
            if fg == QUEEN_PALETTE.accent {
                saw_coord_gold = true;
            }
            if fg == disc_accent {
                saw_worker_accent = true;
            }
        }
    }
    assert!(saw_coord_gold, "coordinator log actor should be gold");
    assert!(saw_worker_accent, "worker log actor should match bee color");

    // Verify status colors exist in graph highlights.
    assert!(
        frame
            .graph
            .highlights
            .iter()
            .any(|h| h.color == WORKING_GREEN)
    );
    assert!(
        frame
            .graph
            .highlights
            .iter()
            .any(|h| h.color == SLEEP_MUTED)
    );
    assert!(
        frame
            .graph
            .highlights
            .iter()
            .any(|h| h.color == STOPPED_COLOR)
    );
}

#[test]
fn all_waiting_swarm_workers_remain_visible_without_empty_placeholder() {
    let snap = build_snapshot(
        Some(SessionPlatform::Antigravity),
        false,
        None,
        &[
            NodeSpec {
                id: "w1",
                parent: None,
                kind: Some("swarm"),
                description: Some("alpha"),
                model: Some("gemini-4-neon-high"),
                state: WorkerState::Waiting,
            },
            NodeSpec {
                id: "w2",
                parent: None,
                kind: Some("swarm"),
                description: None, // falls back to short id `w2`
                model: None,
                state: WorkerState::Waiting,
            },
        ],
        Vec::new(),
    );
    let frame = layout(&snap, 120, 30);
    assert_frame_geometry(&frame);
    let graph = frame.text(Region::Graph);
    assert_eq!(frame.graph.nodes.len(), 2);
    assert!(graph.contains("alpha"), "{graph}");
    assert!(graph.contains("w2"), "fallback to short id:\n{graph}");
    assert!(!graph.contains("(no agents running)"), "{graph}");
}

#[test]
fn hierarchical_swarm_tree_renders_depth_2_helpers_and_connectors() {
    let snap = build_snapshot(
        Some(SessionPlatform::Antigravity),
        true,
        Some("gemini-4-pro"),
        &[
            NodeSpec {
                id: "w-lead",
                parent: None,
                kind: Some("swarm"),
                description: Some("lead-dev"),
                model: Some("gemini-4-neon-high"),
                state: WorkerState::Working,
            },
            NodeSpec {
                id: "w-helper",
                parent: Some("w-lead"),
                kind: Some("swarm"),
                description: Some("helper-bee"),
                model: Some("gemini-4-hydrogen-high"),
                state: WorkerState::Working,
            },
            NodeSpec {
                id: "sub-explore",
                parent: Some("w-lead"),
                kind: Some("Explore"),
                description: Some("inspect layout"),
                model: Some("gemini-4-flash"),
                state: WorkerState::Working,
            },
        ],
        Vec::new(),
    );

    let frame = layout(&snap, 160, 40);
    assert_frame_geometry(&frame);
    assert_eq!(frame.graph.stage, Stage::Full);
    assert_eq!(frame.graph.total_columns, 2);
    assert_eq!(frame.graph.visible_columns, 2);
    assert_eq!(frame.graph.nodes.len(), 3);

    let lead = frame
        .graph
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "w-lead")
        .expect("lead");
    let helper = frame
        .graph
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "w-helper")
        .expect("helper");
    let explore = frame
        .graph
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sub-explore")
        .expect("explore");

    assert_eq!(lead.column, 1);
    assert_eq!(helper.column, 2);
    assert_eq!(explore.column, 2);
    assert!(helper.area.x > lead.area.x + lead.area.width);
    assert!(explore.area.x == helper.area.x);

    // Verify tree connectors (`•`, branch trunk, `┈`, `▶`) arrive at every node's vertical center.
    let buf = drawn_buffer(&frame);
    for node in &frame.graph.nodes {
        let (ax, ay) = node.arrow;
        assert_eq!(ax, node.area.x - 1);
        assert_eq!(ay, node.area.vertical_center());
        assert_eq!(buf[(ax, ay)].symbol(), "▶");
        assert_eq!(buf[(ax - 1, ay)].symbol(), "┈");
    }

    // Both swarm helper and non-swarm nested subagent appear in the rendered graph.
    let graph_text = frame.text(Region::Graph);
    assert!(graph_text.contains("lead-dev"), "{graph_text}");
    assert!(graph_text.contains("helper-bee"), "{graph_text}");
    assert!(graph_text.contains("inspect layout"), "{graph_text}");
}

#[test]
fn swarm_degrades_gracefully_across_tight_heights_and_narrow_widths() {
    let snap = sample_swarm_snapshot();

    // Tall & wide -> Stage::Full (5-line bee cards).
    let full = layout(&snap, 140, 45);
    assert_eq!(full.graph.stage, Stage::Full);
    assert_eq!(full.graph.node_height, 5);
    assert_eq!(full.graph.hidden, 0);

    // Medium height (5 workers * 5 = 25 lines won't fit, but 5 * 3 = 15 lines DOES fit in Stage::NoName!).
    let compact = layout(&snap, 120, 26);
    assert_frame_geometry(&compact);
    assert_eq!(compact.graph.stage, Stage::NoName);
    assert_eq!(compact.graph.node_height, 3);
    assert_eq!(compact.graph.hidden, 0);
    assert!(
        !compact.graph.pixel_cells.is_empty(),
        "compact 3-line cards still render micro-bees"
    );

    // Explicitly test every forced stage renders cleanly without panicking.
    for stage in Stage::ALL {
        let f = layout_with_stage(&snap, 120, 40, Some(stage));
        assert_frame_geometry(&f);
        let _ = drawn_buffer(&f);
    }

    // Stress sweep over tiny, narrow, and wide dimensions with non-ASCII / CJK / emoji worker names.
    let unicode_snap = build_snapshot(
        Some(SessionPlatform::Antigravity),
        true,
        Some("gemini-4-pro"),
        &[
            NodeSpec {
                id: "u1",
                parent: None,
                kind: Some("swarm"),
                description: Some("日本語🐝ワーカー"),
                model: Some("gemini-4-neon-high"),
                state: WorkerState::Working,
            },
            NodeSpec {
                id: "u2",
                parent: Some("u1"),
                kind: Some("swarm"),
                description: Some("ação-worker-long-name-exceeds-card"),
                model: Some("gemini-4-hydrogen"),
                state: WorkerState::Waiting,
            },
            NodeSpec {
                id: "u3",
                parent: None,
                kind: Some("swarm"),
                description: Some("stopped-bee"),
                model: None,
                state: WorkerState::Stopped,
            },
        ],
        Vec::new(),
    );

    for width in [1u16, 4, 8, 12, 16, 20, 28, 40, 60, 80, 120, 180] {
        for height in [1u16, 4, 8, 12, 16, 24, 40] {
            let f = layout(&unicode_snap, width, height);
            assert_frame_geometry(&f);
            let _ = drawn_buffer(&f);
        }
    }
}

#[test]
fn working_bee_flutters_wing_across_ticks_while_waiting_bee_stays_still() {
    let snap = sample_swarm_snapshot();
    let f0 = layout(&snap.clone().with_tick(0), 140, 50);
    let f1 = layout(&snap.with_tick(1), 140, 50);

    let find = |f: &Frame, id: &str| {
        let n = f
            .graph
            .nodes
            .iter()
            .find(|n| n.id.as_str() == id)
            .expect(id);
        node_text(f, n)
    };

    // Working bee (`discovery-dev`) flutters its wing on row 1 of the card across ticks.
    assert_ne!(find(&f0, "w-discovery")[1], find(&f1, "w-discovery")[1]);
    // Waiting bee (`cli-dev`) remains peacefully asleep across ticks.
    assert_eq!(find(&f0, "w-cli-dev"), find(&f1, "w-cli-dev"));
}

#[test]
fn agy_swarm_fixture_observer_renders_queen_and_workers_in_tui_buffer() {
    use app::auto_discovery::detect_with_root;
    use app::discovery::{SourceChoice, antigravity_transcript_path};
    use app::observer::{DEFAULT_LOG_CAP, Observer, STALENESS_INTERVAL, now};
    use common::{TempDir, copy_dir, fixture, mtime_ago};
    use domain::AgentState;
    use std::collections::HashSet;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    const SWARM_IDS: [&str; 6] = [
        "90000000-0000-4000-8000-000000000000",
        "90000000-0000-4000-8000-000000000001",
        "90000000-0000-4000-8000-000000000002",
        "90000000-0000-4000-8000-000000000003",
        "90000000-0000-4000-8000-000000000004",
        "90000000-0000-4000-8000-000000000005",
    ];

    let tmp = TempDir::new();
    let root = tmp.path().join("agy");
    copy_dir(&fixture("agy_swarm"), &root);
    for id in SWARM_IDS {
        mtime_ago(&antigravity_transcript_path(&root, id), 2);
    }

    let staleness = STALENESS_INTERVAL
        .to_std()
        .unwrap_or(Duration::from_secs(300));
    let detection = detect_with_root(
        &root,
        SourceChoice::Auto,
        Path::new("/Users/dev/proj-swarm"),
        None,
        SystemTime::now(),
        staleness,
    )
    .expect("detect agy_swarm session");
    assert!(detection.active);
    assert_eq!(detection.chosen.session.as_str(), SWARM_IDS[0]);

    let (_poller, observer) = Observer::start_for_session(
        &detection.chosen,
        Duration::from_millis(50),
        STALENESS_INTERVAL,
        DEFAULT_LOG_CAP,
    )
    .expect("start observer for agy_swarm");

    let snap = Snapshot::from_observer(&observer, Theme::default(), View::default(), now(), None);
    assert!(
        is_swarm_session(&snap),
        "agy_swarm fixture must activate Swarm visuals"
    );

    let frame = layout(&snap, 160, 50);
    assert_frame_geometry(&frame);
    assert_eq!(frame.graph.stage, Stage::Full);
    assert_eq!(frame.graph.nodes.len(), 5);

    let buf = drawn_buffer(&frame);

    // Queen Bee (`coordinator ♛`) rendered at root with gold border, crown color, and pixel art.
    let root_area = frame.graph.root.expect("coordinator root");
    let root_joined = root_text(&frame).join("\n");
    assert!(root_joined.contains("coordinator ♛"), "{root_joined}");
    assert!(
        root_joined.contains('▀') && root_joined.contains('▄') && root_joined.contains('█'),
        "queen bee sprite missing:\n{root_joined}"
    );
    assert_eq!(buf[(root_area.x, root_area.y)].fg, QUEEN_PALETTE.accent);
    let mut saw_crown = false;
    let mut saw_pixel = false;
    for y in root_area.y..root_area.y + root_area.height {
        for x in root_area.x..root_area.x + root_area.width {
            let cell = &buf[(x, y)];
            if cell.fg == CROWN_BRIGHT {
                saw_crown = true;
            }
            if cell.symbol() == "▀"
                && matches!(cell.fg, Color::Rgb(_, _, _))
                && matches!(cell.bg, Color::Rgb(_, _, _))
            {
                saw_pixel = true;
            }
        }
    }
    assert!(saw_crown, "queen bee crown color missing from buffer");
    assert!(
        saw_pixel,
        "queen bee half-block RGB cell missing from buffer"
    );

    let node_by_id = |id: &str| {
        frame
            .graph
            .nodes
            .iter()
            .find(|n| n.id.as_str() == id)
            .expect(id)
    };

    // Workers: `code-scout` (stopped), `monitor` (waiting), `discovery-dev` (working), `helper-auditor` (working).
    let scout = node_by_id(SWARM_IDS[1]);
    let scout_txt = node_text(&frame, scout).join("\n");
    assert!(scout_txt.contains("code-scout"), "{scout_txt}");
    assert!(scout_txt.contains("× stopped"), "{scout_txt}");
    let scout_fg = buf[(scout.area.x, scout.area.y)].fg;
    assert_eq!(
        scout_fg,
        effective_worker_palette("code-scout", AgentState::Interrupted).accent
    );

    let monitor = node_by_id(SWARM_IDS[2]);
    let monitor_lines = node_text(&frame, monitor);
    let monitor_txt = monitor_lines.join("\n");
    assert!(monitor_txt.contains("monitor"), "{monitor_txt}");
    assert!(monitor_txt.contains("○ waiting"), "{monitor_txt}");
    assert!(
        monitor_lines[1].contains('z'),
        "waiting worker should display sleeping `z`:\n{monitor_txt}"
    );
    let monitor_fg = buf[(monitor.area.x, monitor.area.y)].fg;
    assert_eq!(monitor_fg, worker_palette("monitor").accent);

    let dev = node_by_id(SWARM_IDS[3]);
    let dev_txt = node_text(&frame, dev).join("\n");
    assert!(dev_txt.contains("discovery-dev"), "{dev_txt}");
    assert!(dev_txt.contains("● working"), "{dev_txt}");
    assert!(!dev_txt.contains(" z "));
    let dev_fg = buf[(dev.area.x, dev.area.y)].fg;
    assert_eq!(dev_fg, worker_palette("discovery-dev").accent);

    let helper = node_by_id(SWARM_IDS[4]);
    let helper_txt = node_text(&frame, helper).join("\n");
    assert!(helper_txt.contains("helper-auditor"), "{helper_txt}");
    assert!(helper_txt.contains("● working"), "{helper_txt}");
    let helper_fg = buf[(helper.area.x, helper.area.y)].fg;
    assert_eq!(helper_fg, worker_palette("helper-auditor").accent);

    // Non-swarm child (`Path Verifier`) under `discovery-dev` renders at depth 2 with spinner card.
    let verifier = node_by_id(SWARM_IDS[5]);
    assert_eq!(helper.column, 2);
    assert_eq!(verifier.column, 2);
    let verifier_txt = node_text(&frame, verifier).join("\n");
    assert!(verifier_txt.contains("research"), "{verifier_txt}");
    assert!(verifier_txt.contains("Path Verifier"), "{verifier_txt}");
    assert!(verifier_txt.contains('⠋'), "{verifier_txt}");

    // Distinct colors across worker cards and coordinator in the rendered buffer.
    let distinct_colors: HashSet<Color> = [
        buf[(root_area.x, root_area.y)].fg,
        scout_fg,
        monitor_fg,
        dev_fg,
        helper_fg,
    ]
    .into_iter()
    .collect();
    assert!(
        distinct_colors.len() >= 3,
        "expected distinct colors across coordinator and swarm workers, got {distinct_colors:?}"
    );

    let legend = frame.text(Region::Legend);
    assert!(legend.contains("♛ coordinator"), "{legend}");
    assert!(legend.contains("● 2 working"), "{legend}");
    assert!(legend.contains("○ 1 waiting"), "{legend}");
    assert!(legend.contains("× 1 stopped"), "{legend}");
}
