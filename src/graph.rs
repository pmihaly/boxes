use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::parse::{Edge, NodeName, ParsedGraph};
use crate::wrap::word_wrap;

const PAD: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Graph,
    Sequence,
}

pub struct PositionedNode {
    pub name: NodeName,
    pub row: usize,
    pub col: usize,
}

pub trait LayoutStrategy {
    fn assign(&self, parsed: &ParsedGraph) -> Result<Vec<PositionedNode>, String>;
    fn mode(&self) -> LayoutMode;
}

pub struct SequenceStrategy;

impl LayoutStrategy for SequenceStrategy {
    fn mode(&self) -> LayoutMode {
        LayoutMode::Sequence
    }

    fn assign(&self, parsed: &ParsedGraph) -> Result<Vec<PositionedNode>, String> {
        let mut seen: std::collections::HashSet<NodeName> = std::collections::HashSet::new();
        let mut lanes: Vec<NodeName> = Vec::new();

        for edge in &parsed.edges {
            if seen.insert(edge.from.clone()) {
                lanes.push(edge.from.clone());
            }
            if seen.insert(edge.to.clone()) {
                lanes.push(edge.to.clone());
            }
        }

        for name in parsed.nodes.keys() {
            if seen.insert(name.clone()) {
                lanes.push(name.clone());
            }
        }

        let mut widths: HashMap<NodeName, usize> = HashMap::new();
        for name in &lanes {
            let name_len = name.as_ref().chars().count();
            let body = parsed.nodes.get(name).map(|b| b.as_ref()).unwrap_or("");
            let wrapped_lines = if body.is_empty() {
                Vec::new()
            } else {
                let body_chars = body.chars().count();
                let est_width = name_len.max(body_chars / 3).clamp(10, 40);
                word_wrap(body, est_width)
            };
            let max_line_len = wrapped_lines
                .iter()
                .map(|l| l.chars().count())
                .max()
                .unwrap_or(0);
            let width = name_len.max(max_line_len) + 2 + 2 * PAD;
            widths.insert(name.clone(), width);
        }

        let mut result = Vec::new();
        let mut col_offset = 0;
        for name in lanes {
            let width = widths.get(&name).copied().unwrap_or(10);
            result.push(PositionedNode {
                name,
                row: 0,
                col: col_offset,
            });
            col_offset += width + 2;
        }

        Ok(result)
    }
}

pub struct TopoStrategy;

impl LayoutStrategy for TopoStrategy {
    fn mode(&self) -> LayoutMode {
        LayoutMode::Graph
    }

    fn assign(&self, parsed: &ParsedGraph) -> Result<Vec<PositionedNode>, String> {
        let topo_order = topo_sort(parsed)?;

        let mut depths: HashMap<NodeName, usize> = HashMap::new();
        for name in &topo_order {
            let max_parent_depth = parsed
                .edges
                .iter()
                .filter(|edge| edge.to == *name)
                .filter_map(|edge| depths.get(&edge.from).copied())
                .map(|d| d + 1)
                .max()
                .unwrap_or(0);
            depths.insert(name.clone(), max_parent_depth);
        }

        let mut row_groups: BTreeMap<usize, Vec<NodeName>> = BTreeMap::new();
        for name in &topo_order {
            let row = depths.get(name).copied().unwrap_or(0);
            row_groups.entry(row).or_default().push(name.clone());
        }

        let mut result = Vec::new();
        for (_row, group) in row_groups {
            let mut col_offset = 0;
            for name in &group {
                let row = depths.get(name).copied().unwrap_or(0);
                result.push(PositionedNode {
                    name: name.clone(),
                    row,
                    col: col_offset,
                });
                let name_len = name.as_ref().chars().count();
                let body = parsed.nodes.get(name).map(|b| b.as_ref()).unwrap_or("");
                let wrapped_lines = if body.is_empty() {
                    Vec::new()
                } else {
                    let body_chars = body.chars().count();
                    let est_width = name_len.max(body_chars / 3).clamp(10, 40);
                    word_wrap(body, est_width)
                };
                let max_line_len = wrapped_lines
                    .iter()
                    .map(|l| l.chars().count())
                    .max()
                    .unwrap_or(0);
                let width = name_len.max(max_line_len) + 2 + 2 * PAD;
                col_offset += width + 2;
            }
        }
        Ok(result)
    }
}

