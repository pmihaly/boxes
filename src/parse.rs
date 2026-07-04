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
