use crate::entity::{BenResult, default_results};
use charts_rs::{BarChart, Color, THEME_ANT, measure_text_width_family, svg_to_png};
use clap::{Parser, Subcommand};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

mod entity;

#[derive(Parser)]
#[command(name = "tools")]
#[command(about = "A benchmarking tool", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a chart from benchmark results
    #[command(arg_required_else_help = true)]
    CreateChart {
        /// Path to the JSON file containing benchmark results
        #[arg(short, long)]
        file: String,
        /// Output file for the QPS chart
        #[arg(short, long, default_value = "results.png")]
        output: String,
        /// Output file for the memory chart
        #[arg(long, default_value = "memory.png")]
        memory_output: String,
        /// Output file for the CPU chart
        #[arg(long, default_value = "cpu.png")]
        cpu_output: String,
    },

    /// Create default benchmark results file
    CreateDefault {
        /// Output file path (default: ben-results.json)
        #[arg(short, long, default_value = "ben-results.json")]
        output: String,
    },

    /// Run all benchmarks automatically and generate chart
    RunBenchmarks {
        /// Output file for benchmark results (default: ben-results.json)
        #[arg(short, long, default_value = "ben-results.json")]
        output: String,
        /// Output file for the QPS chart (default: results.png)
        #[arg(long, default_value = "results.png")]
        chart_output: String,
        /// Output file for the memory chart (default: memory.png)
        #[arg(long, default_value = "memory.png")]
        memory_chart_output: String,
        /// Output file for the CPU chart (default: cpu.png)
        #[arg(long, default_value = "cpu.png")]
        cpu_chart_output: String,
        /// Host port the server container is published on (default: 8080)
        #[arg(long, default_value = "8080")]
        port: u16,
    },

    /// Run benchmark for a specific framework
    RunBenchmark {
        /// Framework to benchmark (e.g., gin, echo, actix-web, etc.)
        #[arg(short, long)]
        framework: String,
        /// Host port the server container is published on (default: 8080)
        #[arg(long, default_value = "8080")]
        port: u16,
    },
}

