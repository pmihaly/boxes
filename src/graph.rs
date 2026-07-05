use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::parse::{Edge, NodeName, ParsedGraph};
use crate::wrap::word_wrap;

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

    fn get(&self, y: usize, x: usize) -> char {
        self.grid.get(y).and_then(|row| row.get(x)).copied().unwrap_or(' ')
    }

    pub fn draw_box(&mut self, y: usize, x: usize, node: &LayoutNode) {
        let (w, h) = (node.width, node.height);

        for i in 0..w {
            self.set(y, x + i, ' ');
            self.set(y + h - 1, x + i, ' ');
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
        let name_start = x + 1 + (w - 2 - name_chars.len()) / 2;
        for (i, &ch) in name_chars.iter().enumerate() {
            self.set(y + 1, name_start + i, ch);
        }

        for (i, line) in node.wrapped_lines.iter().enumerate() {
            let line_y = y + 2 + i;
            if line_y >= self.rows() {
                break;
            }
            let line_chars: Vec<char> = line.chars().collect();
            for (j, &ch) in line_chars.iter().enumerate() {
                let px = x + 1 + j;
                if px < x + w - 1 {
                    self.set(line_y, px, ch);
                }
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
                if self.get(yy, cx) != ' ' {
                    break;
                }
                self.set(yy, cx, '\u{2502}');
            }
            self.set(to_y, cx, '\u{25BC}');
            return;
        }

        let mid_y = (from_y + to_y) / 2;
        let mid_y = mid_y.max(from_y + 1).min(to_y.saturating_sub(2));

        for yy in from_y..mid_y {
            if self.get(yy, from_cx) != ' ' {
                break;
            }
            self.set(yy, from_cx, '\u{2502}');
        }

        let (h_start, h_end) = if from_cx < to_cx {
            (from_cx + 1, to_cx)
        } else {
            (to_cx + 1, from_cx)
        };
        for xx in h_start..h_end {
            let ch = self.get(mid_y, xx);
            if ch != ' ' && ch != '\u{2500}' {
                break;
            }
            self.set(mid_y, xx, '\u{2500}');
        }

        let corner_from = if from_cx < to_cx { '\u{2514}' } else { '\u{2518}' };
        self.set(mid_y, from_cx, corner_from);

        let corner_to = if from_cx < to_cx { '\u{2510}' } else { '\u{250C}' };
        self.set(mid_y, to_cx, corner_to);

        for yy in (mid_y + 1)..to_y {
            if self.get(yy, to_cx) != ' ' {
                break;
            }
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
}

#[derive(Debug)]
pub struct GraphLayout {
    pub nodes: Vec<LayoutNode>,
    pub edges: Vec<Edge>,
}

pub fn compute_layout(parsed: &ParsedGraph) -> Result<GraphLayout, String> {
    let topo_order = topo_sort(parsed)?;

    let mut depths: HashMap<NodeName, usize> = HashMap::new();
    for name in &topo_order {
        let mut max_parent_depth = 0usize;
        for edge in &parsed.edges {
            if edge.to == *name && let Some(&d) = depths.get(&edge.from) {
                max_parent_depth = max_parent_depth.max(d + 1);
            }
        }
        depths.insert(name.clone(), max_parent_depth);
    }

    let mut row_groups: BTreeMap<usize, Vec<NodeName>> = BTreeMap::new();
    for name in &topo_order {
        let row = depths.get(name).copied().unwrap_or(0);
        row_groups.entry(row).or_default().push(name.clone());
    }

    let mut dimensions: HashMap<NodeName, (usize, usize, Vec<String>)> = HashMap::new();
    for (name, body) in &parsed.nodes {
        let name_len = name.as_ref().chars().count();
        let wrapped_lines = if body.is_empty() {
            vec![name.to_string()]
        } else {
            let body_chars = body.as_ref().chars().count();
            let est_width = name_len.max(body_chars / 3).clamp(10, 40);
            word_wrap(body.as_ref(), est_width)
        };

        let mut max_line_len = 0;
        for l in &wrapped_lines {
            max_line_len = max_line_len.max(l.chars().count());
        }
        let width = name_len.max(max_line_len) + 2;
        let height = wrapped_lines.len() + 3;

        dimensions.insert(name.clone(), (width, height, wrapped_lines));
    }

    let mut nodes = Vec::new();
    for (row, group) in row_groups {
        let mut col_offset = 0;
        for name in &group {
            let (width, height, wrapped_lines) = dimensions.get(name).unwrap();
            nodes.push(LayoutNode {
                name: name.clone(),
                row,
                col: col_offset,
                width: *width,
                height: *height,
                wrapped_lines: wrapped_lines.clone(),
            });
            col_offset += width + 2;
        }
    }

    Ok(GraphLayout {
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
        if !parsed.nodes.contains_key(&edge.from) {
            tracing::warn!("edge references unknown node: {}", edge.from);
        }
        if !parsed.nodes.contains_key(&edge.to) {
            tracing::warn!("edge references unknown node: {}", edge.to);
        }
        adj.entry(edge.from.clone()).or_default().push(edge.to.clone());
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
        for neighbor in adj.get(&node).cloned().unwrap_or_default() {
            let deg = in_degree.entry(neighbor.clone()).or_default();
            *deg -= 1;
            if *deg == 0 {
                queue.push_back(neighbor);
            }
        }
    }

    if order.len() == parsed.nodes.len() {
        Ok(order)
    } else {
        Err("cycle detected in graph".to_string())
    }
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

    let mut min_row: Option<usize> = None;
    let mut max_row: Option<usize> = None;
    for n in &layout.nodes {
        min_row = Some(match min_row {
            Some(m) => m.min(n.row),
            None => n.row,
        });
        max_row = Some(match max_row {
            Some(m) => m.max(n.row),
            None => n.row,
        });
    }
    let (Some(min_row), Some(max_row)) = (min_row, max_row) else {
        return Canvas::new(0, 0).to_render_string();
    };

    let mut max_width = 0;
    for &w in row_max_widths.values() {
        max_width = max_width.max(w);
    }

    let row_gap = 3;
    let mut canvas_height = 0usize;
    for r in min_row..=max_row {
        canvas_height += row_max_heights.get(&r).copied().unwrap_or(0) + row_gap;
    }
    canvas_height = canvas_height.max(1);
    let mut canvas = Canvas::new(max_width, canvas_height);

    let mut row_offset: HashMap<usize, usize> = HashMap::new();
    let mut running = 0;
    for r in min_row..=max_row {
        row_offset.insert(r, running);
        running += row_max_heights.get(&r).copied().unwrap_or(0) + row_gap;
    }

    for node in &layout.nodes {
        let start_y = *row_offset.get(&node.row).unwrap();
        canvas.draw_box(start_y, node.col, node);
    }

    let mut incoming: HashMap<NodeName, (usize, usize)> = HashMap::new();
    let mut outgoing: HashMap<NodeName, (usize, usize)> = HashMap::new();
    for edge in &layout.edges {
        let e = incoming.entry(edge.to.clone()).or_insert((0, 0));
        e.0 += 1;
        let e = outgoing.entry(edge.from.clone()).or_insert((0, 0));
        e.0 += 1;
    }

    for edge in &layout.edges {
        let Some(from) = layout.nodes.iter().find(|n| n.name == edge.from) else { continue };
        let Some(to) = layout.nodes.iter().find(|n| n.name == edge.to) else { continue };

        let from_y = *row_offset.get(&from.row).unwrap() + row_max_heights.get(&from.row).copied().unwrap_or(0);
        let to_y = row_offset.get(&to.row).copied().unwrap().saturating_sub(1).max(from_y + 1);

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
    }

    canvas.to_render_string()
}

#[cfg(test)]
mod tests {
    use super::{compute_layout, render, topo_sort};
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
        assert_eq!(order, vec![NodeName::new("A"), NodeName::new("B"), NodeName::new("C")]);
    }

    #[test]
    fn render_empty_graph() {
        let parsed = parse("");
        let layout = compute_layout(&parsed).unwrap();
        let output = render(&layout);
        assert_eq!(output, "");
    }

    #[test]
    fn render_single_node() {
        let parsed = parse("X");
        let layout = compute_layout(&parsed).unwrap();
        let output = render(&layout);
        assert!(output.contains("X"));
    }

    #[test]
    fn render_two_nodes_with_edge() {
        let parsed = parse(&simple_two_nodes());
        let layout = compute_layout(&parsed).unwrap();
        let output = render(&layout);
        assert!(output.contains("A"));
        assert!(output.contains("B"));
        assert!(output.contains('\u{25BC}'));
    }

    #[test]
    fn unknown_edge_target_fails_with_cycle() {
        let parsed = parse("A\n\nA -> Missing");
        let err = compute_layout(&parsed).unwrap_err();
        assert!(err.contains("cycle"));
    }

    #[test]
    fn render_multiple_rows() {
        let input = "A\n\nB\n\nC\n\nA -> B\n\nB -> C";
        let parsed = parse(input);
        let layout = compute_layout(&parsed).unwrap();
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
        let layout = compute_layout(&parsed).unwrap();
        let output = render(&layout);
        assert!(output.contains("VeryLongNodeName"));
    }
}
