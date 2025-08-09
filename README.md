# graphloom

A Rust library for decoding and evaluating dataflow graphs stored in the `.glb` binary format.

## Overview

graphloom processes directed acyclic graphs where nodes represent compute operations and edges carry typed data buffers between them. The engine supports:

- Multi-stage pipeline evaluation with topological scheduling
- Node-level caching and incremental re-evaluation
- Typed edge transfers, merges, and rerouting
- Arithmetic, string, and buffer transform operations
- Bind/invoke dispatch for parametric node templates
- Arena-based allocation for batch workloads

## Usage

```rust
use graphloom;

fn main() {
    let data = std::fs::read("graph.glb").unwrap();
    let result = graphloom::process(&data).unwrap();
    for (id, sink) in result.sinks() {
        println!("sink {}: {} bytes", id, sink.data.len());
    }
}
```

## Building

```
cargo build
cargo test
```

## Format

Input files use the `.glb` binary container format. See `examples/gen_seeds.rs` for programmatic construction of test graphs, or `examples/process_file.rs` for a minimal CLI runner.

## License

MIT