fn main() {
    if let Err(e) = run(Cli::parse().command) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(command: Commands) -> Result<(), String> {
    match command {
        Commands::CreateChart {
            file,
            output,
            memory_output,
            cpu_output,
        } => {
            create_chart(&file, &output)?;
            println!("Chart created successfully from {file} to {output}");
            create_memory_chart(&file, &memory_output)?;
            println!("Memory chart created successfully from {file} to {memory_output}");
            create_cpu_chart(&file, &cpu_output)?;
            println!("CPU chart created successfully from {file} to {cpu_output}");
        }
        Commands::CreateDefault { output } => {
            create_default_ben_result(&output)?;
            println!("Default benchmark results created successfully at {output}");
        }
        Commands::RunBenchmarks {
            output,
            chart_output,
            memory_chart_output,
            cpu_chart_output,
            port,
        } => run_all_benchmarks(
            &output,
            &chart_output,
            &memory_chart_output,
            &cpu_chart_output,
            port,
        )?,
        Commands::RunBenchmark { framework, port } => run_single_benchmark(&framework, port)?,
    }
    Ok(())
}

fn create_chart<T: AsRef<Path>>(fp: T, output: T) -> Result<(), String> {
    create_bar_chart(fp, output, "QPS", |it| it.qps)
}

fn create_memory_chart<T: AsRef<Path>>(fp: T, output: T) -> Result<(), String> {
    create_bar_chart(fp, output, "Memory (MB)", |it| it.memory_mb)
}

fn create_cpu_chart<T: AsRef<Path>>(fp: T, output: T) -> Result<(), String> {
    create_bar_chart(fp, output, "CPU (%)", |it| it.cpu_percent)
}

fn create_bar_chart<T: AsRef<Path>>(
    fp: T,
    output: T,
    legend: &str,
    value: fn(&BenResult) -> f32,
) -> Result<(), String> {
    let path = fp.as_ref();
    let content =
        fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut rs: Vec<BenResult> = serde_json::from_str(&content)
        .map_err(|e| format!("failed to parse {}: {e}", path.display()))?;

    rs.sort_by(|a, b| a.lang.cmp(&b.lang).then(a.framework.cmp(&b.framework)));

    let mut bar_chart = BarChart::new_with_theme(
        vec![(legend, rs.iter().map(value).collect()).into()],
        rs.iter().map(|it| it.framework.clone()).collect(),
        THEME_ANT,
    );

    let mut langs: Vec<String> = rs.iter().map(|it| it.lang.clone()).collect();
    langs.sort();
    langs.dedup();

    let lang_map: HashMap<String, usize> = langs
        .iter()
        .enumerate()
        .map(|(i, v)| (v.to_owned(), i))
        .collect();

    let colors: Vec<Option<Color>> = rs
        .iter()
        .map(|it| color_by_lang(&it.lang, &lang_map))
        .collect();

    bar_chart.width = 1000.0;
    bar_chart.series_list[0].colors = Some(colors);
    bar_chart.series_list[0].label_show = true;
    fit_x_axis_labels(&mut bar_chart, &rs);
    // Leave room below the legend so value labels on the tallest bars do not
    // collide with it.
    bar_chart.legend_margin = Some(charts_rs::Box {
        bottom: bar_chart.series_label_font_size + 10.0,
        ..Default::default()
    });

    let svg = bar_chart
        .svg()
        .map_err(|e| format!("failed to render {legend} chart: {e}"))?;
    let png =
        svg_to_png(&svg).map_err(|e| format!("failed to encode {legend} chart as PNG: {e}"))?;

    let out = output.as_ref();
    fs::write(out, png).map_err(|e| format!("failed to write {}: {e}", out.display()))
}

/// Rotates the x-axis labels and reserves enough height for them so long
/// framework names do not overlap each other.
fn fit_x_axis_labels(bar_chart: &mut BarChart, rs: &[BenResult]) {
    let max_label_width = rs
        .iter()
        .filter_map(|it| {
            measure_text_width_family(
                &bar_chart.font_family,
                bar_chart.x_axis_font_size,
                &it.framework,
            )
            .ok()
        })
        .map(|b| b.width())
        .fold(0.0_f32, f32::max);

    // 45 degrees, in radians.
    let rotate = std::f32::consts::FRAC_PI_4;
    bar_chart.x_axis_name_rotate = rotate;

    // Rotated labels hang below the axis by up to width * sin(rotate) plus
    // the text height and gap. Grow the axis area and chart height instead of
    // squeezing the plot area.
    let label_extent = max_label_width * rotate.sin()
        + bar_chart.x_axis_font_size
        + bar_chart.x_axis_name_gap
        + 8.0;
    if label_extent > bar_chart.x_axis_height {
        bar_chart.height += label_extent - bar_chart.x_axis_height;
        bar_chart.x_axis_height = label_extent;
    }
}

fn create_default_ben_result(output: &str) -> Result<(), String> {
    let default_ben_result = default_results();
    let content = serde_json::to_string_pretty(&default_ben_result)
        .map_err(|e| format!("failed to serialize default results: {e}"))?;
    fs::write(output, content).map_err(|e| format!("failed to write {output}: {e}"))
}

fn color_by_lang(lang: &str, lang_map: &HashMap<String, usize>) -> Option<Color> {
    let i = lang_map.get(lang)?;

    // Spread the palette over 0.0..=1.0 so the last language reaches the end.
    let denominator = lang_map.len().saturating_sub(1).max(1);
    let c = colorous::COOL.eval_rational(*i, denominator);

    Some(c.as_tuple().into())
}

use crossbeam_channel as channel;
use regex::Regex;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

/// Compose file defining the benchmark containers, at the repository root.
const COMPOSE_FILE: &str = "compose.bench.yaml";
/// Compose service that runs the load generator.
const WRK_SERVICE: &str = "wrk";
/// Port every framework listens on inside its container.
const CONTAINER_PORT: u16 = 8080;
/// Window from container start until the benchmark begins: includes waiting for
/// the port to listen, then idle time so every framework gets the same warmup.
const FRAMEWORK_WARMUP: Duration = Duration::from_secs(60);
/// Time to let the machine settle between two benchmarks.
const POST_BENCHMARK_COOLDOWN: Duration = Duration::from_secs(120);
/// wrk load duration, matching the `mise run-benchmark` task.
const WRK_DURATION_SECS: u64 = 30;
/// wrk thread count, matching the `mise run-benchmark` task.
const WRK_THREADS: u8 = 8;
/// wrk connection count, matching the `mise run-benchmark` task.
const WRK_CONNECTIONS: u16 = 200;
/// Interval between memory and CPU samples of the benchmark container.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
/// Interval between readiness probes of the framework port.
const READY_RETRY_INTERVAL: Duration = Duration::from_millis(100);
/// Lines of container output kept for error reporting.
const LOG_TAIL_LINES: &str = "50";

fn run_all_benchmarks(
    output: &str,
    chart_output: &str,
    memory_chart_output: &str,
    cpu_chart_output: &str,
    port: u16,
) -> Result<(), String> {
    let frameworks = [
        "gin",
        "echo",
        "fiber",
        "std",
        "actix-web",
        "axum",
        "spring-boot",
        "spring-boot-virtualthreads",
        "quarkus",
        "express",
        "fastify",
        "fastapi",
        "bun",
    ];

    let mut results = Vec::new();
    let mut failed = Vec::new();

    for (i, framework) in frameworks.iter().enumerate() {
        println!("Running benchmark for {framework}...");
        match run_benchmark_for_framework(framework, port) {
            Ok(result) => {
                println!(
                    "Completed benchmark for {framework}: {} QPS, {:.1}% CPU",
                    result.qps, result.cpu_percent
                );
                results.push(result);
            }
            Err(e) => {
                eprintln!("Failed to benchmark {framework}: {e}");
                failed.push(*framework);
            }
        }

        // Let the machine settle between benchmarks, not after the last one.
        if i + 1 < frameworks.len() {
            thread::sleep(POST_BENCHMARK_COOLDOWN);
        }
    }

    let content = serde_json::to_string_pretty(&results)
        .map_err(|e| format!("failed to serialize benchmark results: {e}"))?;
    fs::write(output, content).map_err(|e| format!("failed to write {output}: {e}"))?;
    println!("Benchmark results saved to {output}");

    create_chart(output, chart_output)?;
    println!("Chart generated at {chart_output}");
    create_memory_chart(output, memory_chart_output)?;
    println!("Memory chart generated at {memory_chart_output}");
    create_cpu_chart(output, cpu_chart_output)?;
    println!("CPU chart generated at {cpu_chart_output}");

    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("benchmarks failed for: {}", failed.join(", ")))
    }
}

