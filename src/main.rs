mod graph;
mod parse;
mod wrap;

use std::fs;
use std::io::{self, Read};

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "boxes", about = "Render a text description of a graph as ASCII art")]
struct Cli {
    /// Input file path (reads from stdin if not provided)
    input: Option<String>,
}

fn read_input(input: Option<String>) -> Result<String, String> {
    match input {
        Some(path) => fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {}", path, e)),
        None => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("cannot read stdin: {}", e))?;
            Ok(buf)
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string()))
        .init();

    let cli = Cli::parse();

    let input = match read_input(cli.input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let parsed = parse::parse(&input);

    match graph::compute_layout(&parsed) {
        Ok(layout) => {
            let rendered = graph::render(&layout);
            println!("{}", rendered);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}
