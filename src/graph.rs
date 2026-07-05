use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::parse::{Edge, NodeName, ParsedGraph};
use crate::wrap::word_wrap;

// ── Canvas ────────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct Canvas {
    grid: Vec<Vec<char>>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            grid: if width == 0 || height == 0 {
                vec![]
            } else {
                vec![vec![' '; width]; height]
            },
        }
    }

    pub fn rows(&self) -> usize {
        self.grid.len()
    }

    pub fn cols(&self) -> usize {
        self.grid.first().map(|r| r.len()).unwrap_or(0)
    }

    fn set(&mut self, y: usize, x: usize, ch: char) {
        if y < self.grid.len() && x < self.grid[0].len() {
            self.grid[y][x] = ch;
        }
    }

    fn get(&self, y: usize, x: usize) -> char {
        if y < self.grid.len() && x < self.grid[0].len() {
            self.grid[y][x]
        } else {
            ' '
        }
    }

    pub fn draw_box(&mut self, y: usize, x: usize, node: &LayoutNode) {
        let (w, h) = (node.width, node.height);

        // Reserve borders
        for i in 0..w {
            self.set(y, x + i, ' ');
            self.set(y + h - 1, x + i, ' ');
        }

        // Corners
        self.set(y, x, '\u{250C}');
        self.set(y, x + w - 1, '\u{2510}');
        self.set(y + h - 1, x, '\u{2514}');
        self.set(y + h - 1, x + w - 1, '\u{2518}');

        // Horizontal borders
        for i in 1..w - 1 {
            self.set(y, x + i, '\u{2500}');
            self.set(y + h - 1, x + i, '\u{2500}');
        }

        // Vertical borders
        for row in 1..h - 1 {
            self.set(y + row, x, '\u{2502}');
            self.set(y + row, x + w - 1, '\u{2502}');
        }

        // Name
        let name_chars: Vec<char> = node.name.chars().collect();
        let name_start = x + 1 + (w - 2 - name_chars.len()) / 2;
        for (i, &ch) in name_chars.iter().enumerate() {
            self.set(y + 1, name_start + i, ch);
        }

        // Body lines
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

    pub fn draw_edge(&mut self, from_y: usize, from_x: usize, to_y: usize, to_cx: usize, spread_x: usize) {
        let canvas_h = self.rows();
        let canvas_w = self.cols();

        let mid_y = from_y + 1;

        // Vertical segment from source
        for yy in from_y..=mid_y {
            if yy < canvas_h && from_x < canvas_w {
                self.set(yy, from_x, '\u{2502}');
            }
        }

        // Horizontal bridge
        let h_start = from_x.min(spread_x);
        let h_end = from_x.max(spread_x);
        for xx in h_start..=h_end {
            if mid_y < canvas_h && xx < canvas_w && self.get(mid_y, xx) == ' ' {
                self.set(mid_y, xx, '\u{2500}');
            }
        }

        // Vertical segment to target
        for yy in (mid_y + 1)..=to_y {
            if self.get(yy, to_cx) != ' ' {
                break;
            }
            self.set(yy, to_cx, '\u{2502}');
        }

        // Arrow head
        self.set(to_y, to_cx, '\u{25BC}');
    }

    pub fn to_render_string(&self) -> String {
        let lines: Vec<String> = self.grid.iter().map(|row| row.iter().collect()).collect();

        let trimmed = lines.into_iter().rfold(Vec::new(), |mut acc, line| {
            if !acc.is_empty() || !line.chars().all(|c| c == ' ') {
                acc.push(line.trim_end().to_string());
            }
            acc
        });

        trimmed.into_iter().rev().collect::<Vec<_>>().join("\n")
    }
}

// ── Layout types ─────────────────────────────────────────────────────────────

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
    pub edges: Vec<Edge>,
}

// ── Layout computation ───────────────────────────────────────────────────────

pub fn compute_layout(parsed: &ParsedGraph) -> Result<GraphLayout, String> {
    let topo_order = topo_sort(parsed)?;
    let depths = compute_depths(parsed, &topo_order);
    let layout = assign_positions(parsed, &topo_order, &depths);
    Ok(layout)
}