fn run_single_benchmark(framework: &str, port: u16) -> Result<(), String> {
    println!("Running benchmark for {framework}...");

    let result = run_benchmark_for_framework(framework, port)?;
    println!(
        "Benchmark result for {framework}: {} QPS, {:.1}% CPU",
        result.qps, result.cpu_percent
    );

    let content = serde_json::to_string_pretty(&vec![result])
        .map_err(|e| format!("failed to serialize benchmark result: {e}"))?;
    fs::write("single-benchmark-result.json", content)
        .map_err(|e| format!("failed to write single-benchmark-result.json: {e}"))?;
    println!("Single benchmark result saved to single-benchmark-result.json");
    Ok(())
}

fn run_benchmark_for_framework(framework: &str, port: u16) -> Result<BenResult, String> {
    // Refuse to publish on a port someone else already serves.
    ensure_port_free(port)?;

    let compose_file = find_compose_file()?;
    let container_id = start_container(&compose_file, framework, port)?;

    // Wait for the port, fail fast when the container dies, then idle out the
    // rest of the warmup window so the benchmark starts at the same age every time.
    let deadline = Instant::now() + FRAMEWORK_WARMUP;
    if let Err(e) = wait_until_ready(port, &container_id, deadline) {
        let logs = container_logs(&compose_file, framework, port);
        stop_container(&compose_file, framework, port);
        return Err(format!("{e}{logs}"));
    }

    // Sample memory and CPU from benchmark start until the stop signal, so the
    // samples cover the loaded period only.
    let (stop_tx, stop_rx) = channel::unbounded();
    let sampler_id = container_id.clone();
    let sampler = thread::spawn(move || sample_container(sampler_id, stop_rx));

    let benchmark_result = run_wrk_benchmark(&compose_file, framework, port);

    let _ = stop_tx.send(());
    stop_container(&compose_file, framework, port);
    let mut samples = sampler.join().unwrap_or_default();

    let mut result = benchmark_result?;
    if samples.memory_kb.is_empty() {
        eprintln!("Warning: no memory samples collected for {framework}");
    }
    if samples.cpu_percent.is_empty() {
        eprintln!("Warning: no CPU samples collected for {framework}");
    }
    let median_kb = median(&mut samples.memory_kb);
    result.memory_mb = (((median_kb / 1024.0) * 10.0).round() / 10.0) as f32;
    let median_cpu = median_f64(&mut samples.cpu_percent);
    result.cpu_percent = ((median_cpu * 10.0).round() / 10.0) as f32;
    println!(
        "{}: median memory {:.1} MiB ({} samples), median CPU {:.1}% ({} samples)",
        framework,
        result.memory_mb,
        samples.memory_kb.len(),
        result.cpu_percent,
        samples.cpu_percent.len()
    );
    Ok(result)
}

