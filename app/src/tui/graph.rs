//! Horizontal agent tree: positioning, degradation and connectors (D6, D7).
//!
//! Pure, like the rest of the layout: no terminal, disk or clock. The degradation
//! **really positions** each candidate stage and counts the hidden ones (finding 10);
//! it never picks the stage by a height calculation that the positioning contradicts.
//!
//! Geometry: the main session is the node in column 0; each delegation level
//! sits in a column to the right, separated by a gap of [`GAP`] cells where
//! the connectors run (`•┬┈▶`). The nodes of a column stack without overlapping;
//! the parent is centered in the gap of its children.

use super::frame::{
    Highlight, LineBuilder, Rectangle, abbreviate, fixed_width, graphemes_with_width,
};
use super::layout::{Snapshot, abbreviate_model, indicator};
use super::theme::{Family, Role};
use domain::{AgentId, AgentState, AgentView, Parent, Tree};
use std::collections::BTreeSet;
use unicode_segmentation::UnicodeSegmentation;

/// Gap cells through which the pulse cycles: trunk, dash and arrow. Only the first
/// two are painted — the arrow is the third tick, off, which gives the
/// interval between one walk and the next.
const PULSE_CELLS: usize = 3;

/// Position of the pulse in the gap for the given tick: advances one cell per tick and
/// goes back to the start on reaching the end. Pure function of the tick.
pub fn pulse_position(tick: u64) -> usize {
    (tick % PULSE_CELLS as u64) as usize
}

/// Painted run of the root: line, column, width and role.
type Mark = (usize, usize, usize, Role);

/// Gap between columns: trunks, dash and arrow.
pub const GAP: usize = 4;
const MAX_NODE_WIDTH: usize = 34;
const MAX_ROOT_WIDTH: usize = 30;
const MIN_ROOT_WIDTH: usize = 12;
const ARROW: &str = "▶";
/// Dotted dash of the connector, between the trunk and the arrow (18.6).
/// Dot that touches the border of the source box, on the exit line.
const EXIT_DOT: &str = "•";
const DOTTED_DASH: &str = "┈";
/// Lines that the border of a box consumes (top and bottom). The two columns
/// (sides) are already inside [`Stage::min_width`] and the node width.
pub const BORDER_LINES: u16 = 2;
/// Minimum width of the root column for it to have a box; below that, text only.
const MIN_ROOT_BOX_WIDTH: usize = 6;

/// Degradation steps, from the most complete to the most reduced. The derived order
/// is the degradation order: `Full < NoName < DescriptionOnly < Mark`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// One content line (indicator and description) and, in the border title, the
    /// agent kind with the square and the model.
    #[default]
    Full,
    /// The border title drops (kind and model).
    NoName,
    /// Only the abbreviated description.
    DescriptionOnly,
    /// A mark in the family color, with no box and no text.
    Mark,
}

impl Stage {
    pub const ALL: [Stage; 4] = [
        Stage::Full,
        Stage::NoName,
        Stage::DescriptionOnly,
        Stage::Mark,
    ];

    /// **Content** lines of the node (without the border).
    pub fn content_lines(self) -> u16 {
        1
    }

    /// Height the node actually takes and that the positioner reserves: the content
    /// plus the two border lines (4.6). The mark has no box.
    pub fn node_height(self) -> u16 {
        if self == Stage::Mark {
            1
        } else {
            self.content_lines() + BORDER_LINES
        }
    }

    /// Extra width the passthrough node asks for to carry the state as text
    /// (`stopped` is the longest).
    fn passthrough_extra(self) -> usize {
        match self {
            Stage::Full => 4,
            Stage::NoName => 8,
            Stage::DescriptionOnly => 12,
            Stage::Mark => 0,
        }
    }

    /// Minimum width of an active node in this stage, in cells.
    pub fn min_width(self) -> usize {
        match self {
            Stage::Full => 14,
            Stage::NoName => 12,
            Stage::DescriptionOnly => 8,
            Stage::Mark => 1,
        }
    }
}

/// Active node (running) or passthrough (closed ancestor that is still a path).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Active,
    Passthrough,
}

/// A positioned node, in screen coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameNode {
    pub id: AgentId,
    pub shape: Shape,
    /// 1 = children of the main session.
    pub column: usize,
    pub area: Rectangle,
    /// Position `(x, y)` of the arrow that reaches the node.
    pub arrow: (u16, u16),
}

/// What the positioner decided for the graph region.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphInfo {
    pub stage: Stage,
    /// Running agents (hidden or not).
    pub live_count: usize,
    /// Running agents that were not displayed.
    pub hidden: usize,
    /// Of the hidden ones, those that fell beyond the last column that fits.
    pub hidden_by_width: usize,
    /// Lines left over for nodes (the indicator's already discounted).
    pub free_lines: u16,
    /// What one more column costs in the stage (gap plus the node's minimum width).
    pub min_column: u16,
    pub node_height: u16,
    pub node_width: u16,
    pub visible_columns: usize,
    pub total_columns: usize,
    pub root: Option<Rectangle>,
    pub nodes: Vec<FrameNode>,
    pub highlights: Vec<Highlight>,
    /// `(stage, hidden)` of each positioned stage: the chosen one is the one with the fewest
    /// hidden and, on a tie, the least degraded.
    pub candidates: Vec<(Stage, usize)>,
    /// The `+N` indicator was drawn.
    pub indicator: bool,
}

