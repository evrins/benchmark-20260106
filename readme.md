# Benchmark 2026 0106

## requirement
    docker with the compose plugin (Linux host: cpuset, cgroup v2 metrics, host port binding)
    mise tool to run recipes in mise.toml
    rust toolchain to build the benchmark tools (tools/)

All framework runtimes (rust, go, nodejs, python, bun, java, wrk) run inside containers defined in `compose.bench.yaml`.

## steps to run test
    1. run `mise build-all` to build every framework image (`docker compose -f compose.bench.yaml build`)
    2. run `mise run-XXX` to run one http server container (`docker compose up XXX`), or `mise run-benchmark` with `FRAMEWORK=XXX` to drive it with wrk
    3. run `cd tools && cargo run -r -- run-benchmark -f XXX` to run the automated single-framework benchmark

## resource limits (compose.bench.yaml)
    BENCH_SERVER_CPUSET  CPUs for the server container   (default 0-3)
    BENCH_WRK_CPUSET     CPUs for the wrk container      (default 4,5)
    BENCH_WORKERS        worker count inside the server  (default 4)
    BENCH_MEM_LIMIT      memory cap for the server       (default 2g)
    BENCH_PORT           host port for readiness probes  (default 8080)

The defaults target a 6-physical-core / 12-thread host (i7-8700): the server gets four
physical cores and wrk the other two; hyper-thread siblings stay idle. Override the
variables to fit another machine and keep `BENCH_WORKERS` in sync with `BENCH_SERVER_CPUSET`.

Each service publishes its port on 127.0.0.1:${BENCH_PORT} for readiness probes only; wrk runs
in its own container on the compose network and connects to the service by name, so no
docker-proxy/NAT sits on the measured path.

Memory and CPU are sampled from the container's cgroup v2 files (Linux host) or
`docker stats` (Docker Desktop): memory is the cgroup working set (memory.current - inactive_file)
and CPU is the percent of one core.

## run all benchmark and gen result chart image
    1. run `mise build-all` to build every framework image
    2. run `cd tools && cargo run -r -- run-benchmarks --port 9000` to generate results.png (QPS), memory.png (median memory usage of each framework) and cpu.png (median CPU usage of each framework)

## Result

### Macos

### test platform info

    OS: macOS 15.7.3 24G419 arm64
    Kernel: 24.6.0
    CPU: Apple M2 Pro
    Memory: 32GiB

### software versions

    Rust 1.92.0 (344c4567c 2025-10-21)
    go version go1.25.5 darwin/arm64
    Python 3.13.3
    Nodejs v22.21.1
    Bun 1.3.5
    openjdk 25.0.1 2025-10-21
    OpenJDK Runtime Environment Homebrew (build 25.0.1)
    OpenJDK 64-Bit Server VM Homebrew (build 25.0.1, mixed mode, sharing)

![result](macos.png)

### Linux

### test platform info

    OS: Debian GNU/Linux 13 (trixie) x86_64
    Kernel: 6.12.118+deb13-amd64
    CPU: Intel(R) Core(TM) i7-8700 CPU @ 3.20GHz (6 cores / 12 threads)
    Memory: 32GiB

### software versions

    Rust 1.100.1 (20ddd0171 2026-11-25)
    go version go1.27.5 linux/amd64
    Python 3.14.11
    Nodejs v26.15.1
    Bun 1.5.0
    openjdk version "25.0.5.1" 2026-11-17 LTS (eclipse-temurin:25-jre, spring-boot and quarkus)
    wrk 4.1.0

### results

Server container limited to cpuset 0-3, wrk to cpuset 4,5, 4 workers, 2g memory cap;
wrk runs 8 threads with 200 connections for 30s. Values are medians sampled every 500ms
from the container cgroup v2. CPU is the percent of one core (4-core server cpuset caps
it near 400%).

| Framework | QPS | Memory (MiB) | CPU (%) |
| --- | ---: | ---: | ---: |
| gin | 123937.14 | 21.9 | 386.4 |
| echo | 125054.31 | 16.2 | 387.2 |
| fiber | 170758.61 | 18.9 | 331.8 |
| std | 127173.02 | 19.9 | 386.0 |
| actix-web | 184902.40 | 5.9 | 308.6 |
| axum | 184290.25 | 5.9 | 347.0 |
| spring-boot | 83522.56 | 326.7 | 356.7 |
| spring-boot-virtualthreads | 91213.24 | 278.1 | 369.9 |
| quarkus | 162092.61 | 284.1 | 392.7 |
| express | 76045.85 | 260.7 | 399.8 |
| fastify | 128762.13 | 230.9 | 399.8 |
| fastapi | 27493.36 | 158.6 | 399.8 |
| bun | 191773.06 | 11.9 | 240.9 |

![result](linux.png)
![memory](linux-memory.png)
![cpu](linux-cpu.png)

## Automated Benchmarking

We've added Rust-based automation tools to run benchmarks and generate charts automatically:

- Build the images first: `docker compose -f compose.bench.yaml build`
- Navigate to the `tools/` directory
- Use `cargo run -- run-benchmarks` to run all benchmarks automatically
- Use `cargo run -- run-benchmark -f <framework>` to benchmark a specific framework
- Results are saved to JSON files and charts are automatically generated