fn topo_sort(parsed: &ParsedGraph) -> Result<Vec<NodeName>, String> {
    let adj: HashMap<NodeName, Vec<NodeName>> = parsed.edges.iter().fold(
        parsed.nodes.keys().cloned().map(|k| (k, Vec::new())).collect(),
        |mut adj, edge| {
            if !parsed.nodes.contains_key(&edge.from) {
                tracing::warn!("edge references unknown node: {}", edge.from);
            }
            if !parsed.nodes.contains_key(&edge.to) {
                tracing::warn!("edge references unknown node: {}", edge.to);
            }
            adj.entry(edge.from.clone()).or_default().push(edge.to.clone());
            adj
        },
    );

    let in_degree: HashMap<NodeName, usize> = parsed.edges.iter().fold(
        parsed.nodes.keys().cloned().map(|k| (k, 0usize)).collect(),
        |mut deg, edge| {
            *deg.entry(edge.to.clone()).or_default() += 1;
            deg
        },
    );

    let (order, queue, _deg_deltas) = (0..parsed.nodes.len()).fold(
        (
            Vec::new(),
            in_degree
                .iter()
                .filter(|(_, d)| **d == 0)
                .map(|(n, _)| n.clone())
                .collect::<VecDeque<NodeName>>(),
            HashMap::new(),
        ),
        |(mut order, mut queue, mut deg_deltas), _| {
            let Some(node) = queue.pop_front() else {
                return (order, queue, deg_deltas);
            };
            order.push(node.clone());
            let newly_ready = adj
                .get(&node)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|neighbor| {
                    let delta = deg_deltas.entry(neighbor.clone()).or_insert(0);
                    *delta += 1;
                    let original = in_degree.get(&neighbor).copied().unwrap_or(0);
                    (*delta == original).then_some(neighbor)
                })
                .collect::<Vec<_>>();
            queue.extend(newly_ready);
            (order, queue, deg_deltas)
        },
    );

    if queue.is_empty() && order.len() == parsed.nodes.len() {
        Ok(order)
    } else {
        Err("cycle detected in graph".to_string())
    }
}

fn compute_depths(parsed: &ParsedGraph, topo_order: &[NodeName]) -> HashMap<NodeName, usize> {
    topo_order.iter().fold(HashMap::new(), |mut depths, name| {
        let max_parent_depth = parsed
            .edges
            .iter()
            .filter(|edge| edge.to == *name)
            .filter_map(|edge| depths.get(&edge.from).copied())
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depths.insert(name.clone(), max_parent_depth);
        depths
    })
}

fn assign_positions(
    parsed: &ParsedGraph,
    topo_order: &[NodeName],
    depths: &HashMap<NodeName, usize>,
) -> GraphLayout {
    let row_groups: BTreeMap<usize, Vec<NodeName>> = topo_order.iter().fold(
        BTreeMap::new(),
        |mut groups, name| {
            let row = depths.get(name).copied().unwrap_or(0);
            groups.entry(row).or_default().push(name.clone());
            groups
        },
    );

    let node_info = compute_node_dimensions(parsed);

    let nodes = row_groups
        .into_iter()
        .flat_map(|(row, group)| {
            group.iter().fold(
                (0usize, Vec::new()),
                |(col_offset, mut acc), name| {
                    let info = node_info.get(name).unwrap();
                    let node = LayoutNode {
                        name: name.to_string(),
                        body: info.body.clone(),
                        row,
                        col: col_offset,
                        width: info.width,
                        height: info.height,
                        wrapped_lines: info.wrapped_lines.clone(),
                    };
                    acc.push(node);
                    (col_offset + info.width + 2, acc)
                },
            )
            .1
        })
        .collect();

    GraphLayout {
        nodes,
        edges: parsed.edges.clone(),
    }
}