/// Graph text lines (already with the block's height) and what was decided.
pub struct Composition {
    pub lines: Vec<String>,
    pub info: GraphInfo,
}

struct Node<'a> {
    v: &'a AgentView,
    parent: Option<usize>,
    children: Vec<usize>,
    /// 1 = child of the main session.
    column: usize,
    live: bool,
}

/// The tree to draw: running agents plus the passthrough nodes, in pre-order.
pub struct Graph<'a> {
    i: &'a Snapshot,
    nodes: Vec<Node<'a>>,
    max_column: usize,
    live_count: usize,
    has_passthrough: bool,
}

/// Result of positioning one stage.
struct Plan {
    stage: Stage,
    node_width: usize,
    /// Minimum width of a node in this stage (with the passthrough node's extra).
    min_width: usize,
    columns: usize,
    admitted: Vec<bool>,
    hidden: usize,
    hidden_by_width: usize,
    /// Lines the nodes can use (the indicator's, if any, already discounted).
    tree_lines: usize,
    indicator: bool,
}

impl<'a> Graph<'a> {
    pub fn new(i: &'a Snapshot) -> Self {
        let passthrough = i.tree.closed_ancestors_on_path();
        let mut nodes = Vec::new();
        descend(&i.tree, &Parent::Session, None, 1, &passthrough, &mut nodes);
        let max_column = nodes.iter().map(|n| n.column).max().unwrap_or(0);
        let live_count = nodes.iter().filter(|n| n.live).count();
        let has_passthrough = nodes.iter().any(|n| !n.live);
        Self {
            i,
            nodes,
            max_column,
            live_count,
            has_passthrough,
        }
    }

    // ------------------------------------------------------------ root

    /// Lines of the root, already with the box when the column has room, and where the
    /// running glyph falls `(line, column)`. The box has the title
    /// `main session ⠿` on the top border (4.6); without width for it
    /// (column below [`MIN_ROOT_BOX_WIDTH`]) plain text is left.
    fn root_lines(&self, width: usize) -> (Vec<String>, Option<(usize, usize)>, Vec<Mark>) {
        let s = &self.i.session;
        let glyph = indicator(self.i.tick, s.busy).to_string();
        let framed = width >= MIN_ROOT_BOX_WIDTH;
        let mut body: Vec<LineBuilder> = Vec::with_capacity(5);
        // With a box, each line starts with a margin cell.
        let new = || {
            let mut m = LineBuilder::new();
            if framed {
                m.fixed(" ");
            }
            m
        };

        // Without a box there is no title for the glyph: it goes on the state line, as
        // text. With a box, the state as text goes in the footer and the glyph in the title.
        if !framed {
            let mut m = new();
            let state = if s.busy { "busy" } else { "idle" };
            m.fixed(&glyph).fixed(" ").fixed(state);
            body.push(m);
        }

        // A name too long for the column is cut with `…` (explicit cut), and the
        // height of the box does not depend on the content.
        let mut m = new();
        field(&mut m, "model:");
        root_value(&mut m, s.model.as_deref());
        body.push(m);
        if let Some(a) = s.advisor.as_deref() {
            let mut m = new();
            field(&mut m, "advisor:");
            root_value(&mut m, Some(a));
            body.push(m);
        }

        let mut m = new();
        field(&mut m, "effort:");
        if let Some((filled, empty)) = s.effort.as_deref().and_then(effort_graphic) {
            m.fixed_with(&"▮".repeat(filled), Some(Role::Effort))
                .fixed_with(&"▯".repeat(empty), Some(Role::Dim))
                .fixed(" ");
        }
        match &s.effort {
            Some(e) => m.data(e),
            None => m.data_with("unknown", Some(Role::Dim)),
        };
        body.push(m);

        if !framed {
            let mut lines = Vec::new();
            let mut marks = Vec::new();
            for (k, m) in body.into_iter().enumerate() {
                let (l, segments) = m.up_to_with_segments(width);
                lines.push(l);
                marks.extend(segments.iter().map(|t| (k, t.x, t.width, t.role)));
            }
            return (lines, Some((0, 0)), marks);
        }
        let interior = width - 2;
        let (top, col) = top_border(width, &["main session", "session"], Some(&glyph), false);
        let mut lines = vec![top];
        let mut marks = Vec::new();
        for (k, m) in body.into_iter().enumerate() {
            let (l, segments) = m.up_to_with_segments(interior);
            // The left side of the box shifts the content by one cell.
            marks.extend(segments.iter().map(|t| (k + 1, t.x + 1, t.width, t.role)));
            lines.push(finished_box_line(l, interior, "│"));
        }
        lines.push(bottom_border(width, false));
        (lines, col.map(|c| (0, c)), marks)
    }

    /// Lines of the root: content plus the two border lines (if there is a box).
    fn root_height(&self, root_w: usize) -> usize {
        self.root_lines(root_w).0.len()
    }

    // ------------------------------------------------------------ planning

