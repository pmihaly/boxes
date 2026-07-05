use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct NodeName(String);

impl NodeName {
    pub fn new(s: &str) -> Self {
        Self(s.trim().to_string())
    }
}

impl fmt::Display for NodeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl AsRef<str> for NodeName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeBody(String);

impl NodeBody {
    pub fn new(s: &str) -> Self {
        Self(s.trim().to_string())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for NodeBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl AsRef<str> for NodeBody {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EdgeLabel(String);

impl EdgeLabel {
    pub fn new(s: &str) -> Self {
        Self(s.trim().to_string())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for EdgeLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl AsRef<str> for EdgeLabel {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: NodeName,
    pub to: NodeName,
    pub label: EdgeLabel,
}

impl Edge {
    pub fn try_from_line(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        let parts = trimmed.splitn(2, "->").collect::<Vec<_>>();
        if parts.len() != 2 {
            return None;
        }
        let (from, rest) = (parts[0].trim(), parts[1].trim());
        if from.is_empty() || rest.is_empty() {
            return None;
        }
        let (to, label) = rest
            .find(':')
            .map(|cp| {
                let to_part = rest[..cp].trim();
                let label_part = rest[cp + 1..].trim();
                (to_part, EdgeLabel::new(label_part))
            })
            .filter(|(to_part, _)| !to_part.is_empty())
            .unwrap_or((rest, EdgeLabel::default()));
        Some(Self {
            from: NodeName::new(from),
            to: NodeName::new(to),
            label,
        })
    }
}

#[derive(Debug, Default)]
pub struct ParsedGraph {
    pub nodes: BTreeMap<NodeName, NodeBody>,
    pub edges: Vec<Edge>,
}

fn flush_node(
    graph: &mut ParsedGraph,
    name: Option<NodeName>,
    body_lines: &[String],
) {
    let Some(name) = name else { return };
    if name.as_ref().is_empty() {
        return;
    }
    let body = NodeBody::new(&body_lines.join("\n"));
    graph.nodes.insert(name, body);
}

pub fn parse(input: &str) -> ParsedGraph {
    let mut graph = ParsedGraph::default();
    let mut node_name: Option<NodeName> = None;
    let mut body_lines: Vec<String> = Vec::new();

    for line in input.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_node(&mut graph, node_name.take(), &body_lines);
            body_lines.clear();
            continue;
        }

        if node_name.is_none() && let Some(edge) = Edge::try_from_line(trimmed) {
            graph
                .nodes
                .entry(edge.from.clone())
                .or_insert_with(|| NodeBody::new(""));
            graph
                .nodes
                .entry(edge.to.clone())
                .or_insert_with(|| NodeBody::new(""));
            graph.edges.push(edge);
            continue;
        }

        if node_name.is_none() {
            node_name = Some(NodeName::new(trimmed));
        } else {
            body_lines.push(trimmed.to_string());
        }
    }

    flush_node(&mut graph, node_name, &body_lines);
    graph
}

#[cfg(test)]
mod tests {
    use super::{Edge, EdgeLabel, NodeBody, NodeName, parse};

    #[test]
    fn node_name_deref_and_display() {
        let n = NodeName::new("  Foo  ");
        assert_eq!(n.to_string(), "Foo");
        assert_eq!(n.as_ref(), "Foo");
    }

    #[test]
    fn node_body_empty_and_display() {
        let b = NodeBody::new("  hello world  ");
        assert_eq!(b.to_string(), "hello world");
        assert!(!b.is_empty());
        let empty = NodeBody::new("");
        assert!(empty.is_empty());
    }

    #[test]
    fn node_from_paragraph() {
        let lines: Vec<&str> = "MyNode\nSome body text".lines().collect();
        let name = lines
            .first()
            .map(|l| NodeName::new(l.trim()))
            .unwrap_or_else(|| NodeName::new(""));
        let body = NodeBody::new(&lines[1..].join("\n"));
        assert_eq!(name.to_string(), "MyNode");
        assert_eq!(body.to_string(), "Some body text");
    }

    #[test]
    fn edge_try_from_line() {
        assert_eq!(
            Edge::try_from_line("A -> B"),
            Some(Edge {
                from: NodeName::new("A"),
                to: NodeName::new("B"),
                label: EdgeLabel::default(),
            })
        );
        assert!(Edge::try_from_line("not an edge").is_none());
        assert!(Edge::try_from_line("A ->").is_none());
        assert!(Edge::try_from_line("-> B").is_none());
        assert_eq!(
            Edge::try_from_line("  Node X   ->   Node Y  "),
            Some(Edge {
                from: NodeName::new("Node X"),
                to: NodeName::new("Node Y"),
                label: EdgeLabel::default(),
            })
        );
        // Labeled edges
        assert_eq!(
            Edge::try_from_line("A -> B: hello"),
            Some(Edge {
                from: NodeName::new("A"),
                to: NodeName::new("B"),
                label: EdgeLabel::new("hello"),
            })
        );
        assert_eq!(
            Edge::try_from_line("X -> Y:  ok  "),
            Some(Edge {
                from: NodeName::new("X"),
                to: NodeName::new("Y"),
                label: EdgeLabel::new("ok"),
            })
        );
        // Colon with empty label treated as no label
        assert_eq!(
            Edge::try_from_line("A -> B:"),
            Some(Edge {
                from: NodeName::new("A"),
                to: NodeName::new("B"),
                label: EdgeLabel::default(),
            })
        );
    }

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
        assert!(g.edges.is_empty());
    }

    #[test]
    fn single_node_with_body() {
        let g = parse("Foo\nSome body text");
        assert_eq!(g.nodes.len(), 1);
        let body = g.nodes.get(&NodeName::new("Foo")).unwrap();
        assert_eq!(body.to_string(), "Some body text");
    }

    #[test]
    fn multiline_body() {
        let g = parse("Foo\nFirst line\nSecond line");
        let body = g.nodes.get(&NodeName::new("Foo")).unwrap();
        assert_eq!(body.to_string(), "First line\nSecond line");
    }

    #[test]
    fn nodes_and_edges_mixed() {
        let g = parse("A\nBody A\n\nB\nBody B\n\nA -> B\nB -> A");
        assert_eq!(g.nodes.len(), 2);
        assert_eq!(g.edges.len(), 2);
        assert_eq!(g.edges[0].from, NodeName::new("A"));
        assert_eq!(g.edges[0].to, NodeName::new("B"));
    }

    #[test]
    fn multiple_edges() {
        let g = parse("A\n\nB\n\nC\n\nA -> B\nB -> C");
        assert_eq!(g.edges.len(), 2);
    }

    #[test]
    fn edge_creates_missing_nodes() {
        let g = parse("A -> B");
        assert_eq!(g.nodes.len(), 2);
        assert!(g.nodes.get(&NodeName::new("A")).unwrap().is_empty());
        assert!(g.nodes.get(&NodeName::new("B")).unwrap().is_empty());
        assert_eq!(g.edges.len(), 1);
    }

    #[test]
    fn node_with_arrow_in_body() {
        let g = parse("Foo\nA -> B is mentioned here");
        assert_eq!(g.nodes.len(), 1);
        assert!(g.edges.is_empty());
    }
}