/// Finds `compose.bench.yaml` in the current directory or any parent.
fn find_compose_file() -> Result<PathBuf, String> {
    let mut dir = std::env::current_dir().map_err(|e| format!("failed to read cwd: {e}"))?;
    loop {
        let candidate = dir.join(COMPOSE_FILE);
        if candidate.is_file() {
            return Ok(candidate);
        }
        if !dir.pop() {
            return Err(format!(
                "could not find {COMPOSE_FILE} in the current directory or its parents"
            ));
        }
    }
}

/// `docker compose -f <file> ...` with the host port the tool publishes on.
fn compose_command(compose_file: &Path, port: u16) -> Command {
    let mut cmd = Command::new("docker");
    cmd.arg("compose").arg("-f").arg(compose_file);
    cmd.env("BENCH_PORT", port.to_string());
    cmd
}

fn start_container(compose_file: &Path, framework: &str, port: u16) -> Result<String, String> {
    let output = compose_command(compose_file, port)
        .args(["up", "-d", "--build", framework])
        .output()
        .map_err(|e| format!("failed to run docker compose: {e}"))?;
    if !output.status.success() {
        let _ = compose_command(compose_file, port)
            .args(["rm", "-sf", framework])
            .output();
        return Err(format!(
            "docker compose up {framework} failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let ps = compose_command(compose_file, port)
        .args(["ps", "-q", framework])
        .output()
        .map_err(|e| format!("failed to query the {framework} container: {e}"))?;
    let container_id = String::from_utf8_lossy(&ps.stdout).trim().to_string();
    if container_id.is_empty() {
        let logs = container_logs(compose_file, framework, port);
        let _ = compose_command(compose_file, port)
            .args(["rm", "-sf", framework])
            .output();
        return Err(format!("no container started for {framework}{logs}"));
    }
    Ok(container_id)
}

fn stop_container(compose_file: &Path, framework: &str, port: u16) {
    let _ = compose_command(compose_file, port)
        .args(["rm", "-sf", framework])
        .output();
}

/// Output tail of the container, for error messages.
fn container_logs(compose_file: &Path, framework: &str, port: u16) -> String {
    let Ok(output) = compose_command(compose_file, port)
        .args(["logs", "--no-color", "--tail", LOG_TAIL_LINES, framework])
        .output()
    else {
        return String::new();
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if text.trim().is_empty() {
        String::new()
    } else {
        format!("\n--- container output (tail) ---\n{text}")
    }
}

fn ensure_port_free(port: u16) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    match TcpStream::connect_timeout(&addr, Duration::from_millis(500)) {
        Ok(_) => Err(format!(
            "port {port} is already in use; stop the process listening on it first"
        )),
        Err(_) => Ok(()),
    }
}

/// Waits until the framework accepts TCP connections on `port`, then idles until
/// `deadline`. Fails fast when the container exits or never starts listening.
fn wait_until_ready(port: u16, container_id: &str, deadline: Instant) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut last_liveness_check = Instant::now();
    loop {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            break;
        }
        if last_liveness_check.elapsed() >= Duration::from_secs(1) {
            last_liveness_check = Instant::now();
            if container_running(container_id) == Some(false) {
                return Err(format!("container exited before listening on port {port}"));
            }
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "server did not listen on port {port} within {}s",
                FRAMEWORK_WARMUP.as_secs()
            ));
        }
        thread::sleep(READY_RETRY_INTERVAL);
    }

    thread::sleep(deadline.saturating_duration_since(Instant::now()));
    Ok(())
}

