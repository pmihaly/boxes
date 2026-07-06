mod graph;
mod parse;
mod wrap;

use std::fs;
use std::io::{self, IsTerminal, Read};

use clap::{CommandFactory, Parser};
use graph::{SequenceStrategy, TopoStrategy};

#[derive(Parser, Debug)]
#[command(
    name = "boxes",
    about = "Render a text description of a graph as ASCII art"
)]
struct Cli {
    #[arg(help = "Input file path. Reads from stdin if omitted.")]
    input: Option<String>,
    #[arg(long)]
    sequence: bool,
}

fn read_input(input: Option<String>) -> Result<String, String> {
    if let Some(path) = input {
        return fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {}", path, e));
    }
    let mut buf = String::new();
    io::stdin()
        .read_to_string(&mut buf)
        .map_err(|e| format!("cannot read stdin: {}", e))?;
    Ok(buf)
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string()))
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    if cli.input.is_none() && io::stdin().is_terminal() {
        let mut parser = Cli::command();
        eprintln!("{}", parser.render_help());
        std::process::exit(1);
    }

    let input = read_input(cli.input).unwrap_or_else(|e| {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    });

    let parsed = parse::parse(&input);
    if parsed.nodes.is_empty() && parsed.edges.is_empty() {
        let mut parser = Cli::command();
        eprintln!("{}", parser.render_help());
        std::process::exit(1);
    }

    let layout = if cli.sequence {
        graph::compute_layout(&parsed, &SequenceStrategy).unwrap_or_else(|e| {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        })
    } else {
        match graph::compute_layout(&parsed, &TopoStrategy) {
            Ok(layout) => layout,
            Err(ref e) if e.contains("cycle") => {
                eprintln!("Warning: cycle detected, falling back to sequence mode");
                tracing::warn!("cycle detected, falling back to sequence mode");
                graph::compute_layout(&parsed, &SequenceStrategy).unwrap_or_else(|e| {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                })
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    };

    let rendered = graph::render(&layout);
    println!("{}", rendered);
}