#[derive(Debug)]
pub struct Canvas {
    grid: Vec<Vec<char>>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            grid: vec![vec![' '; width]; height],
        }
    }

    pub fn rows(&self) -> usize {
        self.grid.len()
    }

    fn set(&mut self, y: usize, x: usize, ch: char) {
        if y < self.grid.len() && x < self.grid[0].len() {
            self.grid[y][x] = ch;
        }
    }

    pub fn draw_box(&mut self, y: usize, x: usize, node: &LayoutNode) {
        let (w, h) = (node.width, node.height);

        for row in 0..h {
            for col in 0..w {
                self.set(y + row, x + col, ' ');
            }
        }

        self.set(y, x, '\u{250C}');
        self.set(y, x + w - 1, '\u{2510}');
        self.set(y + h - 1, x, '\u{2514}');
        self.set(y + h - 1, x + w - 1, '\u{2518}');

        for i in 1..w - 1 {
            self.set(y, x + i, '\u{2500}');
            self.set(y + h - 1, x + i, '\u{2500}');
        }

        for row in 1..h - 1 {
            self.set(y + row, x, '\u{2502}');
            self.set(y + row, x + w - 1, '\u{2502}');
        }

        let name_chars: Vec<char> = node.name.as_ref().chars().collect();
        let inner_w = w - 2;
        let name_start = x + 1 + PAD + (inner_w - 2 * PAD - name_chars.len()) / 2;
        for (i, &ch) in name_chars.iter().enumerate() {
            self.set(y + 1 + PAD, name_start + i, ch);
        }

        for (i, line) in node.wrapped_lines.iter().enumerate() {
            let line_y = y + 2 + PAD + i;
            if line_y >= self.rows() {
                break;
            }
            let limit = (x + w - 1 - PAD).saturating_sub(x + 1 + PAD);
            for (j, ch) in line.chars().take(limit).enumerate() {
                self.set(line_y, x + 1 + PAD + j, ch);
            }
        }
    }

    fn put_str(&mut self, y: usize, x: usize, s: &str) {
        for (i, ch) in s.chars().enumerate() {
            self.set(y, x + i, ch);
        }
    }

    pub fn draw_lifeline(&mut self, y: usize, x: usize, name: &str, height: usize, width: usize) {
        if width < 5 {
            return;
        }
        let inner = width - 2;
        let name_len = name.chars().count();
        let name_offset = (inner.saturating_sub(name_len)) / 2;

        self.set(y, x, '\u{250C}');
        self.set(y, x + width - 1, '\u{2510}');
        for i in 1..inner {
            self.set(y, x + i, '\u{2500}');
        }
        for (i, ch) in name.chars().enumerate() {
            self.set(y, x + 1 + name_offset + i, ch);
        }

        for row in 1..height {
            self.set(y + row, x, '\u{2502}');
            self.set(y + row, x + width - 1, '\u{2502}');
        }

        let by = y + height;
        self.set(by, x, '\u{2514}');
        self.set(by, x + width - 1, '\u{2518}');
        for i in 1..inner {
            self.set(by, x + i, '\u{2500}');
        }
        for (i, ch) in name.chars().enumerate() {
            self.set(by, x + 1 + name_offset + i, ch);
        }
    }

    pub fn draw_h_arrow(&mut self, from_x: usize, to_x: usize, y: usize) {
        if from_x == to_x {
            self.put_str(y, from_x, "~");
            return;
        }

        if from_x < to_x {
            for xx in from_x..to_x {
                self.set(y, xx, '\u{2500}');
            }
            self.set(y, to_x, '\u{25B6}');
        } else {
            self.set(y, to_x, '\u{25C0}');
            for xx in to_x + 1..=from_x {
                self.set(y, xx, '\u{2500}');
            }
        }
    }

    pub fn draw_edge(&mut self, from_y: usize, from_cx: usize, to_y: usize, to_cx: usize) {
        if to_y.saturating_sub(from_y) < 2 {
            return;
        }

        if from_cx == to_cx || (from_cx as isize - to_cx as isize).abs() == 1 {
            let cx = from_cx.min(to_cx);
            for yy in from_y..to_y {
                self.set(yy, cx, '\u{2502}');
            }
            self.set(to_y, cx, '\u{25BC}');
            return;
        }

        let mid_y = (from_y + to_y) / 2;
        let mid_y = mid_y.max(from_y + 1).min(to_y.saturating_sub(2));

        for yy in from_y..mid_y {
            self.set(yy, from_cx, '\u{2502}');
        }

        let (h_start, h_end) = if from_cx < to_cx {
            (from_cx + 1, to_cx)
        } else {
            (to_cx + 1, from_cx)
        };
        for xx in h_start..h_end {
            self.set(mid_y, xx, '\u{2500}');
        }

        let corner_from = if from_cx < to_cx {
            '\u{2514}'
        } else {
            '\u{2518}'
        };
        self.set(mid_y, from_cx, corner_from);

        let corner_to = if from_cx < to_cx {
            '\u{2510}'
        } else {
            '\u{250C}'
        };
        self.set(mid_y, to_cx, corner_to);

        for yy in (mid_y + 1)..to_y {
            self.set(yy, to_cx, '\u{2502}');
        }
        self.set(to_y, to_cx, '\u{25BC}');
    }

    pub fn to_render_string(&self) -> String {
        let mut end = None;
        for i in (0..self.grid.len()).rev() {
            if !self.grid[i].iter().all(|&c| c == ' ') {
                end = Some(i);
                break;
            }
        }

        let Some(end) = end else {
            return String::new();
        };

        let mut lines = Vec::new();
        for row in &self.grid[..=end] {
            let s: String = row.iter().collect();
            lines.push(s.trim_end().to_string());
        }
        lines.join("\n")
    }
}