    /// Height the tree asks for: the one that **all** running agents
    /// take in the least degraded stage in which all the columns fit the width
    /// (real positioning, no height limit). If not even the mark holds the
    /// columns, what fits plus the indicator line.
    pub fn requested_height(&self, width: u16) -> u16 {
        let cols = width as usize;
        let root_w = root_width(cols);
        let mut requested = self.root_height(root_w);
        for stage in Stage::ALL {
            let plan = self.plan(stage, root_w, cols, usize::MAX / 4);
            let children =
                children_height(&self.nodes, &plan.admitted, stage.node_height() as usize);
            if plan.hidden_by_width == 0 || stage == Stage::Mark {
                requested = requested.max(children + usize::from(plan.hidden > 0));
                break;
            }
        }
        u16::try_from(requested).unwrap_or(u16::MAX)
    }

    /// Positions the stage for real: how many columns fit, which nodes fit and
    /// how many running agents are left out.
    fn plan(&self, stage: Stage, root_w: usize, width: usize, height: usize) -> Plan {
        let node_h = stage.node_height() as usize;
        let min_width = stage.min_width()
            + if self.has_passthrough {
                stage.passthrough_extra()
            } else {
                0
            };
        let available = width.saturating_sub(root_w);
        let fit = available / (GAP + min_width);
        let columns = fit.min(self.max_column);
        let node_width = if stage == Stage::Mark {
            1
        } else if columns == 0 {
            min_width
        } else {
            ((available - columns * GAP) / columns)
                .min(MAX_NODE_WIDTH)
                .max(min_width)
        };

        let mut admitted = admit(&self.nodes, columns, node_h, height);
        let mut hidden = self.hidden_of(&admitted);
        let mut tree_lines = height;
        let mut indicator = false;
        if hidden > 0 {
            // The indicator takes the last line of the tree region, but only if
            // there is somewhere to write it: a reserved, blank line would hide an
            // agent without warning. With no width for even `+N`, the line is left to
            // the tree (explicit case: nothing reasonable fits).
            let least = height.saturating_sub(1);
            let admitted2 = admit(&self.nodes, columns, node_h, least);
            let hidden2 = self.hidden_of(&admitted2);
            if indicator_fits(width, root_w, hidden2) {
                tree_lines = least;
                admitted = admitted2;
                hidden = hidden2;
                indicator = true;
            }
        }
        let hidden_by_width = self
            .nodes
            .iter()
            .filter(|n| n.live && n.column > columns)
            .count();
        Plan {
            stage,
            node_width,
            min_width,
            columns,
            admitted,
            hidden,
            hidden_by_width,
            tree_lines,
            indicator,
        }
    }

    fn hidden_of(&self, admitted: &[bool]) -> usize {
        self.nodes
            .iter()
            .zip(admitted)
            .filter(|(n, a)| n.live && !**a)
            .count()
    }

    // ------------------------------------------------------------ composition

    /// Positions the four stages in the space, picks the one that hides the fewest
    /// (tie: the least degraded) and draws. `force` only serves the tests.
    pub fn compose(
        &self,
        width: u16,
        height: u16,
        screen_y: u16,
        force: Option<Stage>,
    ) -> Composition {
        let cols = width as usize;
        let rows = height as usize;
        let root_w = root_width(cols);
        let plans: Vec<Plan> = Stage::ALL
            .iter()
            .map(|&e| self.plan(e, root_w, cols, rows))
            .collect();
        let candidates: Vec<(Stage, usize)> = plans.iter().map(|p| (p.stage, p.hidden)).collect();
        let plan = match force {
            Some(e) => plans.into_iter().find(|p| p.stage == e),
            None => choose(plans),
        }
        .expect("as quatro etapas existem");
        self.draw(&plan, candidates, cols, rows, root_w, screen_y)
    }

