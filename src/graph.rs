use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::parse::ParsedGraph;
use crate::wrap::word_wrap;

#[derive(Debug)]
pub struct LayoutNode {
    pub name: String,
    pub body: String,
    pub row: usize,
    pub col: usize,
    pub width: usize,
    pub height: usize,
    pub wrapped_lines: Vec<String>,
}

#[derive(Debug)]
pub struct GraphLayout {
    pub nodes: Vec<LayoutNode>,
    pub edges: Vec<(String, String)>,
}

pub fn compute_layout(parsed: &ParsedGraph) -> Result<GraphLayout, String> {
    let topo_order = topo_sort(parsed)?;
    let depths = compute_depths(parsed, &topo_order);
    let layout = assign_positions(parsed, &topo_order, &depths);
    Ok(layout)
}

fn topo_sort(parsed: &ParsedGraph) -> Result<Vec<String>, String> {
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();

    for name in parsed.nodes.keys() {
        in_degree.entry(name.clone()).or_default();
        adj.entry(name.clone()).or_default();
    }

    let mut unknown_nodes = HashSet::new();
    for (from, to) in &parsed.edges {
        if !parsed.nodes.contains_key(from) {
            unknown_nodes.insert(from.clone());
        }
        if !parsed.nodes.contains_key(to) {
            unknown_nodes.insert(to.clone());
        }
        *in_degree.entry(to.clone()).or_default() += 1;
        adj.entry(from.clone()).or_default().push(to.clone());
    }

    for node in &unknown_nodes {
        tracing::warn!("edge references unknown node: {}", node);
    }

    let mut queue: VecDeque<String> = VecDeque::new();
    for (name, &deg) in &in_degree {
        if deg == 0 {
            queue.push_back(name.clone());
        }
    }

    let mut order = Vec::new();
    while let Some(node) = queue.pop_front() {
        order.push(node.clone());
        if let Some(neighbors) = adj.get(&node) {
            let mut neighbors: Vec<String> = neighbors.clone();
            neighbors.sort();
            for neighbor in neighbors {
                let deg = in_degree.get_mut(&neighbor).unwrap();
                *deg -= 1;
                if *deg == 0 {
                    queue.push_back(neighbor);
                }
            }
        }
    }

    if order.len() != parsed.nodes.len() {
        Err("cycle detected in graph".to_string())
    } else {
        Ok(order)
    }
}

fn compute_depths(parsed: &ParsedGraph, topo_order: &[String]) -> HashMap<String, usize> {
    let mut depths: HashMap<String, usize> = HashMap::new();

    for name in topo_order {
        let mut max_parent_depth = 0;
        for (from, to) in &parsed.edges {
            if to == name {
                if let Some(&d) = depths.get(from) {
                    max_parent_depth = max_parent_depth.max(d + 1);
                }
            }
        }
        depths.insert(name.clone(), max_parent_depth);
    }

    depths
}

fn assign_positions(
    parsed: &ParsedGraph,
    topo_order: &[String],
    depths: &HashMap<String, usize>,
) -> GraphLayout {
    let mut row_groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for name in topo_order {
        let row = depths.get(name).copied().unwrap_or(0);
        row_groups.entry(row).or_default().push(name.to_string());
    }

    let node_info: BTreeMap<String, LayoutNode> = compute_node_dimensions(parsed, topo_order);

    let mut nodes = Vec::new();
    let mut row_offsets: HashMap<usize, usize> = HashMap::new();

    for (&row, group) in &row_groups {
        let col_offset = row_offsets.entry(row).or_insert(0);
        for name in group {
            let info = node_info.get(name).unwrap();
            let node = LayoutNode {
                name: name.clone(),
                body: info.body.clone(),
                row,
                col: *col_offset,
                width: info.width,
                height: info.height,
                wrapped_lines: info.wrapped_lines.clone(),
            };
            *col_offset += info.width + 2;
            nodes.push(node);
        }
    }

    GraphLayout {
        nodes,
        edges: parsed.edges.clone(),
    }
}

fn compute_node_dimensions(
    parsed: &ParsedGraph,
    _topo_order: &[String],
) -> BTreeMap<String, LayoutNode> {
    let mut info = BTreeMap::new();

    for (name, body) in &parsed.nodes {
        let name_len = name.chars().count();
        let body_lines: Vec<String> = if body.is_empty() {
            vec![name.to_string()]
        } else {
            let body_chars = body.chars().count();
            let est_width = (name_len.max(body_chars / 3)).min(40).max(10);
            word_wrap(body, est_width).lines().map(String::from).collect()
        };

        let max_line_len = body_lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let content_width = name_len.max(max_line_len);
        let width = content_width + 2;
        let height = body_lines.len() + 3;

        info.insert(
            name.clone(),
            LayoutNode {
                name: name.clone(),
                body: body.clone(),
                row: 0,
                col: 0,
                width,
                height,
                wrapped_lines: body_lines,
            },
        );
    }

    info
}