#[derive(Debug)]
pub struct LayoutNode {
    pub name: NodeName,
    pub row: usize,
    pub col: usize,
    pub width: usize,
    pub height: usize,
    pub wrapped_lines: Vec<String>,
    pub is_lifeline: bool,
    pub lane_index: usize,
}

#[derive(Debug)]
pub struct GraphLayout {
    pub mode: LayoutMode,
    pub nodes: Vec<LayoutNode>,
    pub edges: Vec<Edge>,
}

pub fn compute_layout(
    parsed: &ParsedGraph,
    strategy: &dyn LayoutStrategy,
) -> Result<GraphLayout, String> {
    let positioned = strategy.assign(parsed)?;

    let mut dimensions: HashMap<NodeName, (usize, usize, Vec<String>)> = HashMap::new();
    for (name, body) in &parsed.nodes {
        let name_len = name.as_ref().chars().count();
        let wrapped_lines = if body.is_empty() {
            Vec::new()
        } else {
            let body_chars = body.as_ref().chars().count();
            let est_width = name_len.max(body_chars / 3).clamp(10, 40);
            word_wrap(body.as_ref(), est_width)
        };

        let max_line_len = wrapped_lines
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0);
        let width = name_len.max(max_line_len) + 2 + 2 * PAD;
        let height = wrapped_lines.len() + 3 + 2 * PAD;

        dimensions.insert(name.clone(), (width, height, wrapped_lines));
    }

    let mode = strategy.mode();
    let mut nodes = Vec::new();
    for (idx, pos) in positioned.into_iter().enumerate() {
        let (width, height, wrapped_lines) =
            dimensions.get(&pos.name).cloned().unwrap_or_else(|| {
                let name_len = pos.name.as_ref().chars().count();
                (name_len + 2 + 2 * PAD, 3 + 2 * PAD, Vec::new())
            });
        nodes.push(LayoutNode {
            name: pos.name,
            row: pos.row,
            col: pos.col,
            width,
            height,
            wrapped_lines,
            is_lifeline: matches!(mode, LayoutMode::Sequence),
            lane_index: if matches!(mode, LayoutMode::Sequence) {
                idx
            } else {
                0
            },
        });
    }

    Ok(GraphLayout {
        mode,
        nodes,
        edges: parsed.edges.clone(),
    })
}

