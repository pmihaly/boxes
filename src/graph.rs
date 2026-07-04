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
        let height = body_lines.len() + 2;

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

    // Compute per-row max widths for canvas sizing
    let mut row_max_widths: HashMap<usize, usize> = HashMap::new();
    for (&_row, group) in &row_groups {
        let max_w = group.iter().map(|n| n.col + n.width).max().unwrap_or(0);
        let row = group[0].row;
        row_max_widths.insert(row, max_w);
    }

    let min_row = layout.nodes.iter().map(|n| n.row).min().unwrap();
    let max_row = layout.nodes.iter().map(|n| n.row).max().unwrap();
    let num_rows = max_row - min_row + 1;

    let max_width = row_max_widths.values().copied().max().unwrap_or(0);

    let height = num_rows * 10;
    let mut canvas = vec![vec![' '; max_width]; height];

    let row_gap = 3;
    for node in &layout.nodes {
        let start_y = (node.row - min_row) * (node.height + row_gap);
        let start_x = node.col;

        draw_box(&mut canvas, start_y, start_x, node);
    }

    for (from_name, to_name) in &layout.edges {
        let from_node = layout.nodes.iter().find(|n| n.name == *from_name);
        let to_node = layout.nodes.iter().find(|n| n.name == *to_name);
        if let (Some(from), Some(to)) = (from_node, to_node) {
            let from_x = from.col;
            let to_x = to.col;

            let from_y = (from.row - min_row) * (from.height + row_gap) + from.height;
            let to_y = (to.row - min_row) * (to.height + row_gap);

            let from_cx = from_x + from.width / 2;
            let to_cx = to_x + to.width / 2;

            draw_edge(&mut canvas, from_y, from_cx, to_y, to_cx);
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
        canvas[y][x + w - 1] = '\u{250F}';
    }
    if y + h - 1 < canvas.len() && x < canvas[0].len() {
        canvas[y + h - 1][x] = '\u{2514}';
    }
    if y + h - 1 < canvas.len() && x + w - 1 < canvas[0].len() {
        canvas[y + h - 1][x + w - 1] = '\u{2517}';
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
    to_x: usize,
) {
    let mut y = from_y;
    let x = from_x;

    while y < to_y {
        if y + 1 < canvas.len() && x < canvas[0].len() {
            if canvas[y + 1][x] == ' ' {
                canvas[y + 1][x] = '\u{2502}';
                y += 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    if x < to_x {
        for i in x..=to_x {
            if y < canvas.len() && i < canvas[0].len() && canvas[y][i] == ' ' {
                canvas[y][i] = '\u{2500}';
            }
        }
        if y < canvas.len() && to_x < canvas[0].len() {
            canvas[y][to_x] = '\u{251C}';
        }
    } else if x > to_x {
        for i in (to_x..=x).rev() {
            if y < canvas.len() && i < canvas[0].len() && canvas[y][i] == ' ' {
                canvas[y][i] = '\u{2500}';
            }
        }
        if y < canvas.len() && to_x < canvas[0].len() {
            canvas[y][to_x] = '\u{251C}';
        }
    }

    if y < to_y {
        while y < to_y {
            if y + 1 < canvas.len() && to_x < canvas[0].len() {
                if canvas[y + 1][to_x] == ' ' {
                    canvas[y + 1][to_x] = '\u{2502}';
                    y += 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    if y < canvas.len() && to_x < canvas[0].len() {
        canvas[y][to_x] = '\u{25E6}';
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