    fn draw(
        &self,
        plan: &Plan,
        candidates: Vec<(Stage, usize)>,
        cols: usize,
        rows: usize,
        root_w: usize,
        screen_y: u16,
    ) -> Composition {
        let stage = plan.stage;
        let node_h = stage.node_height() as usize;
        let w = plan.node_width;
        let (mut root_lines, root_glyph, root_marks) = self.root_lines(root_w);
        root_lines.truncate(rows);
        let rh = root_lines.len();
        let pos = positions(
            &self.nodes,
            &plan.admitted,
            node_h,
            rh,
            plan.tree_lines,
            rows,
        );
        let theme = &self.i.theme;

        let mut grid = Grid::new(cols, rows);
        let mut highlights: Vec<Highlight> = Vec::new();
        let mut highlight = |x: usize, y: usize, width: usize, role: Role, bold: bool| {
            highlights.push(Highlight {
                x: x as u16,
                y: screen_y + y as u16,
                width: width as u16,
                role,
                color: theme.color(role),
                bold,
            });
        };

        // Root.
        for (k, l) in root_lines.iter().enumerate() {
            grid.write(0, pos.root_y + k, l);
        }
        // The whole session box in magenta; on top of it, whatever has a role of its own.
        // Only the structure: the title on the top border and the box strokes; the
        // labels and values inside stay in the terminal default.
        for (k, l) in root_lines.iter().enumerate() {
            if k == 0 {
                highlight(0, pos.root_y, root_w, Role::Session, false);
                continue;
            }
            for (c, lw) in stroke_runs(l) {
                highlight(c, pos.root_y + k, lw, Role::Session, false);
            }
        }
        for (l, c, lw, role) in root_marks.into_iter().filter(|m| m.0 < rh) {
            highlight(c, pos.root_y + l, lw, role, false);
        }
        if let Some((l, c)) = root_glyph.filter(|&(l, _)| l < rh) {
            if self.i.session.busy {
                highlight(c, pos.root_y + l, 1, Role::Running, false);
            }
        }
        let root_area = (rh > 0).then(|| Rectangle {
            x: 0,
            y: screen_y + pos.root_y as u16,
            width: root_w as u16,
            height: rh as u16,
        });

        let column_x = |c: usize| root_w + GAP + (c - 1) * (w + GAP);
        let admitted_children = |parent: Option<usize>| -> Vec<usize> {
            (0..self.nodes.len())
                .filter(|&k| plan.admitted[k] && self.nodes[k].parent == parent)
                .collect()
        };

        // Nodes.
        let mut nodes_info = Vec::new();
        for (u, n) in self.nodes.iter().enumerate() {
            if !plan.admitted[u] {
                continue;
            }
            let x = column_x(n.column);
            let y = pos.y[u];
            let family = Role::Family(Family::from_model(n.v.model.as_deref()));
            let (lines, marks) = self.node_lines(n, stage, w);
            for (k, l) in lines.iter().enumerate() {
                grid.write(x, y + k, l);
            }
            // Active node: only the border in the family color; title and description stay
            // in the terminal default (color marks structure, not content). Passthrough
            // node: dimmed as a whole (the state comes as text). The model
            // remains written in the title, so the color is never the only carrier.
            if n.live {
                for (k, l) in lines.iter().enumerate() {
                    for (c, lw) in stroke_runs(l) {
                        highlight(x + c, y + k, lw, family, false);
                    }
                }
            } else {
                for k in 0..lines.len() {
                    highlight(x, y + k, w, Role::Dim, false);
                }
            }
            for (k, c, lw, role) in marks {
                let p = role.unwrap_or(family);
                highlight(x + c, y + k, lw, p, false);
            }
            let area = Rectangle {
                x: x as u16,
                y: screen_y + y as u16,
                width: w as u16,
                height: node_h as u16,
            };
            nodes_info.push(FrameNode {
                id: n.v.id.clone(),
                shape: if n.live {
                    Shape::Active
                } else {
                    Shape::Passthrough
                },
                column: n.column,
                arrow: (x as u16 - 1, area.vertical_center()),
                area,
            });
        }

        // Connectors: from each parent (the root included) to the displayed children.
        let mut parents: Vec<Option<usize>> = vec![None];
        parents.extend(
            (0..self.nodes.len())
                .filter(|&u| plan.admitted[u])
                .map(Some),
        );
        for parent in parents {
            let children = admitted_children(parent);
            if children.is_empty() {
                continue;
            }
            let (gap_x, parent_line) = match parent {
                None => (root_w, pos.root_y + rh.saturating_sub(1) / 2),
                Some(p) => (
                    column_x(self.nodes[p].column) + w,
                    pos.y[p] + (node_h - 1) / 2,
                ),
            };
            let centers: Vec<usize> = children
                .iter()
                .map(|&f| pos.y[f] + (node_h - 1) / 2)
                .collect();
            let top = centers
                .iter()
                .copied()
                .min()
                .unwrap_or(parent_line)
                .min(parent_line);
            let base = centers
                .iter()
                .copied()
                .max()
                .unwrap_or(parent_line)
                .max(parent_line);
            for line in top..=base {
                let child = centers.contains(&line);
                let above = line > top;
                let below = line < base;
                let left = line == parent_line;
                // Four-cell gap: dot at the parent's exit, trunk, dash, arrow.
                if left {
                    grid.write(gap_x, line, EXIT_DOT);
                }
                grid.write(gap_x + 1, line, trunk(above, below, left, child));
                if child {
                    grid.write(gap_x + 2, line, DOTTED_DASH);
                    grid.write(gap_x + 3, line, ARROW);
                    highlight(gap_x + 3, line, 1, Role::Arrow, true);
                    // Pulse: color only, on the two movable cells of the gap — the trunk
                    // of this line and the `┈` dash. The exit dot `•` and the tip
                    // `▶` stay still, so the arrow does not change color. Painting
                    // the trunk is what gives a walk instead of a blink: on a branch
                    // line (`┬`/`├`/`└`) the dash is the only `┈` cell, and without
                    // the trunk the pulse would light up one tick in every three.
                    // It advances on the animation tick that already exists (no frame
                    // or rate of its own), only for a running agent: the session
                    // state does not enter, whoever works is the destination. The destination
                    // already has a glyph and state as text.
                    let destination = centers.iter().position(|&c| c == line).map(|k| children[k]);
                    let pulse_x = gap_x + 1 + pulse_position(self.i.tick);
                    let movable = pulse_x < gap_x + 3;
                    if destination.is_some_and(|d| self.nodes[d].live) && movable {
                        highlight(pulse_x, line, 1, Role::Running, true);
                    }
                }
            }
        }

        // Empty state and indicator of hidden ones.
        if self.live_count == 0 {
            let mut m = LineBuilder::new();
            m.fixed("(no agents running)");
            let x = root_w + GAP;
            let line = m.up_to(cols.saturating_sub(x));
            grid.write(x, pos.root_y + rh.saturating_sub(1) / 2, &line);
        }
        let mut drew_indicator = false;
        if plan.indicator && rows > 0 {
            let x = root_w + 1;
            let remaining = cols.saturating_sub(x);
            let n = plan.hidden;
            let text = [
                format!("+{n} active not shown"),
                format!("+{n} hidden"),
                format!("+{n}"),
            ]
            .into_iter()
            .find(|t| fixed_width(t) <= remaining);
            if let Some(t) = text {
                grid.write(x, rows - 1, &t);
                drew_indicator = true;
            }
        }

        let free =
            plan.tree_lines
                .saturating_sub(children_height(&self.nodes, &plan.admitted, node_h));
        let info = GraphInfo {
            stage,
            live_count: self.live_count,
            hidden: plan.hidden,
            hidden_by_width: plan.hidden_by_width,
            free_lines: free as u16,
            min_column: (GAP + plan.min_width) as u16,
            node_height: node_h as u16,
            node_width: w as u16,
            visible_columns: plan.columns,
            total_columns: self.max_column,
            root: root_area,
            nodes: nodes_info,
            highlights,
            candidates,
            indicator: drew_indicator,
        };
        Composition {
            lines: grid.lines(),
            info,
        }
    }