fn topo_sort(parsed: &ParsedGraph) -> Result<Vec<NodeName>, String> {
    let mut in_degree: HashMap<NodeName, usize> = HashMap::new();
    for name in parsed.nodes.keys() {
        in_degree.insert(name.clone(), 0);
    }

    let mut adj: HashMap<NodeName, Vec<NodeName>> = HashMap::new();
    for edge in &parsed.edges {
        adj.entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
    }

    for edge in &parsed.edges {
        *in_degree.entry(edge.to.clone()).or_default() += 1;
    }

    let mut queue: VecDeque<NodeName> = VecDeque::new();
    for (name, &deg) in &in_degree {
        if deg == 0 {
            queue.push_back(name.clone());
        }
    }

    let mut order = Vec::new();

    while let Some(node) = queue.pop_front() {
        order.push(node.clone());
        let neighbors = adj.get(&node).cloned().unwrap_or_default();
        let newly_ready = decrease_in_degree(&mut in_degree, neighbors);
        queue.extend(newly_ready);
    }

    if order.len() == parsed.nodes.len() {
        Ok(order)
    } else {
        Err("cycle detected in graph".to_string())
    }
}

fn decrease_in_degree(
    degrees: &mut HashMap<NodeName, usize>,
    neighbors: Vec<NodeName>,
) -> Vec<NodeName> {
    neighbors
        .into_iter()
        .filter_map(|neighbor| {
            let deg = degrees.entry(neighbor.clone()).or_default();
            *deg -= 1;
            (*deg == 0).then_some(neighbor)
        })
        .collect()
}

fn edge_center(count: usize, idx: usize, node_col: usize, node_width: usize) -> usize {
    if count > 1 {
        let span = node_width.max(count + 1) as f64;
        let step = span / (count as f64 + 1.0);
        (node_col as f64 + step * (idx as f64 + 1.0)) as usize
    } else {
        node_col + node_width / 2
    }
}

pub fn render(layout: &GraphLayout) -> String {
    if layout.nodes.is_empty() {
        return String::new();
    }

    match layout.mode {
        LayoutMode::Sequence => render_sequence(layout),
        LayoutMode::Graph => render_graph(layout),
    }
}

fn render_sequence(layout: &GraphLayout) -> String {
    let num_edges = layout.edges.len();
    let step_height = 2;
    let lifeline_height = num_edges * step_height;
    let canvas_height = lifeline_height + 2;

    let mut canvas_width = 0;
    let mut lane_cols: Vec<usize> = Vec::new();
    for node in &layout.nodes {
        lane_cols.push(canvas_width);
        canvas_width += node.width;
        if node.name != layout.nodes.last().unwrap().name {
            canvas_width += 2;
        }
    }

    if canvas_width == 0 {
        return String::new();
    }

    let mut canvas = Canvas::new(canvas_width, canvas_height);

    for node in &layout.nodes {
        canvas.draw_lifeline(0, node.col, node.name.as_ref(), lifeline_height, node.width);
    }

    for (i, edge) in layout.edges.iter().enumerate() {
        let y = 1 + i * step_height;
        let from_node = layout.nodes.iter().find(|n| n.name == edge.from);
        let to_node = layout.nodes.iter().find(|n| n.name == edge.to);
        let (Some(from_node), Some(to_node)) = (from_node, to_node) else {
            continue;
        };

        let from_cx = from_node.col + from_node.width / 2;
        let to_cx = to_node.col + to_node.width / 2;
        canvas.draw_h_arrow(from_cx, to_cx, y);
        if !edge.label.is_empty() {
            let arrow_start = from_cx.min(to_cx);
            let arrow_end = from_cx.max(to_cx);
            let arrow_len = arrow_end - arrow_start;
            let label = edge.label.as_ref();
            let label_len = label.chars().count();
            if arrow_len > label_len + 2 {
                let label_x = arrow_start + (arrow_len - label_len) / 2;
                canvas.put_str(y, label_x, label);
            }
        }
    }

    canvas.to_render_string()
}

