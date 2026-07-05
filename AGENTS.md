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

## Todos

### Compilation fixes
- [x] Fix `col_offset` deref bugs in `assign_positions` — `&mut usize` used where `usize` expected (`graph.rs:127`, `graph.rs:132`)
- [x] Fix `word_wrap` return type mismatch — returns `String`, needs `.lines().collect::<Vec<_>>()` (`graph.rs:156`)
- [x] Fix `min_row`/`max_row` — `usize` cannot be dereferenced (`graph.rs:207-208`)
- [x] Fix `line.ends(' ')` — should be `line.ends_with(' ')` (`graph.rs:394`)
- [x] Remove unused `BTreeSet` import and unused `mut` on `x` in `draw_edge`
- [x] Fix `mut col_offset` warning in `assign_positions`

### Cleanup
- [x] Uncomment and fix tests in `wrap.rs` (6 commented-out tests)
- [x] Replace stale README.md (currently describes "Binabook" orderbook project)
- [x] Remove stale `results/` directory (leftover from old project)

### Testing
- [x] Add integration tests — end-to-end tests that pipe sample input through the binary and check output
- [x] Create sample input files under `tests/data/` for integration tests

### Polish
- [x] Verify output is correct with a sample graph (at least 3 nodes, 2 edges)
- [x] Verify edge cases: single node, no edges, cycle detection error message