    /// Lines of a node (box with border), already with the exact width `w` and the
    /// height [`Stage::node_height`], and the runs to color: `(line, column,
    /// width, role)`; role `None` = the node's family color.
    ///
    /// The border comes from `Stage::node_height` and from the two sides inside `w`: the
    /// positioner reserved exactly this rectangle. Active has a plain border;
    /// the passthrough node, dotted, and the shape already tells them apart without color (4.4).
    /// The running glyph sits in the title, on the top border.
    #[allow(clippy::type_complexity)]
    fn node_lines(
        &self,
        n: &Node<'_>,
        stage: Stage,
        w: usize,
    ) -> (Vec<String>, Vec<(usize, usize, usize, Option<Role>)>) {
        let v = n.v;
        if stage == Stage::Mark {
            let glyph = if n.live { "■" } else { "□" };
            return (vec![glyph.to_owned()], vec![(0, 0, 1, None)]);
        }
        let side = if n.live { "│" } else { "┆" };
        let interior = w.saturating_sub(2);
        let description = sanitize(v.description.as_deref().unwrap_or(""));
        // The glyph belongs to the node, not the session: whoever moves is whoever works, and the node
        // running works even with the main session idle.
        let glyph = indicator(self.i.tick, n.live).to_string();
        let mut marks = Vec::new();

        let framed = |fill: &mut dyn FnMut(&mut LineBuilder)| {
            let mut m = LineBuilder::new();
            fill(&mut m);
            box_line(m, interior, side)
        };
        // Description abbreviated to what is left after the text that comes before it (D7).
        let description_within = |before: usize| {
            let d = if description.is_empty() {
                "(no description)".to_owned()
            } else {
                description.clone()
            };
            abbreviate(&d, interior.saturating_sub(before))
        };
        let state = state_text(v.state);

        // Border title (only in the full step): `kind ■ model`, the square in the
        // family color and the model as text beside it (color is never the only
        // carrier). If it does not fit, the kind shortens; finally the model drops.
        let mut title: Option<(String, usize)> = None;
        if stage == Stage::Full {
            let kind = sanitize(v.kind.as_deref().unwrap_or("agent"));
            let model = present_model(v.model.as_deref());
            // ` title `: two margins inside the corners.
            let fits = interior.saturating_sub(2);
            // The model needs at least `MIN_MODEL` cells to be worth it.
            const MIN_MODEL: usize = 6;
            let t = fixed_width(&kind);
            let (name, after) = if t + 3 + fixed_width(&model) <= fits {
                (kind, format!(" ■ {model}"))
            } else if fits >= t + 3 + MIN_MODEL {
                // The kind fits whole; the model is cut with `…` (explicit cut).
                (kind, format!(" ■ {}", abbreviate(&model, fits - t - 3)))
            } else if fits >= 2 + 3 + MIN_MODEL {
                let room = fits - 3 - MIN_MODEL;
                (
                    abbreviate(&kind, room),
                    format!(" ■ {}", abbreviate(&model, MIN_MODEL)),
                )
            } else {
                (abbreviate(&kind, fits.saturating_sub(2)), " ■".to_owned())
            };
            let col = 2 + fixed_width(&name) + 1;
            title = Some((format!("{name}{after}"), col));
        }
        let mut lines: Vec<String> = Vec::new();
        let titles: Vec<&str> = title.iter().map(|(t, _)| t.as_str()).collect();
        let (top, _) = top_border(w, &titles, None, !n.live);
        lines.push(top);
        if let Some((t, col)) = &title {
            // Only mark the square if the title fit on the border.
            if lines[0].contains(t.as_str()) {
                marks.push((0, *col, 1, None));
            }
        }

        // Content: one line. The active one carries the running glyph before the
        // description (only the full step paints it); the passthrough, the state as text.
        let with_glyph = n.live && stage != Stage::DescriptionOnly;
        let l = if n.live {
            if with_glyph {
                let d = description_within(3);
                let role = (stage == Stage::Full).then_some(Role::Running);
                marks.push((1, 2, 1, role));
                framed(&mut |m| {
                    m.fixed(" ").fixed(&glyph).fixed(" ");
                    abbreviated_data(m, &d);
                })
            } else {
                let d = description_within(0);
                marks.push((1, 1, interior, None));
                framed(&mut |m| abbreviated_data(m, &d))
            }
        } else if stage == Stage::DescriptionOnly {
            let d = description_within(fixed_width(state) + 3);
            framed(&mut |m| {
                m.fixed(state).fixed(" · ");
                abbreviated_data(m, &d);
            })
        } else {
            let d = description_within(fixed_width(state) + 5);
            framed(&mut |m| {
                m.fixed(" ").fixed(state).fixed(" · ");
                abbreviated_data(m, &d);
            })
        };
        lines.push(l);
        lines.push(bottom_border(w, !n.live));
        (lines, marks)
    }
}