fn render_graph(layout: &GraphLayout) -> String {
    let mut row_groups: BTreeMap<usize, Vec<&LayoutNode>> = BTreeMap::new();
    for node in &layout.nodes {
        row_groups.entry(node.row).or_default().push(node);
    }

    let mut row_max_widths: HashMap<usize, usize> = HashMap::new();
    let mut row_max_heights: HashMap<usize, usize> = HashMap::new();
    for (&row, group) in &row_groups {
        let mut max_w = 0usize;
        let mut max_h = 0usize;
        for n in group {
            max_w = max_w.max(n.col + n.width);
            max_h = max_h.max(n.height);
        }
        row_max_widths.insert(row, max_w);
        row_max_heights.insert(row, max_h);
    }

    let (Some(min_row), Some(max_row)) = (
        layout.nodes.iter().map(|n| n.row).min(),
        layout.nodes.iter().map(|n| n.row).max(),
    ) else {
        return Canvas::new(0, 0).to_render_string();
    };

    let max_width = *row_max_widths.values().max().unwrap_or(&0);
    let label_space = layout
        .edges
        .iter()
        .map(|e| e.label.as_ref().chars().count())
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let canvas_width = max_width + label_space;

    let row_gap = 3;
    let canvas_height = (min_row..=max_row)
        .map(|r| row_max_heights.get(&r).copied().unwrap_or(0) + row_gap)
        .sum::<usize>()
        .max(1);
    let mut canvas = Canvas::new(canvas_width, canvas_height);

    let row_offset: HashMap<usize, usize> = (min_row..=max_row)
        .scan(0, |state, r| {
            let offset = *state;
            *state += row_max_heights.get(&r).copied().unwrap_or(0) + row_gap;
            Some((r, offset))
        })
        .collect();

    let mut incoming: HashMap<NodeName, (usize, usize)> = HashMap::new();
    let mut outgoing: HashMap<NodeName, (usize, usize)> = HashMap::new();
    for edge in &layout.edges {
        let e = incoming.entry(edge.to.clone()).or_insert((0, 0));
        e.0 += 1;
        let e = outgoing.entry(edge.from.clone()).or_insert((0, 0));
        e.0 += 1;
    }

    for edge in &layout.edges {
        let Some(from) = layout.nodes.iter().find(|n| n.name == edge.from) else {
            continue;
        };
        let Some(to) = layout.nodes.iter().find(|n| n.name == edge.to) else {
            continue;
        };

        let from_y = *row_offset.get(&from.row).unwrap()
            + row_max_heights.get(&from.row).copied().unwrap_or(0);
        let to_y = row_offset
            .get(&to.row)
            .copied()
            .unwrap()
            .saturating_sub(1)
            .max(from_y + 1);

        let from_cx = {
            let (count, idx) = outgoing.entry(edge.from.clone()).or_insert((1, 0));
            let cx = edge_center(*count, *idx, from.col, from.width);
            let entry = outgoing.get_mut(&edge.from).unwrap();
            entry.1 += 1;
            cx
        };

        let to_cx = {
            let (count, idx) = incoming.entry(edge.to.clone()).or_insert((1, 0));
            let cx = edge_center(*count, *idx, to.col, to.width);
            let entry = incoming.get_mut(&edge.to).unwrap();
            entry.1 += 1;
            cx
        };

        canvas.draw_edge(from_y, from_cx, to_y, to_cx);
        if !edge.label.is_empty() {
            let mid_y = (from_y + to_y) / 2;
            let label_x = from_cx.max(to_cx) + 1;
            canvas.put_str(mid_y, label_x, edge.label.as_ref());
        }
    }

    for node in &layout.nodes {
        let start_y = *row_offset.get(&node.row).unwrap();
        canvas.draw_box(start_y, node.col, node);
    }

    canvas.to_render_string()
}

#[cfg(test)]
mod tests {
    use super::{SequenceStrategy, TopoStrategy, compute_layout, render, topo_sort};