fn compute_node_dimensions(parsed: &ParsedGraph) -> BTreeMap<NodeName, LayoutNode> {
    parsed
        .nodes
        .iter()
        .map(|(name, body)| {
            let name_len = name.as_ref().chars().count();
            let body_lines = body.is_empty()
                .then_some(vec![name.to_string()])
                .unwrap_or_else(|| {
                    let body_chars = body.chars().count();
                    let est_width = name_len.max(body_chars / 3).clamp(10, 40);
                    word_wrap(body, est_width)
                });

            let max_line_len = body_lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let width = name_len.max(max_line_len) + 2;
            let height = body_lines.len() + 3;

            (
                name.clone(),
                LayoutNode {
                    name: name.to_string(),
                    body: body.to_string(),
                    row: 0,
                    col: 0,
                    width,
                    height,
                    wrapped_lines: body_lines,
                },
            )
        })
        .collect()
}

// ── Rendering ────────────────────────────────────────────────────────────────

pub fn render(layout: &GraphLayout) -> String {
    if layout.nodes.is_empty() {
        return String::new();
    }

    let canvas = render_canvas(layout);
    canvas.to_render_string()
}

fn render_canvas(layout: &GraphLayout) -> Canvas {
    let row_groups: BTreeMap<usize, Vec<&LayoutNode>> = layout.nodes.iter().fold(
        BTreeMap::new(),
        |mut groups, node| {
            groups.entry(node.row).or_default().push(node);
            groups
        },
    );

    let (row_max_widths, row_max_heights): (HashMap<usize, usize>, HashMap<usize, usize>) = row_groups
        .iter()
        .map(|(&row, group)| {
            let max_w = group.iter().map(|n| n.col + n.width).max().unwrap_or(0);
            let max_h = group.iter().map(|n| n.height).max().unwrap_or(0);
            ((row, max_w), (row, max_h))
        })
        .unzip();

    let (min_row, max_row) = match (
        layout.nodes.iter().map(|n| n.row).min(),
        layout.nodes.iter().map(|n| n.row).max(),
    ) {
        (Some(min), Some(max)) => (min, max),
        _ => return Canvas::new(0, 0),
    };

    let max_width = row_max_widths.values().copied().max().unwrap_or(0);

    let row_gap = 3;
    let stride = |row: usize| row_max_heights.get(&row).copied().unwrap_or(0) + row_gap;
    let canvas_height: usize = (min_row..=max_row).map(&stride).sum::<usize>().max(1);
    let mut canvas = Canvas::new(max_width, canvas_height);

    let get_offset = |row: usize| (min_row..row).map(&stride).sum::<usize>();

    layout.nodes.iter().for_each(|node| {
        let start_y = get_offset(node.row);
        let start_x = node.col;
        canvas.draw_box(start_y, start_x, node);
    });

    let incoming_count: HashMap<String, usize> = layout.edges.iter().fold(
        HashMap::new(),
        |mut counts, edge| {
            *counts.entry(edge.to.to_string()).or_default() += 1;
            counts
        },
    );

    let mut idx_map: HashMap<String, usize> = HashMap::new();
    for edge in &layout.edges {
        let (Some(from), Some(to)) = (
            layout.nodes.iter().find(|n| n.name == edge.from.to_string()),
            layout.nodes.iter().find(|n| n.name == edge.to.to_string()),
        ) else {
            continue;
        };

        let from_y = get_offset(from.row) + row_max_heights.get(&from.row).copied().unwrap_or(0);
        let to_y = get_offset(to.row).saturating_sub(1).max(from_y + 1);

        let from_cx = from.col + from.width / 2;
        let to_cx = to.col + to.width / 2;

        let idx = *idx_map.entry(edge.to.to_string()).or_insert(0);
        let count = incoming_count.get(&edge.to.to_string()).copied().unwrap_or(1);
        let spread_x = if count == 1 {
            to_cx
        } else {
            let spread = (to.width - 2).max(count) as f64;
            let step = spread / (count as f64 + 1.0);
            (to.col as f64 + 1.0 + step * (idx as f64 + 1.0)) as usize
        };
        idx_map.insert(edge.to.to_string(), idx + 1);

        canvas.draw_edge(from_y, from_cx, to_y, to_cx, spread_x);
    }

    canvas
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
