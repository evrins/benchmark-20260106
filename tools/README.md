# Benchmark Tools

This is a Rust-based tool for automating benchmarks and generating charts for the various web frameworks in this repository.

## Features

- Automated benchmarking of all web frameworks
- Memory usage monitoring: while each benchmark runs, the resident set size of the framework's whole process group is sampled every 500ms and the median is recorded in `memory_mb`
- QPS and memory bar chart generation from benchmark results
- Support for running benchmarks on individual frameworks
- JSON result export

## Commands

### `create-chart`
Creates a QPS chart and a memory chart from existing benchmark results:

```bash
cargo run -- create-chart -f ben-results.json -o my-chart.png --memory-output my-memory-chart.png
```

### `create-default`
Creates a default benchmark results file:

```bash
cargo run -- create-default -o ben-results.json
```

### `run-benchmarks`
Automatically runs benchmarks for all frameworks and generates the QPS and memory charts:

```bash
cargo run -- run-benchmarks -o results.json --chart-output chart.png --memory-chart-output memory.png --port 8080
```

### `run-benchmark`
Runs a benchmark for a specific framework:

```bash
cargo run -- run-benchmark -f gin --port 8080
```

## Dependencies

This tool requires:
- Rust (1.92.0 or higher)
- The `mise` command runner
- `wrk` for HTTP benchmarking
- All the framework-specific dependencies mentioned in the main README