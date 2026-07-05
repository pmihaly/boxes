use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

// ── NodeName ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct NodeName(String);

impl NodeName {
    pub fn new(s: &str) -> Self {
        Self(s.trim().to_string())
    }
}

impl PartialEq<&str> for NodeName {
    fn eq(&self, other: &&str) -> bool {
        self.0.as_str() == *other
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

impl Deref for NodeName {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<&str> for NodeName {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

// ── NodeBody ──────────────────────────────────────────────────────────────────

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

impl Deref for NodeBody {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<&str> for NodeBody {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

// ── Node ──────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub name: NodeName,
    pub body: NodeBody,
}

impl Node {
    pub fn from_paragraph(para: &str) -> Self {
        let lines: Vec<&str> = para.lines().collect();
        let name = lines.first().map(|l| NodeName::new(l.trim())).unwrap_or_else(|| NodeName::new(""));
        let body = NodeBody::new(&lines[1..].join("\n"));
        Self { name, body }
    }
}

// ── Edge ──────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: NodeName,
    pub to: NodeName,
}

impl Edge {
    pub fn try_from_line(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        trimmed
            .contains("->")
            .then_some(trimmed)
            .map(|s| s.splitn(2, "->").collect::<Vec<_>>())
            .filter(|parts| parts.len() == 2)
            .map(|parts| (parts[0].trim(), parts[1].trim()))
            .filter(|(from, to)| !from.is_empty() && !to.is_empty())
            .map(|(from, to)| Self { from: NodeName::new(from), to: NodeName::new(to) })
    }
}

// ── ParsedGraph ───────────────────────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct ParsedGraph {
    pub nodes: BTreeMap<NodeName, NodeBody>,
    pub edges: Vec<Edge>,
}

pub fn parse(input: &str) -> ParsedGraph {
    input
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .fold(ParsedGraph::default(), |mut graph, para| {
            if let Some(edge) = Edge::try_from_line(para.lines().next().unwrap_or("")) {
                graph.edges.push(edge);
                return graph;
            }
            let node = Node::from_paragraph(para);
            graph.nodes.insert(node.name, node.body);
            graph
        })
}

#[cfg(test)]
mod tests {
    use super::{Edge, Node, NodeBody, NodeName, parse};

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
        let n = Node::from_paragraph("MyNode\nSome body text");
        assert_eq!(n.name.to_string(), "MyNode");
        assert_eq!(n.body.to_string(), "Some body text");
    }

    #[test]
    fn edge_try_from_line() {
        assert_eq!(
            Edge::try_from_line("A -> B"),
            Some(Edge { from: NodeName::new("A"), to: NodeName::new("B") })
        );
        assert!(Edge::try_from_line("not an edge").is_none());
        assert!(Edge::try_from_line("A ->").is_none());
        assert!(Edge::try_from_line("-> B").is_none());
        assert_eq!(
            Edge::try_from_line("  Node X   ->   Node Y  "),
            Some(Edge { from: NodeName::new("Node X"), to: NodeName::new("Node Y") })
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
        let g = parse("A\nBody A\n\nB\nBody B\n\nA -> B");
        assert_eq!(g.nodes.len(), 2);
        assert_eq!(g.edges.len(), 1);
        assert_eq!(g.edges[0].from, NodeName::new("A"));
        assert_eq!(g.edges[0].to, NodeName::new("B"));
    }

    #[test]
    fn multiple_edges() {
        let g = parse("A\n\nB\n\nC\n\nA -> B\n\nB -> C");
        assert_eq!(g.edges.len(), 2);
    }

    #[test]
    fn edge_references_unknown_nodes() {
        let g = parse("A -> B");
        assert!(g.nodes.is_empty());
        assert_eq!(g.edges.len(), 1);
    }

    #[test]
    fn node_with_arrow_in_body() {
        let g = parse("Foo\nA -> B is mentioned here");
        assert_eq!(g.nodes.len(), 1);
        assert!(g.edges.is_empty());
    }
}