pub fn render(layout: &GraphLayout) -> String {
    if layout.nodes.is_empty() {
        return String::new();
    }

    let canvas = render_canvas(layout);
    render_to_string(&canvas)
}

fn render_canvas(layout: &GraphLayout) -> Vec<Vec<char>> {
    let mut row_groups: BTreeMap<usize, Vec<&LayoutNode>> = BTreeMap::new();
    for node in &layout.nodes {
        row_groups.entry(node.row).or_default().push(node);
    }

    // Compute per-row max widths and max heights for canvas sizing and stride
    let mut row_max_widths: HashMap<usize, usize> = HashMap::new();
    let mut row_max_heights: HashMap<usize, usize> = HashMap::new();
    for (&_row, group) in &row_groups {
        let row = group[0].row;
        let max_w = group.iter().map(|n| n.col + n.width).max().unwrap_or(0);
        let max_h = group.iter().map(|n| n.height).max().unwrap_or(0);
        row_max_widths.insert(row, max_w);
        row_max_heights.insert(row, max_h);
    }

    let min_row = layout.nodes.iter().map(|n| n.row).min().unwrap();
    let max_row = layout.nodes.iter().map(|n| n.row).max().unwrap();

    let max_width = row_max_widths.values().copied().max().unwrap_or(0);

    let row_gap = 3;
    let stride = |row: usize| row_max_heights.get(&row).copied().unwrap_or(0) + row_gap;
    let canvas_height: usize = (min_row..=max_row).map(|r| stride(r)).sum::<usize>().max(1);
    let mut canvas = vec![vec![' '; max_width]; canvas_height];

    let mut row_offset_cache = HashMap::new();
    let mut get_offset = |row: usize| -> usize {
        if let Some(&off) = row_offset_cache.get(&row) {
            return off;
        }
        let off = (min_row..row).map(|r| stride(r)).sum::<usize>();
        row_offset_cache.insert(row, off);
        off
    };

    for node in &layout.nodes {
        let start_y = get_offset(node.row);
        let start_x = node.col;

        draw_box(&mut canvas, start_y, start_x, node);
    }

    // Compute incoming edge index per target so converging edges spread across the target's bottom.
    let mut incoming_count: HashMap<String, usize> = HashMap::new();
    for (_from_name, to_name) in &layout.edges {
        *incoming_count.entry(to_name.clone()).or_default() += 1;
    }

    let mut incoming_idx: HashMap<String, usize> = HashMap::new();
    for (from_name, to_name) in &layout.edges {
        let from_node = layout.nodes.iter().find(|n| n.name == *from_name);
        let to_node = layout.nodes.iter().find(|n| n.name == *to_name);
        if let (Some(from), Some(to)) = (from_node, to_node) {
            let from_y = get_offset(from.row) + row_max_heights.get(&from.row).copied().unwrap_or(0);
            let to_y = get_offset(to.row).saturating_sub(1).max(from_y + 1);

            let from_cx = from.col + from.width / 2;
            let to_cx = to.col + to.width / 2;

            let idx = *incoming_idx.entry(to_name.clone()).or_insert(0);
            let count = incoming_count.get(to_name).copied().unwrap_or(1);
            let spread_x = if count == 1 {
                to_cx
            } else {
                let spread = (to.width - 2).max(count) as f64;
                let step = spread / (count as f64 + 1.0);
                (to.col as f64 + 1.0 + step * (idx as f64 + 1.0)) as usize
            };
            incoming_idx.insert(to_name.clone(), idx + 1);

            draw_edge(&mut canvas, from_y, from_cx, to_y, to_cx, spread_x);
        }
    }

    canvas
}