/// The stage that hides the fewest wins and, on a tie, the least degraded. If even
/// so some agent is left out, the stage is the mark: the spec only stops displaying
/// agents after the last step, so a node with text never coexists with the
/// hidden indicator (finding 10).
fn choose(plans: Vec<Plan>) -> Option<Plan> {
    let least = plans.iter().map(|p| p.hidden).min()?;
    let mark_ties = plans
        .iter()
        .any(|p| p.stage == Stage::Mark && p.hidden == least);
    let target = if least > 0 && mark_ties {
        Stage::Mark
    } else {
        plans.iter().find(|p| p.hidden == least)?.stage
    };
    plans.into_iter().find(|p| p.stage == target)
}

fn descend<'a>(
    tree: &'a Tree,
    parent: &Parent,
    parent_idx: Option<usize>,
    column: usize,
    passthrough: &BTreeSet<AgentId>,
    out: &mut Vec<Node<'a>>,
) {
    for child in tree.children(parent) {
        let live = child.state == AgentState::Running;
        if !live && !passthrough.contains(&child.id) {
            continue;
        }
        let idx = out.len();
        out.push(Node {
            v: child,
            parent: parent_idx,
            children: Vec::new(),
            column,
            live,
        });
        if let Some(p) = parent_idx {
            out[p].children.push(idx);
        }
        descend(
            tree,
            &Parent::Agent(child.id.clone()),
            Some(idx),
            column + 1,
            passthrough,
            out,
        );
    }
}

pub fn state_text(state: AgentState) -> &'static str {
    match state {
        AgentState::Running => "running",
        AgentState::Completed => "done",
        AgentState::Interrupted => "stopped",
        AgentState::Unknown => "unknown",
    }
}

/// Width of the main session column. Always leaves room for the hidden
/// indicator (`+N`) on the right when the screen has a minimum width.
pub fn root_width(width: usize) -> usize {
    if width < 8 {
        return width;
    }
    MAX_ROOT_WIDTH
        .min((width / 3).max(MIN_ROOT_WIDTH))
        .min(width - 4)
}

/// Column of the values in the root box: the longest label (`advisor:`) plus two
/// spaces. All values start on it.
const VALUE_COLUMN: usize = 10;

/// Label of the field, padded up to [`VALUE_COLUMN`].
fn field(m: &mut LineBuilder, label: &str) {
    let missing = VALUE_COLUMN.saturating_sub(fixed_width(label));
    m.fixed(label).fixed(&" ".repeat(missing));
}

/// Model as it appears in the box: abbreviated if it matches the known pattern,
/// whole if not, and `unknown` if missing or empty. The state keeps the full
/// name; this is only presentation.
fn present_model(model: Option<&str>) -> String {
    match model {
        Some(m) if !m.trim().is_empty() => abbreviate_model(m),
        _ => "unknown".to_owned(),
    }
}

/// Effort also in graphic form; a level that is not known stays as text only.
fn effort_graphic(level: &str) -> Option<(usize, usize)> {
    let filled = match level.trim().to_ascii_lowercase().as_str() {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        "xhigh" => 4,
        "max" => 5,
        _ => return None,
    };
    Some((filled, 5 - filled))
}

/// Whether the shortest form of the hidden indicator (`+N`) fits to the right of the root.
/// It is the same calculation as the drawing's, which starts at `root_w + 1`.
pub fn indicator_fits(width: usize, root_w: usize, hidden: usize) -> bool {
    width.saturating_sub(root_w + 1) > hidden.to_string().len()
}

/// Runs `(column, width)` of the line made only of box strokes
/// (U+2500..U+257F): the structure, without the text that lives between them.
fn stroke_runs(line: &str) -> Vec<(usize, usize)> {
    let mut segments: Vec<(usize, usize)> = Vec::new();
    let mut x = 0;
    let mut open = false;
    // Per grapheme, as the `Grid` positions: measuring char by char shifts the
    // highlight when there is a ZWJ emoji or tone modifier.
    for g in line.graphemes(true) {
        let l = fixed_width(g);
        let dash = g
            .chars()
            .next()
            .is_some_and(|c| g.chars().count() == 1 && ('\u{2500}'..='\u{257F}').contains(&c));
        if dash {
            match segments.last_mut() {
                Some(t) if open => t.1 += l,
                _ => {
                    segments.push((x, l));
                    open = true;
                }
            }
        } else {
            open = false;
        }
        x += l;
    }
    segments
}

