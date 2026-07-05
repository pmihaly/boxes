# boxes

CLI tool that reads a text file describing nodes and edges, then renders an ASCII art graph.

## What it does

Takes a text file input, parses it, and produces an ASCII graph:

1. **Parse input** — reads paragraphs (name + body text) as nodes, and `a -> b` lines as edges.
2. **Word wrap** — wraps each node's body text to a target width.
3. **Draw boxes** — renders ASCII box borders around each wrapped node.
4. **Topo sort** — topologically sorts nodes so edges flow top-to-bottom.
5. **Render graph** — lays out boxes on a 2D grid and draws ASCII arrows between them.

## Input format

```
Node name
Body text that may span multiple lines.

Another node
More body text.

Node name -> Another node
```

Paragraphs with a single line matching `A -> B` are edges. Everything else is a node.

## Dev environment

- `nix develop` to enter the dev shell (or `direnv allow` then re-enter the directory).
- The dev shell provides `cargo` and `rustc`, and installs pre-commit hooks.

## Commands

- `cargo run` — run the binary.
- `cargo test` — run unit tests (inline in `src/wrap.rs`).
- `cargo clippy` — lint.
- `nix fmt` — format all files (nixfmt + rustfmt via treefmt).
- `cargo fmt` — format Rust files only.

## Logging

- `tracing` is the logging framework.
- Set `RUST_LOG=debug` (or `info`, `warn`, `error`) to control log verbosity. Defaults to `info`.

## Structure

- `src/main.rs` — entrypoint, initializes tracing subscriber, parses CLI args.
- `src/parse.rs` — parses input text into nodes and edges.
- `src/wrap.rs` — `word_wrap` function + inline unit tests.
- `src/graph.rs` — graph layout, box drawing, ASCII rendering.