    fn layout(parsed: &crate::parse::ParsedGraph) -> super::GraphLayout {
        compute_layout(parsed, &TopoStrategy).unwrap()
    }
    use crate::parse::{NodeName, parse};

    fn simple_two_nodes() -> String {
        "A\nBody A\n\nB\nBody B\n\nA -> B".to_string()
    }

    #[test]
    fn topo_sort_linear() {
        let parsed = parse(&simple_two_nodes());
        let order = topo_sort(&parsed).unwrap();
        assert_eq!(order, vec![NodeName::new("A"), NodeName::new("B")]);
    }

    #[test]
    fn topo_sort_diamond() {
        let input = "A\n\nB\n\nC\n\nD\n\nA -> B\n\nA -> C\n\nB -> D\n\nC -> D";
        let parsed = parse(input);
        let order = topo_sort(&parsed).unwrap();
        assert_eq!(order[0], NodeName::new("A"));
        assert_eq!(order[order.len() - 1], NodeName::new("D"));
    }

    #[test]
    fn topo_sort_cycle_error() {
        let input = "A\n\nB\n\nA -> B\n\nB -> A";
        let parsed = parse(input);
        let err = topo_sort(&parsed).unwrap_err();
        assert!(err.contains("cycle"));
    }

    #[test]
    fn topo_sort_unsorted_input() {
        let input = "C\n\nB\n\nA\n\nA -> B\n\nB -> C";
        let parsed = parse(input);
        let order = topo_sort(&parsed).unwrap();
        assert_eq!(
            order,
            vec![NodeName::new("A"), NodeName::new("B"), NodeName::new("C")]
        );
    }

    #[test]
    fn render_empty_graph() {
        let parsed = parse("");
        let layout = layout(&parsed);
        let output = render(&layout);
        assert_eq!(output, "");
    }

