use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::parse::{Edge, NodeName, ParsedGraph};
use crate::wrap::word_wrap;

#[derive(Debug)]
pub struct Canvas {
    grid: Vec<Vec<char>>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let row = vec![' '; width];
        Self {
            grid: match width > 0 && height > 0 {
                true => vec![row; height],
                false => Vec::new(),
            },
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

        let name_chars: Vec<char> = node.name.chars().collect();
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

#[derive(Debug, Clone)]
pub struct NodeDimensions {
    pub width: usize,
    pub height: usize,
    pub wrapped_lines: Vec<String>,
}

pub fn compute_layout(parsed: &ParsedGraph) -> Result<GraphLayout, String> {
    let topo_order = topo_sort(parsed)?;

    let depths = topo_order.iter().fold(HashMap::new(), |mut depths, name| {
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
    });

    let row_groups: BTreeMap<usize, Vec<NodeName>> = topo_order.iter().fold(
        BTreeMap::new(),
        |mut groups, name| {
            let row = depths.get(name).copied().unwrap_or(0);
            groups.entry(row).or_default().push(name.clone());
            groups
        },
    );

    let node_info = parsed
        .nodes
        .iter()
        .map(|(name, body)| {
            let name_len = name.as_ref().chars().count();
            let wrapped_lines = if body.is_empty() {
                vec![name.to_string()]
            } else {
                let body_chars = body.chars().count();
                let est_width = name_len.max(body_chars / 3).clamp(10, 40);
                word_wrap(body, est_width)
            };

            let max_line_len = wrapped_lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let width = name_len.max(max_line_len) + 2;
            let height = wrapped_lines.len() + 3;

            (
                name.clone(),
                NodeDimensions {
                    width,
                    height,
                    wrapped_lines,
                },
            )
        })
        .collect::<BTreeMap<NodeName, NodeDimensions>>();

    let nodes = row_groups
        .into_iter()
        .flat_map(|(row, group)| {
            group.iter().fold(
                (0usize, Vec::new()),
                |(col_offset, mut acc), name| {
                    let dims = node_info.get(name).unwrap();
                    let node = LayoutNode {
                        name: name.clone(),
                        row,
                        col: col_offset,
                        width: dims.width,
                        height: dims.height,
                        wrapped_lines: dims.wrapped_lines.clone(),
                    };
                    acc.push(node);
                    (col_offset + dims.width + 2, acc)
                },
            )
            .1
        })
        .collect();

    Ok(GraphLayout {
        nodes,
        edges: parsed.edges.clone(),
    })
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
        return Ok(order);
    }
    Err("cycle detected in graph".to_string())
}

pub fn render(layout: &GraphLayout) -> String {
    if layout.nodes.is_empty() {
        return String::new();
    }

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
        _ => return Canvas::new(0, 0).to_render_string(),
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

    let mut incoming_idx: HashMap<NodeName, usize> = HashMap::new();
    let incoming_count: HashMap<NodeName, usize> = layout.edges.iter().fold(
        HashMap::new(),
        |mut counts, edge| {
            *counts.entry(edge.to.clone()).or_default() += 1;
            counts
        },
    );

    let mut outgoing_idx: HashMap<NodeName, usize> = HashMap::new();
    let outgoing_count: HashMap<NodeName, usize> = layout.edges.iter().fold(
        HashMap::new(),
        |mut counts, edge| {
            *counts.entry(edge.from.clone()).or_default() += 1;
            counts
        },
    );

    for edge in &layout.edges {
        let Some(from) = layout.nodes.iter().find(|n| n.name == edge.from) else { continue };
        let Some(to) = layout.nodes.iter().find(|n| n.name == edge.to) else { continue };

        let from_y = get_offset(from.row) + row_max_heights.get(&from.row).copied().unwrap_or(0);
        let to_y = get_offset(to.row).saturating_sub(1).max(from_y + 1);

        let from_cx = {
            let idx = *outgoing_idx.entry(edge.from.clone()).or_default();
            *outgoing_idx.entry(edge.from.clone()).or_default() = idx + 1;
            let count = outgoing_count.get(&edge.from).copied().unwrap_or(1);
            if count > 1 {
                let span = from.width.max(count + 1) as f64;
                let step = span / (count as f64 + 1.0);
                (from.col as f64 + step * (idx as f64 + 1.0)) as usize
            } else {
                from.col + from.width / 2
            }
        };

        let to_cx = {
            let idx = *incoming_idx.entry(edge.to.clone()).or_default();
            *incoming_idx.entry(edge.to.clone()).or_default() = idx + 1;
            let count = incoming_count.get(&edge.to).copied().unwrap_or(1);
            if count > 1 {
                let span = to.width.max(count + 1) as f64;
                let step = span / (count as f64 + 1.0);
                (to.col as f64 + step * (idx as f64 + 1.0)) as usize
            } else {
                to.col + to.width / 2
            }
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
