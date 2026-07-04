use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct ParsedGraph {
    pub nodes: BTreeMap<String, String>,
    pub edges: Vec<(String, String)>,
}

pub fn parse(input: &str) -> ParsedGraph {
    let mut graph = ParsedGraph::default();

    let paragraphs: Vec<&str> = input
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();

    for para in paragraphs {
        let lines: Vec<&str> = para.lines().collect();
        if lines.len() == 1 {
            if let Some((from, to)) = parse_edge(lines[0]) {
                graph.edges.push((from, to));
            } else {
                graph.nodes.insert(lines[0].trim().to_string(), String::new());
            }
        } else {
            let name = lines[0].trim().to_string();
            let body = lines[1..].join("\n").trim().to_string();
            graph.nodes.insert(name, body);
        }
    }

    graph
}

fn parse_edge(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.contains("->") {
        let parts: Vec<&str> = line.splitn(2, "->").collect();
        if parts.len() == 2 {
            let from = parts[0].trim();
            let to = parts[1].trim();
            if !from.is_empty() && !to.is_empty() {
                return Some((from.to_string(), to.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{parse, parse_edge};

    #[test]
    fn empty_input() {
        let g = parse("");
        assert!(g.nodes.is_empty());
        assert!(g.edges.is_empty());
    }

    #[test]
    fn single_node_no_body() {
        let g = parse("Foo");
        assert_eq!(g.nodes.len(), 1);
        assert_eq!(g.nodes.get("Foo"), Some(&String::new()));
        assert!(g.edges.is_empty());
    }

    #[test]
    fn single_node_with_body() {
        let g = parse("Foo\nSome body text");
        assert_eq!(g.nodes.len(), 1);
        assert_eq!(g.nodes.get("Foo"), Some(&"Some body text".to_string()));
    }

    #[test]
    fn multiline_body() {
        let g = parse("Foo\nFirst line\nSecond line");
        assert_eq!(g.nodes.get("Foo"), Some(&"First line\nSecond line".to_string()));
    }

    #[test]
    fn simple_edge() {
        assert_eq!(parse_edge("A -> B"), Some(("A".into(), "B".into())));
    }

    #[test]
    fn edge_with_spaces() {
        assert_eq!(parse_edge("  A   ->   B  "), Some(("A".into(), "B".into())));
    }

    #[test]
    fn edge_with_spaces_in_names() {
        assert_eq!(
            parse_edge("Node A -> Node B"),
            Some(("Node A".into(), "Node B".into()))
        );
    }

    #[test]
    fn not_an_edge() {
        assert_eq!(parse_edge("just a line"), None);
    }

    #[test]
    fn incomplete_edge_missing_target() {
        assert_eq!(parse_edge("A ->"), None);
    }

    #[test]
    fn incomplete_edge_missing_source() {
        assert_eq!(parse_edge("-> B"), None);
    }

    #[test]
    fn nodes_and_edges_mixed() {
        let input = "A\nBody A\n\nB\nBody B\n\nA -> B";
        let g = parse(input);
        assert_eq!(g.nodes.len(), 2);
        assert_eq!(g.edges.len(), 1);
        assert_eq!(g.edges[0], ("A".to_string(), "B".to_string()));
    }

    #[test]
    fn multiple_edges() {
        let input = "A\n\nB\n\nC\n\nA -> B\n\nB -> C";
        let g = parse(input);
        assert_eq!(g.edges.len(), 2);
    }

    #[test]
    fn multiple_edges_same_paragraph() {
        // Each paragraph is one line -> one edge per paragraph
        let input = "A -> B\n\nA -> C";
        let g = parse(input);
        assert_eq!(g.edges.len(), 2);
    }

    #[test]
    fn edge_references_unknown_nodes() {
        let input = "A -> B";
        let g = parse(input);
        assert!(g.nodes.is_empty());
        assert_eq!(g.edges.len(), 1);
    }

    #[test]
    fn node_with_arrow_in_body() {
        // Multi-line paragraph with arrow syntax in body is a node, not an edge
        let input = "Foo\nA -> B is mentioned here";
        let g = parse(input);
        assert_eq!(g.nodes.len(), 1);
        assert!(g.edges.is_empty());
    }

    #[test]
    fn node_name_with_arrow() {
        // Single line with arrow is parsed as edge
        let input = "A -> B";
        let g = parse(input);
        assert!(g.nodes.is_empty());
        assert_eq!(g.edges.len(), 1);
    }
}