    #[test]
    fn render_single_node() {
        let parsed = parse("X");
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("X"));
    }

    #[test]
    fn render_two_nodes_with_edge() {
        let parsed = parse(&simple_two_nodes());
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains('\u{25BC}'));
    }

    #[test]
    fn edge_creates_missing_node_for_layout() {
        let parsed = parse("A\n\nA -> Missing");
        let layout = layout(&parsed);
        assert_eq!(layout.nodes.len(), 2);
    }

    #[test]
    fn render_multiple_rows() {
        let input = "A\n\nB\n\nC\n\nA -> B\n\nB -> C";
        let parsed = parse(input);
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains("C"));
        let arrow_count = output.matches('\u{25BC}').count();
        assert_eq!(arrow_count, 2);
    }

    #[test]
    fn render_wide_node() {
        let parsed = parse("VeryLongNodeName\nSome body text here");
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("VeryLongNodeName"));
    }

    #[test]
    fn render_skip_edge_box_interior_clean() {
        let input = "A\n\nB\n\nC\n\nA -> B\n\nB -> C\n\nA -> C";
        let parsed = parse(input);
        let layout = layout(&parsed);
        let output = render(&layout);
        for line in output.lines() {
            if line.contains("B") {
                let chars: Vec<char> = line.chars().collect();
                let positions: Vec<usize> = chars
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == '\u{2502}')
                    .map(|(i, _)| i)
                    .collect();
                if positions.len() >= 2 {
                    let interior: Vec<char> =
                        chars[positions[0] + 1..positions[positions.len() - 1]].to_vec();
                    assert!(
                        !interior.contains(&'\u{25BC}') && !interior.contains(&'\u{2502}'),
                        "edge chars inside B box: {line:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn render_diamond_box_interior_clean() {
        let input = "A\n\nB\n\nC\n\nD\n\nA -> B\n\nA -> C\n\nB -> D\n\nC -> D\n\nA -> D";
        let parsed = parse(input);
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains("C"));
        assert!(output.contains("D"));
        let arrow_count = output.matches('\u{25BC}').count();
        assert_eq!(
            arrow_count, 5,
            "expected 5 arrows for diamond with skip: A->B, A->C, B->D, C->D, A->D"
        );
    }

    #[test]
    fn render_chain_skip_no_edge_in_middle_box() {
        let input = "X\n\nY\n\nZ\n\nX -> Y\n\nY -> Z\n\nX -> Z";
        let parsed = parse(input);
        let layout = layout(&parsed);
        let output = render(&layout);
        let lines: Vec<&str> = output.lines().collect();
        let edge_chars = ['\u{2502}', '\u{25BC}'];
        for line in &lines {
            if line.contains("Y") {
                let chars: Vec<char> = line.chars().collect();
                let positions: Vec<usize> = chars
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == '\u{2502}')
                    .map(|(i, _)| i)
                    .collect();
                if positions.len() >= 2 {
                    let left = positions[0];
                    let right = positions[positions.len() - 1];
                    let interior: Vec<char> = chars[left + 1..right].to_vec();
                    for ch in &interior {
                        assert!(
                            !edge_chars.contains(ch),
                            "edge char '{ch}' found inside Y box interior: {line:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn render_full_mesh_boxes_clean() {
        let input = "A\n\nB\n\nC\n\nD\n\nA -> B\n\nA -> C\n\nA -> D\n\nB -> C\n\nB -> D\n\nC -> D";
        let parsed = parse(input);
        let layout = layout(&parsed);
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains("C"));
        assert!(output.contains("D"));
        let lines: Vec<&str> = output.lines().collect();
        for line in &lines {
            let chars: Vec<char> = line.chars().collect();
            let positions: Vec<usize> = chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == '\u{2502}')
                .map(|(i, _)| i)
                .collect();
            if positions.len() >= 2 {
                let left = positions[0];
                let right = positions[positions.len() - 1];
                let interior: Vec<char> = chars[left + 1..right].to_vec();
                assert!(
                    !interior.contains(&'\u{25BC}'),
                    "arrow inside box border: {line:?}"
                );
            }
        }
    }

    #[test]
    fn sequence_cycle_succeeds() {
        let input = "A\n\nB\n\nA -> B\n\nB -> A";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        assert_eq!(layout.mode, super::LayoutMode::Sequence);
        assert_eq!(layout.nodes.len(), 2);
    }

    #[test]
    fn sequence_forces_sequence_mode() {
        let input = "A\n\nB\n\nA -> B";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        assert_eq!(layout.mode, super::LayoutMode::Sequence);
    }

    #[test]
    fn sequence_lane_order_by_first_appearance() {
        let input = "C\n\nA\n\nB\n\nC -> A\n\nA -> B";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        assert_eq!(
            layout
                .nodes
                .iter()
                .map(|n| n.name.as_ref())
                .collect::<Vec<_>>(),
            vec!["C", "A", "B"]
        );
    }

    #[test]
    fn sequence_render_basic_cycle() {
        let input = "A\n\nB\n\nA -> B\n\nB -> A";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains('\u{2502}'));
        assert!(output.contains('\u{2500}'));
    }

    #[test]
    fn sequence_render_diamond() {
        let input = "A\n\nB\n\nC\n\nD\n\nA -> B\n\nA -> C\n\nB -> D\n\nC -> D";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains("C"));
        assert!(output.contains("D"));
        assert!(output.contains('\u{2502}'));
    }

    #[test]
    fn sequence_render_skip_edge() {
        let input = "X\n\nY\n\nZ\n\nX -> Y\n\nY -> Z\n\nX -> Z";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        let output = render(&layout);
        assert!(output.contains("X"));
        assert!(output.contains("Y"));
        assert!(output.contains("Z"));
        let arrow_count = output.matches('\u{25B6}').count() + output.matches('\u{25C0}').count();
        assert_eq!(arrow_count, 3, "expected 3 arrows for X->Y, Y->Z, X->Z");
    }

    #[test]
    fn sequence_render_long_names() {
        let input = "VeryLongServiceA\n\nShortName\n\nVeryLongServiceA -> ShortName\n\nShortName -> VeryLongServiceA";
        let parsed = parse(input);
        let layout = compute_layout(&parsed, &SequenceStrategy).unwrap();
        let output = render(&layout);
        assert!(output.contains("VeryLongServiceA"));
        assert!(output.contains("ShortName"));
        assert!(output.contains('\u{2502}'));
    }
}