/// Value of a root field: the model, or `unknown` dimmed.
fn root_value(m: &mut LineBuilder, model: Option<&str>) {
    let text = present_model(model);
    if model.is_some_and(|x| !x.trim().is_empty()) {
        m.data(&text);
    } else {
        m.data_with(&text, Some(Role::Dim));
    }
}

/// Appends session text already abbreviated. The ellipsis is fixed interface
/// text: only what came from the session enters the per-data width calculation.
fn abbreviated_data(m: &mut LineBuilder, abbreviated: &str) {
    match abbreviated.strip_suffix('…') {
        Some(base) => {
            m.data(base).fixed("…");
        }
        None => {
            m.data(abbreviated);
        }
    }
}

/// Session text on a single line: control characters become spaces.
pub(super) fn sanitize(text: &str) -> String {
    if text.chars().any(char::is_control) {
        text.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect()
    } else {
        text.to_owned()
    }
}

/// Top border of a box of width `w`, with the title and the running
/// glyph in the corner. `titles` are candidates from the longest to the shortest; the
/// first that fits wins, and with none that fits only the glyph, and finally the
/// plain border. Returns the line and the glyph's column. Passthrough uses a dotted dash.
fn top_border(
    w: usize,
    titles: &[&str],
    glyph: Option<&str>,
    dashed: bool,
) -> (String, Option<usize>) {
    let dash = if dashed { "┄" } else { "─" };
    let interior = w.saturating_sub(2);
    // ` title ⠿ `: margin, title, glyph, margin.
    let build = |t: &str| {
        let mut m = String::from(" ");
        if !t.is_empty() {
            m.push_str(t);
            m.push(' ');
        }
        let col = glyph.map(|g| {
            let c = 1 + fixed_width(&m);
            m.push_str(g);
            m.push(' ');
            c
        });
        (m, col)
    };
    let candidates = titles.iter().copied().chain(std::iter::once(""));
    for t in candidates {
        if t.is_empty() && glyph.is_none() {
            break;
        }
        let (m, col) = build(t);
        let used = fixed_width(&m);
        if used <= interior {
            return (format!("╭{m}{}╮", dash.repeat(interior - used)), col);
        }
    }
    (format!("╭{}╮", dash.repeat(interior)), None)
}

fn bottom_border(w: usize, dashed: bool) -> String {
    let dash = if dashed { "┄" } else { "─" };
    format!("╰{}╯", dash.repeat(w.saturating_sub(2)))
}

/// A content line between the two sides of the box: cut and padded
/// with spaces up to `interior` cells.
fn box_line(m: LineBuilder, interior: usize, side: &str) -> String {
    finished_box_line(m.up_to(interior), interior, side)
}

/// Like [`box_line`], for a body that has already been cut.
fn finished_box_line(body: String, interior: usize, side: &str) -> String {
    let missing = interior.saturating_sub(fixed_width(&body));
    format!("{side}{body}{}{side}", " ".repeat(missing))
}

/// Glyph of the trunk on a gap line.
fn trunk(above: bool, below: bool, left: bool, right: bool) -> &'static str {
    match (above, below, left, right) {
        (false, false, _, _) => DOTTED_DASH,
        (true, true, false, _) => {
            if right {
                "├"
            } else {
                "│"
            }
        }
        (true, true, true, false) => "┤",
        (true, true, true, true) => "┼",
        (true, false, false, _) => "└",
        (true, false, true, false) => "┘",
        (true, false, true, true) => "┴",
        (false, true, false, _) => "┌",
        (false, true, true, false) => "┐",
        (false, true, true, true) => "┬",
    }
}

// ------------------------------------------------------------ geometry

