# Benchmark Tools

This is a Rust-based tool for automating benchmarks and generating charts for the various web frameworks in this repository.

## Features

- Automated benchmarking of all web frameworks
- Runs every framework in a container from `compose.bench.yaml` with its own cpuset and memory cap; wrk runs in its own container on the same network
- Memory usage monitoring: while each benchmark runs, the container's cgroup working set (memory.current - inactive_file) is sampled every 500ms and the median is recorded in `memory_mb`
- CPU usage monitoring: the container's CPU time is sampled every 500ms; the median usage, as a percentage of one CPU core (can exceed 100% on multi-core), is recorded in `cpu_percent`
- QPS, memory and CPU bar chart generation from benchmark results
- Support for running benchmarks on individual frameworks
- JSON result export

## Commands

### `create-chart`
Creates a QPS chart, a memory chart and a CPU chart from existing benchmark results:

```bash
cargo run -- create-chart -f ben-results.json -o my-chart.png --memory-output my-memory-chart.png --cpu-output my-cpu-chart.png
```

### `create-default`
Creates a default benchmark results file:

```bash
cargo run -- create-default -o ben-results.json
```

### `run-benchmarks`
Automatically runs benchmarks for all frameworks and generates the QPS, memory and CPU charts:

```bash
cargo run -- run-benchmarks -o results.json --chart-output chart.png --memory-chart-output memory.png --cpu-chart-output cpu.png --port 8080
```

### `run-benchmark`
Runs a benchmark for a specific framework:

```bash
cargo run -- run-benchmark -f gin --port 8080
```

## Dependencies

This tool requires:
- Rust (1.92.0 or higher)
- Docker with the compose plugin
- The benchmark images built from the repository root: `docker compose -f compose.bench.yaml build`