/// `Some(true)` while the container is running, `None` when it is gone.
fn container_running(container_id: &str) -> Option<bool> {
    let output = Command::new("docker")
        .args(["inspect", "-f", "{{.State.Running}}", container_id])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    match String::from_utf8_lossy(&output.stdout).trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[derive(Default)]
struct ContainerSamples {
    memory_kb: Vec<u64>,
    cpu_percent: Vec<f64>,
}

/// Samples the container's cgroup v2 files until `stop` fires.
#[cfg(target_os = "linux")]
fn sample_container(container_id: String, stop: channel::Receiver<()>) -> ContainerSamples {
    let deadline = Instant::now() + Duration::from_secs(WRK_DURATION_SECS + 30);
    let mut samples = ContainerSamples::default();
    let Some(dir) = container_cgroup_dir(&container_id) else {
        eprintln!("Warning: could not resolve cgroup for container {container_id}");
        return samples;
    };
    let mut previous_cpu: Option<(Instant, f64)> = None;
    loop {
        if let Some((memory_bytes, cpu_secs)) = read_cgroup_usage(&dir) {
            samples.memory_kb.push(memory_bytes / 1024);
            let now = Instant::now();
            if let Some((prev_at, prev_secs)) = previous_cpu
                && let Some(percent) =
                    cpu_usage_percent(prev_secs, cpu_secs, now.duration_since(prev_at))
            {
                samples.cpu_percent.push(percent);
            }
            previous_cpu = Some((now, cpu_secs));
        }
        if stop_sampling(&stop, deadline) {
            break;
        }
    }
    samples
}

/// Samples the container through `docker stats` on hosts without readable
/// cgroup files (Docker Desktop).
#[cfg(not(target_os = "linux"))]
fn sample_container(container_id: String, stop: channel::Receiver<()>) -> ContainerSamples {
    let deadline = Instant::now() + Duration::from_secs(WRK_DURATION_SECS + 30);
    let mut samples = ContainerSamples::default();
    loop {
        if let Ok(output) = Command::new("docker")
            .args([
                "stats",
                "--no-stream",
                "--no-trunc",
                "--format",
                "{{.CPUPerc}}|{{.MemUsage}}",
                &container_id,
            ])
            .output()
            && output.status.success()
            && let Some((cpu_percent, memory_kb)) =
                parse_docker_stats_line(&String::from_utf8_lossy(&output.stdout))
        {
            samples.cpu_percent.push(cpu_percent);
            samples.memory_kb.push(memory_kb);
        }
        if stop_sampling(&stop, deadline) {
            break;
        }
    }
    samples
}

/// Waits one sample interval; returns true when sampling should end.
fn stop_sampling(stop: &channel::Receiver<()>, deadline: Instant) -> bool {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        println!("Failed to stop sampler: timed out waiting for stop signal");
        return true;
    }
    match stop.recv_timeout(SAMPLE_INTERVAL.min(remaining)) {
        Ok(()) | Err(channel::RecvTimeoutError::Disconnected) => true,
        Err(channel::RecvTimeoutError::Timeout) => false,
    }
}

