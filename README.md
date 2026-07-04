# boxes

CLI tool that reads a text file describing nodes and edges, then renders an ASCII art graph.

## Usage

```bash
cargo run -- input.txt
```

## Input Format

Paragraphs separated by blank lines are nodes. Single-line paragraphs matching `A -> B` are edges.

```
Node A
Description of node A.

Node B
Description of node B.

Node A -> Node B
```

## Development

- `nix develop` — enter the dev shell
- `cargo run` — run the binary
- `cargo test` — run tests
- `cargo fmt` — format code
