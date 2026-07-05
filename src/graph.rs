use std::collections::{BTreeMap, HashMap, VecDeque};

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
    let adj: HashMap<String, Vec<String>> = parsed.edges.iter().fold(
        parsed
            .nodes
            .keys()
            .cloned()
            .map(|k| (k, Vec::new()))
            .collect(),
        |mut adj, (from, to)| {
            if !parsed.nodes.contains_key(from) {
                tracing::warn!("edge references unknown node: {}", from);
            }
            if !parsed.nodes.contains_key(to) {
                tracing::warn!("edge references unknown node: {}", to);
            }
            adj.entry(from.clone()).or_default().push(to.clone());
            adj
        },
    );

    let in_degree: HashMap<String, usize> = parsed.edges.iter().fold(
        parsed.nodes.keys().cloned().map(|k| (k, 0usize)).collect(),
        |mut deg, (_from, to)| {
            *deg.entry(to.clone()).or_default() += 1;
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
                .collect::<VecDeque<String>>(),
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

fn compute_depths(parsed: &ParsedGraph, topo_order: &[String]) -> HashMap<String, usize> {
    topo_order.iter().fold(HashMap::new(), |mut depths, name| {
        let max_parent_depth = parsed
            .edges
            .iter()
            .filter(|(_, to)| to == name)
            .filter_map(|(from, _)| depths.get(from).copied())
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depths.insert(name.clone(), max_parent_depth);
        depths
    })
}

fn assign_positions(
    parsed: &ParsedGraph,
    topo_order: &[String],
    depths: &HashMap<String, usize>,
) -> GraphLayout {
    let row_groups: BTreeMap<usize, Vec<String>> = topo_order.iter().fold(
        BTreeMap::new(),
        |mut groups, name| {
            let row = depths.get(name).copied().unwrap_or(0);
            groups.entry(row).or_default().push(name.to_string());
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
                        name: name.clone(),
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

fn compute_node_dimensions(parsed: &ParsedGraph) -> BTreeMap<String, LayoutNode> {
    parsed
        .nodes
        .iter()
        .map(|(name, body)| {
            let name_len = name.chars().count();
            let body_lines = body.is_empty()
                .then_some(vec![name.clone()])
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
                    name: name.clone(),
                    body: body.clone(),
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

pub fn render(layout: &GraphLayout) -> String {
    if layout.nodes.is_empty() {
        return String::new();
    }

    let canvas = render_canvas(layout);
    render_to_string(&canvas)
}

fn render_canvas(layout: &GraphLayout) -> Vec<Vec<char>> {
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
        _ => return vec![],
    };

    let max_width = row_max_widths.values().copied().max().unwrap_or(0);

    let row_gap = 3;
    let stride = |row: usize| row_max_heights.get(&row).copied().unwrap_or(0) + row_gap;
    let canvas_height: usize = (min_row..=max_row).map(&stride).sum::<usize>().max(1);
    let mut canvas = vec![vec![' '; max_width]; canvas_height];

    let get_offset = |row: usize| (min_row..row).map(&stride).sum::<usize>();

    layout.nodes.iter().for_each(|node| {
        let start_y = get_offset(node.row);
        let start_x = node.col;
        draw_box(&mut canvas, start_y, start_x, node);
    });

    let incoming_count: HashMap<String, usize> = layout.edges.iter().fold(
        HashMap::new(),
        |mut counts, (_from, to)| {
            *counts.entry(to.clone()).or_default() += 1;
            counts
        },
    );

    let (_idx_map, canvas) = layout.edges.iter().fold(
        (HashMap::new(), canvas),
        |(mut idx_map, mut canvas), (from_name, to_name)| {
            let (Some(from), Some(to)) = (
                layout.nodes.iter().find(|n| n.name == *from_name),
                layout.nodes.iter().find(|n| n.name == *to_name),
            ) else {
                return (idx_map, canvas);
            };

            let from_y =
                get_offset(from.row) + row_max_heights.get(&from.row).copied().unwrap_or(0);
            let to_y = get_offset(to.row).saturating_sub(1).max(from_y + 1);

            let from_cx = from.col + from.width / 2;
            let to_cx = to.col + to.width / 2;

            let idx = *idx_map.entry(to_name.clone()).or_insert(0);
            let count = incoming_count.get(to_name).copied().unwrap_or(1);
            let spread_x = if count == 1 {
                to_cx
            } else {
                let spread = (to.width - 2).max(count) as f64;
                let step = spread / (count as f64 + 1.0);
                (to.col as f64 + 1.0 + step * (idx as f64 + 1.0)) as usize
            };
            idx_map.insert(to_name.clone(), idx + 1);

            draw_edge(&mut canvas, from_y, from_cx, to_y, to_cx, spread_x);
            (idx_map, canvas)
        },
    );

    canvas
}

fn draw_box(canvas: &mut [Vec<char>], y: usize, x: usize, node: &LayoutNode) {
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
    let name_start = x + 1 + (w - 2 - name_chars.len()) / 2;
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

#[allow(clippy::needless_range_loop)]
fn draw_edge(
    canvas: &mut [Vec<char>],
    from_y: usize,
    from_x: usize,
    to_y: usize,
    to_cx: usize,
    spread_x: usize,
) {
    let canvas_h = canvas.len();
    let canvas_w = canvas[0].len();

    let mid_y = from_y + 1;

    for y in from_y..=mid_y {
        if y < canvas_h && from_x < canvas_w {
            canvas[y][from_x] = '\u{2502}';
        }
    }

    let h_start = from_x.min(spread_x);
    let h_end = from_x.max(spread_x);
    for x in h_start..=h_end {
        if mid_y < canvas_h && x < canvas_w && canvas[mid_y][x] == ' ' {
            canvas[mid_y][x] = '\u{2500}';
        }
    }

    for y in (mid_y + 1)..=to_y {
        if !(y < canvas_h && to_cx < canvas_w && canvas[y][to_cx] == ' ') {
            break;
        }
        canvas[y][to_cx] = '\u{2502}';
    }

    if to_y < canvas_h && to_cx < canvas_w {
        canvas[to_y][to_cx] = '\u{25BC}';
    }
}

fn render_to_string(canvas: &[Vec<char>]) -> String {
    let lines: Vec<String> = canvas.iter().map(|row| row.iter().collect()).collect();

    let trimmed = lines.into_iter().rfold(Vec::new(), |mut acc, line| {
        if !acc.is_empty() || !line.chars().all(|c| c == ' ') {
            acc.push(line.trim_end().to_string());
        }
        acc
    });

    trimmed.into_iter().rev().collect::<Vec<_>>().join("\n")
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