/// Cgroup v2 directory of the container, resolved through its init process.
#[cfg(target_os = "linux")]
fn container_cgroup_dir(container_id: &str) -> Option<PathBuf> {
    let output = Command::new("docker")
        .args(["inspect", "-f", "{{.State.Pid}}", container_id])
        .output()
        .ok()?;
    let pid: u32 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .ok()?;
    let cgroup = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let relative = cgroup.lines().find_map(|line| line.strip_prefix("0::"))?;
    let dir = Path::new("/sys/fs/cgroup").join(relative.trim_start_matches('/'));
    dir.is_dir().then_some(dir)
}

/// Memory working set and cumulative CPU seconds of a cgroup v2 directory.
#[cfg(target_os = "linux")]
fn read_cgroup_usage(dir: &Path) -> Option<(u64, f64)> {
    let cpu_stat = fs::read_to_string(dir.join("cpu.stat")).ok()?;
    let usage_usec = parse_cgroup_usage_usec(&cpu_stat)?;
    let memory_current: u64 = fs::read_to_string(dir.join("memory.current"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let memory_stat = fs::read_to_string(dir.join("memory.stat")).unwrap_or_default();
    let inactive_file = parse_cgroup_inactive_file(&memory_stat).unwrap_or(0);
    Some((
        memory_current.saturating_sub(inactive_file),
        usage_usec as f64 / 1_000_000.0,
    ))
}

fn parse_cgroup_usage_usec(cpu_stat: &str) -> Option<u64> {
    cgroup_stat_field(cpu_stat, "usage_usec")
}

fn parse_cgroup_inactive_file(memory_stat: &str) -> Option<u64> {
    cgroup_stat_field(memory_stat, "inactive_file")
}

/// Reads `<field> <value>` from a cgroup v2 stat file.
fn cgroup_stat_field(stat: &str, field: &str) -> Option<u64> {
    stat.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == field).then(|| parts.next()?.parse().ok())?
    })
}

/// Parses one `docker stats --format '{{.CPUPerc}}|{{.MemUsage}}'` line, e.g.
/// `12.34%|123.4MiB / 2GiB`, into (CPU percent of one core, memory KiB).
#[allow(dead_code)]
fn parse_docker_stats_line(line: &str) -> Option<(f64, u64)> {
    let (cpu, memory) = line.trim().split_once('|')?;
    let cpu_percent: f64 = cpu.trim().trim_end_matches('%').parse().ok()?;
    let used = memory.trim().split('/').next()?.trim();
    let memory_kb = parse_size_kb(used)?;
    Some((cpu_percent, memory_kb))
}

/// Parses a human-readable size such as `123.4MiB` into KiB.
#[allow(dead_code)]
fn parse_size_kb(text: &str) -> Option<u64> {
    let split = text.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let factor = match unit.trim() {
        "B" => 1.0 / 1024.0,
        "KiB" => 1.0,
        "MiB" => 1024.0,
        "GiB" => 1024.0 * 1024.0,
        "kB" => 1000.0 / 1024.0,
        "MB" => 1_000_000.0 / 1024.0,
        "GB" => 1_000_000_000.0 / 1024.0,
        _ => return None,
    };
    Some((number * factor) as u64)
}