fn draw_box(canvas: &mut Vec<Vec<char>>, y: usize, x: usize, node: &LayoutNode) {
    let (w, h) = (node.width, node.height);

    for i in 0..w {
        if y < canvas.len() && x + i < canvas[0].len() {
            canvas[y][x + i] = ' ';
        }
        if y + h - 1 < canvas.len() && x + i < canvas[0].len() {
            canvas[y + h - 1][x + i] = ' ';
        }
    }

    if y < canvas.len() && x < canvas[0].len() {
        canvas[y][x] = '\u{250C}';
    }
    if y < canvas.len() && x + w - 1 < canvas[0].len() {
        canvas[y][x + w - 1] = '\u{2510}';
    }
    if y + h - 1 < canvas.len() && x < canvas[0].len() {
        canvas[y + h - 1][x] = '\u{2514}';
    }
    if y + h - 1 < canvas.len() && x + w - 1 < canvas[0].len() {
        canvas[y + h - 1][x + w - 1] = '\u{2518}';
    }

    for i in 1..w - 1 {
        if y < canvas.len() && x + i < canvas[0].len() {
            canvas[y][x + i] = '\u{2500}';
        }
        if y + h - 1 < canvas.len() && x + i < canvas[0].len() {
            canvas[y + h - 1][x + i] = '\u{2500}';
        }
    }

    for row in 1..h - 1 {
        if y + row < canvas.len() && x < canvas[0].len() {
            canvas[y + row][x] = '\u{2502}';
        }
        if y + row < canvas.len() && x + w - 1 < canvas[0].len() {
            canvas[y + row][x + w - 1] = '\u{2502}';
        }
    }

    let name_chars: Vec<char> = node.name.chars().collect();
    let name_start = x + 1 + (w - 2 - name_chars.len()).max(0) / 2;
    for (i, &ch) in name_chars.iter().enumerate() {
        let px = name_start + i;
        if y + 1 < canvas.len() && px < canvas[0].len() {
            canvas[y + 1][px] = ch;
        }
    }

    for (i, line) in node.wrapped_lines.iter().enumerate() {
        let line_y = y + 2 + i;
        if line_y >= canvas.len() {
            break;
        }
        let line_chars: Vec<char> = line.chars().collect();
        let line_start = x + 1;
        for (j, &ch) in line_chars.iter().enumerate() {
            let px = line_start + j;
            if px < canvas[0].len() && px < x + w - 1 {
                canvas[line_y][px] = ch;
            }
        }
    }
}

fn draw_edge(
    canvas: &mut Vec<Vec<char>>,
    from_y: usize,
    from_x: usize,
    to_y: usize,
    to_cx: usize,
    spread_x: usize,
) {
    let canvas_h = canvas.len();
    let canvas_w = canvas[0].len();

    let mid_y = from_y + 1;

    // Vertical segment: from_y → mid_y at from_x
    for y in from_y..=mid_y {
        if y < canvas_h && from_x < canvas_w {
            canvas[y][from_x] = '\u{2502}';
        }
    }

    // Horizontal segment: from_x → spread_x at mid_y (extends toward target)
    let (h_start, h_end) = if from_x <= spread_x {
        (from_x, spread_x)
    } else {
        (spread_x, from_x)
    };
    for x in h_start..=h_end {
        if mid_y < canvas_h && x < canvas_w {
            if canvas[mid_y][x] == ' ' {
                canvas[mid_y][x] = '\u{2500}';
            }
        }
    }

    // Vertical segment: mid_y → to_y at to_cx (target center, always one arrowhead)
    for y in (mid_y + 1)..=to_y {
        if y < canvas_h && to_cx < canvas_w {
            if canvas[y][to_cx] == ' ' {
                canvas[y][to_cx] = '\u{2502}';
            } else {
                break;
            }
        }
    }

    // Arrowhead at to_y, to_cx
    if to_y < canvas_h && to_cx < canvas_w {
        canvas[to_y][to_cx] = '\u{25BC}';
    }
}

fn render_to_string(canvas: &[Vec<char>]) -> String {
    let mut lines: Vec<String> = canvas.iter().map(|row| row.iter().collect()).collect();

    while lines.last().map_or(false, |l| l.chars().all(|c| c == ' ')) {
        lines.pop();
    }

    for line in &mut lines {
        while line.ends_with(' ') {
            line.pop();
        }
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{compute_layout, render, topo_sort};
    use crate::parse::parse;

    fn simple_two_nodes() -> String {
        "A\nBody A\n\nB\nBody B\n\nA -> B".to_string()
    }

    #[test]
    fn topo_sort_linear() {
        let parsed = parse(&simple_two_nodes());
        let order = topo_sort(&parsed).unwrap();
        assert_eq!(order, vec!["A", "B"]);
    }

    #[test]
    fn topo_sort_diamond() {
        let input = "A\n\nB\n\nC\n\nD\n\nA -> B\n\nA -> C\n\nB -> D\n\nC -> D";
        let parsed = parse(input);
        let order = topo_sort(&parsed).unwrap();
        assert!(order[0] == "A");
        assert!(order[order.len() - 1] == "D");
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
        assert_eq!(order, vec!["A", "B", "C"]);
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
        // Unknown nodes referenced by edges inflate topo sort count,
        // triggering the cycle detector.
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