/// Lines that the admitted nodes ask for: sum, over the root's children, of the height
/// of each subtree (`max(h, sum of the children)`). Monotonic: admitting more
/// never decreases it.
fn children_height(nodes: &[Node<'_>], admitted: &[bool], h: usize) -> usize {
    let mut s = vec![0usize; nodes.len()];
    let mut total = 0;
    for u in (0..nodes.len()).rev() {
        if !admitted[u] {
            continue;
        }
        let sum: usize = nodes[u]
            .children
            .iter()
            .filter(|&&f| admitted[f])
            .map(|&f| s[f])
            .sum();
        s[u] = h.max(sum);
        if nodes[u].parent.is_none() {
            total += s[u];
        }
    }
    total
}

/// Chooses which nodes fit in `lines` lines and `columns` columns.
///
/// Priority: levels closest to the root. Each running agent comes in
/// together with the ancestors that are missing (a passthrough node never comes in alone).
/// What does not fit is **skipped**, and the next candidate is tried: it fits what
/// still fits instead of dropping the next sibling's branch (finding 11).
fn admit(nodes: &[Node<'_>], columns: usize, h: usize, lines: usize) -> Vec<bool> {
    let mut admitted = vec![false; nodes.len()];
    let mut order: Vec<usize> = (0..nodes.len()).filter(|&u| nodes[u].live).collect();
    order.sort_by_key(|&u| (nodes[u].column, u));
    for u in order {
        if nodes[u].column > columns || admitted[u] {
            continue;
        }
        let mut lineage = Vec::new();
        let mut current = Some(u);
        while let Some(k) = current {
            if admitted[k] {
                break;
            }
            lineage.push(k);
            current = nodes[k].parent;
        }
        for &k in &lineage {
            admitted[k] = true;
        }
        if children_height(nodes, &admitted, h) > lines {
            for &k in &lineage {
                admitted[k] = false;
            }
        }
    }
    admitted
}

struct Positions {
    /// Top line of each admitted node (relative to the graph region).
    y: Vec<usize>,
    root_y: usize,
}

fn positions(
    nodes: &[Node<'_>],
    admitted: &[bool],
    h: usize,
    root_h: usize,
    lines: usize,
    rows: usize,
) -> Positions {
    let n = nodes.len();
    let mut s = vec![0usize; n];
    for u in (0..n).rev() {
        if admitted[u] {
            let sum: usize = nodes[u]
                .children
                .iter()
                .filter(|&&f| admitted[f])
                .map(|&f| s[f])
                .sum();
            s[u] = h.max(sum);
        }
    }
    let roots: Vec<usize> = (0..n)
        .filter(|&u| admitted[u] && nodes[u].parent.is_none())
        .collect();
    let roots_sum: usize = roots.iter().map(|&u| s[u]).sum();
    let total = roots_sum.max(root_h.min(lines));

    // Top of the band of each subtree.
    let mut band = vec![0usize; n];
    // A single child, lower than the root: its center falls exactly on the line
    // of the root's center, so the connector comes out straight (`•┈┈▶`) instead of crooked.
    // Centering the band by the middle is off by one line when the parity of the heights differs.
    let mut cursor = if roots.len() == 1 && s[roots[0]] == h && root_h <= lines {
        ((root_h.saturating_sub(1) / 2).saturating_sub((h - 1) / 2)).min(total - roots_sum)
    } else {
        (total - roots_sum) / 2
    };
    for &r in &roots {
        band[r] = cursor;
        cursor += s[r];
    }
    for u in 0..n {
        if !admitted[u] {
            continue;
        }
        let children: Vec<usize> = nodes[u]
            .children
            .iter()
            .copied()
            .filter(|&f| admitted[f])
            .collect();
        let sum: usize = children.iter().map(|&f| s[f]).sum();
        let mut c = band[u] + (s[u] - sum) / 2;
        for f in children {
            band[f] = c;
            c += s[f];
        }
    }
    // Each node is centered on its children, within its own band.
    let mut y = vec![0usize; n];
    for u in (0..n).rev() {
        if !admitted[u] {
            continue;
        }
        let children: Vec<usize> = nodes[u]
            .children
            .iter()
            .copied()
            .filter(|&f| admitted[f])
            .collect();
        y[u] = match (children.first(), children.last()) {
            (Some(&a), Some(&b)) => {
                let center = (y[a] + y[b] + 2 * ((h - 1) / 2)) / 2;
                center
                    .saturating_sub((h - 1) / 2)
                    .clamp(band[u], band[u] + s[u] - h)
            }
            _ => band[u] + (s[u] - h) / 2,
        };
    }
    let root_y = match (roots.first(), roots.last()) {
        (Some(&a), Some(&b)) => {
            let center = (y[a] + y[b] + 2 * ((h - 1) / 2)) / 2;
            center
                .saturating_sub(root_h.saturating_sub(1) / 2)
                .min(rows.saturating_sub(root_h))
        }
        _ => 0,
    };
    Positions { y, root_y }
}

// ------------------------------------------------------------ cell grid

enum Cell {
    Empty,
    /// Second cell of a wide grapheme.
    Cont,
    C(char),
    G(Box<str>),
}

/// Cell grid: positions text by column **in cells** (CJK and emoji
/// take two), so that connectors and nodes never misalign.
struct Grid {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn new(cols: usize, rows: usize) -> Self {
        let mut cells = Vec::new();
        cells.resize_with(cols * rows, || Cell::Empty);
        Self { cols, rows, cells }
    }

    fn write(&mut self, x0: usize, y: usize, text: &str) {
        if y >= self.rows {
            return;
        }
        let mut x = x0;
        for (g, w) in graphemes_with_width(text) {
            if w == 0 {
                continue;
            }
            if x + w > self.cols {
                break;
            }
            let idx = y * self.cols + x;
            let mut cs = g.chars();
            self.cells[idx] = match (cs.next(), cs.next()) {
                (Some(c), None) => Cell::C(c),
                _ => Cell::G(g.into()),
            };
            for k in 1..w {
                self.cells[idx + k] = Cell::Cont;
            }
            x += w;
        }
    }

    fn lines(&self) -> Vec<String> {
        (0..self.rows)
            .map(|y| {
                let mut s = String::new();
                for c in &self.cells[y * self.cols..(y + 1) * self.cols] {
                    match c {
                        Cell::Empty => s.push(' '),
                        Cell::Cont => {}
                        Cell::C(c) => s.push(*c),
                        Cell::G(g) => s.push_str(g),
                    }
                }
                s.truncate(s.trim_end().len());
                s
            })
            .collect()
    }
}