/// CPU usage percentage of one core implied by a CPU-time delta over `elapsed`.
fn cpu_usage_percent(prev_cpu_secs: f64, curr_cpu_secs: f64, elapsed: Duration) -> Option<f64> {
    let elapsed_secs = elapsed.as_secs_f64();
    if elapsed_secs <= 0.0 || !prev_cpu_secs.is_finite() || !curr_cpu_secs.is_finite() {
        return None;
    }
    let delta = curr_cpu_secs - prev_cpu_secs;
    (delta >= 0.0).then_some(delta / elapsed_secs * 100.0)
}

/// Median of `samples`; returns `0.0` when there are no samples.
fn median(samples: &mut [u64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_unstable();
    let mid = samples.len() / 2;
    if samples.len() % 2 == 0 {
        (samples[mid - 1] + samples[mid]) as f64 / 2.0
    } else {
        samples[mid] as f64
    }
}

/// Median of `samples`; returns `0.0` when there are no samples.
fn median_f64(samples: &mut [f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(f64::total_cmp);
    let mid = samples.len() / 2;
    if samples.len() % 2 == 0 {
        (samples[mid - 1] + samples[mid]) / 2.0
    } else {
        samples[mid]
    }
}

fn run_wrk_benchmark(compose_file: &Path, framework: &str, port: u16) -> Result<BenResult, String> {
    let url = format!("http://{framework}:{CONTAINER_PORT}/");
    let threads = format!("-t{WRK_THREADS}");
    let connections = format!("-c{WRK_CONNECTIONS}");
    let duration = format!("-d{WRK_DURATION_SECS}s");
    let output = compose_command(compose_file, port)
        .args([
            "run",
            "--rm",
            "--no-deps",
            WRK_SERVICE,
            &threads,
            &connections,
            &duration,
            &url,
        ])
        .output()
        .map_err(|e| format!("failed to run the wrk container: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "wrk benchmark failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let qps = parse_wrk_output(&stdout)?;

    Ok(BenResult {
        lang: lang_for_framework(framework).to_string(),
        framework: framework.to_string(),
        qps,
        memory_mb: 0.0,
        cpu_percent: 0.0,
    })
}

/// Parses `wrk` output into QPS and rejects runs where wrk recorded request
/// errors: a QPS number next to failed requests misrepresents the framework.
fn parse_wrk_output(stdout: &str) -> Result<f32, String> {
    // Example: "Requests/sec:  123456.78"
    let qps_re = Regex::new(r"Requests/sec:\s*([\d.]+)").unwrap();
    let qps = qps_re
        .captures(stdout)
        .and_then(|c| c[1].parse::<f32>().ok())
        .ok_or("Failed to parse QPS from wrk output")?;

    // Example: "Non-2xx or 3xx responses: 7" (printed only when non-zero).
    let non_2xx_re = Regex::new(r"Non-2xx or 3xx responses:\s*(\d+)").unwrap();
    if let Some(n) = non_2xx_re
        .captures(stdout)
        .and_then(|c| c[1].parse::<u64>().ok())
        && n > 0
    {
        return Err(format!("wrk saw {n} non-2xx/3xx responses"));
    }

    // Example: "Socket errors: connect 0, read 0, write 0, timeout 0".
    let socket_re = Regex::new(r"Socket errors:\s*(.+)").unwrap();
    if let Some(c) = socket_re.captures(stdout) {
        let detail = c[1].trim();
        let errors: u64 = detail
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .sum();
        if errors > 0 {
            return Err(format!("wrk recorded socket errors: {detail}"));
        }
    }

    Ok(qps)
}

fn lang_for_framework(framework: &str) -> &'static str {
    match framework {
        "gin" | "echo" | "fiber" | "std" => "go",
        "actix-web" | "axum" => "rust",
        "spring-boot" | "spring-boot-virtualthreads" | "quarkus" => "java",
        "express" | "fastify" => "nodejs",
        "fastapi" => "python",
        "bun" => "bun",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_handles_odd_and_even_sample_counts() {
        assert_eq!(median(&mut []), 0.0);
        assert_eq!(median(&mut [30, 10, 20]), 20.0);
        assert_eq!(median(&mut [40, 10, 30, 20]), 25.0);
    }

    #[test]
    fn median_f64_handles_odd_and_even_sample_counts() {
        assert_eq!(median_f64(&mut []), 0.0);
        assert_eq!(median_f64(&mut [30.0, 10.0, 20.0]), 20.0);
        assert_eq!(median_f64(&mut [40.0, 10.0, 30.0, 20.0]), 25.0);
        assert_eq!(median_f64(&mut [12.5, 200.5]), 106.5);
    }

    #[test]
    fn cpu_usage_percent_uses_cpu_time_delta_over_elapsed() {
        let half_second = Duration::from_millis(500);
        assert_eq!(cpu_usage_percent(1.0, 1.25, half_second), Some(50.0));
        // Multiple cores can push a process group above one full core.
        assert_eq!(cpu_usage_percent(1.0, 2.0, half_second), Some(200.0));
        assert_eq!(cpu_usage_percent(1.0, 1.5, Duration::ZERO), None);
        assert_eq!(cpu_usage_percent(2.0, 1.5, half_second), None);
    }

    #[test]
    fn cgroup_stat_field_reads_named_values() {
        let cpu = "usage_usec 102624\nuser_usec 72692\nsystem_usec 29932\n";
        assert_eq!(parse_cgroup_usage_usec(cpu), Some(102624));
        assert_eq!(parse_cgroup_usage_usec("user_usec 1\n"), None);
        let memory = "anon 1000\ninactive_file 4096\n";
        assert_eq!(parse_cgroup_inactive_file(memory), Some(4096));
        assert_eq!(parse_cgroup_inactive_file("anon 1000\n"), None);
    }

    #[test]
    fn parse_docker_stats_line_reads_cpu_and_memory() {
        assert_eq!(
            parse_docker_stats_line("12.34%|123.4MiB / 2GiB\n"),
            Some((12.34, 126361))
        );
        assert_eq!(parse_docker_stats_line("0.00%|0B / 2GiB"), Some((0.0, 0)));
        assert_eq!(parse_docker_stats_line("garbage"), None);
    }

    #[test]
    fn parse_size_kb_converts_units() {
        assert_eq!(parse_size_kb("0B"), Some(0));
        assert_eq!(parse_size_kb("512KiB"), Some(512));
        assert_eq!(parse_size_kb("1.5GiB"), Some(1572864));
        assert_eq!(parse_size_kb("42"), None);
    }

    #[test]
    fn parse_wrk_output_extracts_qps() {
        let stdout = "\
Running 30s test @ http://localhost:8080/
  8 threads and 200 connections
  4491400 requests in 30.03s, 1.05GB read
Requests/sec: 149605.12
Transfer/sec:     35.85MB
";
        assert_eq!(parse_wrk_output(stdout).unwrap(), 149605.12);
    }

    #[test]
    fn parse_wrk_output_rejects_failed_requests() {
        let non_2xx = "  10 requests in 1.00s, 2.10KB read\n  Non-2xx or 3xx responses: 7\nRequests/sec: 10.00\n";
        assert!(parse_wrk_output(non_2xx).is_err());

        let socket_errors =
            "  Socket errors: connect 3, read 0, write 0, timeout 0\nRequests/sec: 10.00\n";
        assert!(parse_wrk_output(socket_errors).is_err());

        let clean = "Requests/sec: 10.00\n  Socket errors: connect 0, read 0, write 0, timeout 0\n";
        assert_eq!(parse_wrk_output(clean).unwrap(), 10.0);
    }

    #[test]
    fn parse_wrk_output_requires_qps() {
        assert!(parse_wrk_output("nothing to parse").is_err());
    }

    #[test]
    fn lang_for_framework_covers_every_default_framework() {
        assert_eq!(lang_for_framework("spring-boot-virtualthreads"), "java");
        for result in default_results() {
            assert_ne!(
                lang_for_framework(&result.framework),
                "unknown",
                "framework {}",
                result.framework
            );
        }
    }
}
