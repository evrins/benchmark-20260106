use crate::entity::{BenResult, default_results};
use charts_rs::{BarChart, Color, THEME_ANT, svg_to_png};
use clap::{Parser, Subcommand};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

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
        /// Port to run benchmarks on (default: 8080)
        #[arg(long, default_value = "8080")]
        port: u16,
    },

    /// Run benchmark for a specific framework
    RunBenchmark {
        /// Framework to benchmark (e.g., gin, echo, actix-web, etc.)
        #[arg(short, long)]
        framework: String,
        /// Port to run benchmark on (default: 8080)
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

    let svg = bar_chart
        .svg()
        .map_err(|e| format!("failed to render {legend} chart: {e}"))?;
    let png =
        svg_to_png(&svg).map_err(|e| format!("failed to encode {legend} chart as PNG: {e}"))?;

    let out = output.as_ref();
    fs::write(out, png).map_err(|e| format!("failed to write {}: {e}", out.display()))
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
use std::process;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

/// Window from process start until the benchmark begins: includes waiting for the
/// port to listen, then idle time so every framework gets the same warmup.
const FRAMEWORK_WARMUP: Duration = Duration::from_secs(60);
/// Time to let the machine settle between two benchmarks.
const POST_BENCHMARK_COOLDOWN: Duration = Duration::from_secs(120);
/// wrk load duration, matching the `mise run-benchmark` task.
const WRK_DURATION_SECS: u64 = 30;
/// wrk thread count, matching the `mise run-benchmark` task.
const WRK_THREADS: u8 = 8;
/// wrk connection count, matching the `mise run-benchmark` task.
const WRK_CONNECTIONS: u16 = 200;
/// Interval between memory and CPU samples of the framework process group.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
/// Interval between readiness probes of the framework port.
const READY_RETRY_INTERVAL: Duration = Duration::from_millis(100);
/// Bytes of framework output kept for error reporting.
const LOG_TAIL_BYTES: usize = 8 * 1024;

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
    // Refuse to run against a port someone else already serves, instead of
    // benchmarking (or later killing) a foreign process.
    ensure_port_free(port)?;

    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(format!("mise run-{framework}"))
        // Framework servers read their listen port from the environment: go, rust,
        // node, bun and fastapi use `PORT`, Spring Boot `SERVER_PORT`, Quarkus
        // `QUARKUS_HTTP_PORT`.
        .env("PORT", port.to_string())
        .env("SERVER_PORT", port.to_string())
        .env("QUARKUS_HTTP_PORT", port.to_string())
        .stdout(process::Stdio::piped())
        .stderr(process::Stdio::piped());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // Create new process group on Unix
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to run `mise run-{framework}`: {e}"))?;
    let pgid = child.id();

    // Drain both output pipes: a full pipe would block the server mid-benchmark,
    // and the tail explains startup failures.
    let logs = LogTail::default();
    let mut drains = Vec::new();
    if let Some(pipe) = child.stdout.take() {
        drains.push(drain_into(pipe, logs.clone()));
    }
    if let Some(pipe) = child.stderr.take() {
        drains.push(drain_into(pipe, logs.clone()));
    }

    // Wait for the port, fail fast when the server dies, then idle out the rest
    // of the warmup window so the benchmark starts at the same age every time.
    let deadline = Instant::now() + FRAMEWORK_WARMUP;
    if let Err(e) = wait_until_ready(port, &mut child, deadline) {
        terminate(&mut child, pgid);
        // Join the drains so the captured tail is complete before reporting it.
        for drain in drains {
            let _ = drain.join();
        }
        return Err(format!("{e}{}", logs.suffix()));
    }

    // Sample memory and CPU from benchmark start until the stop signal, so the
    // samples cover the loaded period only.
    let (stop_tx, stop_rx) = channel::unbounded();
    let sampler = thread::spawn(move || sample_process_group(pgid, stop_rx));

    let benchmark_result = run_wrk_benchmark(framework, port);

    let _ = stop_tx.send(());
    terminate(&mut child, pgid);
    // Successful run: the drains end on their own once the pipes close. Do not
    // join here, a process that escaped the group could hold a pipe open and
    // stall the whole benchmark sequence.
    drop(drains);
    let mut samples = sampler.join().unwrap_or_default();

    // No process of this benchmark may outlive it.
    cleanup_port_processes(port, pgid);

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

/// Keeps the last [`LOG_TAIL_BYTES`] of a server output stream, shared with its
/// drain thread.
#[derive(Clone, Default)]
struct LogTail(Arc<Mutex<Vec<u8>>>);

impl LogTail {
    fn push(&self, chunk: &[u8]) {
        let mut buf = self.0.lock().unwrap();
        buf.extend_from_slice(chunk);
        // Trim in blocks to keep the per-chunk cost low on chatty servers.
        if buf.len() > 2 * LOG_TAIL_BYTES {
            let keep_from = buf.len() - LOG_TAIL_BYTES;
            buf.drain(..keep_from);
        }
    }

    /// Output suffix for an error message, empty when nothing was written.
    fn suffix(&self) -> String {
        let buf = self.0.lock().unwrap();
        if buf.is_empty() {
            return String::new();
        }
        format!(
            "\n--- server output (tail) ---\n{}",
            String::from_utf8_lossy(&buf)
        )
    }
}

/// Drains `pipe` into `tail` on a background thread so the write side never blocks.
fn drain_into(mut pipe: impl Read + Send + 'static, tail: LogTail) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => tail.push(&buf[..n]),
            }
        }
    })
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
/// `deadline`. Fails fast when the server exits or never starts listening.
fn wait_until_ready(
    port: u16,
    child: &mut process::Child,
    deadline: Instant,
) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(format!(
                    "server exited with {status} before listening on port {port}"
                ));
            }
            Ok(None) => {}
            Err(e) => return Err(format!("failed to poll server process: {e}")),
        }

        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            break;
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

/// Terminates the server process group `pgid` and the direct child.
fn terminate(child: &mut process::Child, pgid: u32) {
    println!("Stopping server process for PID: {pgid}");

    #[cfg(unix)]
    unsafe {
        // Kill the whole group so no framework worker survives the benchmark.
        libc::killpg(pgid as i32, libc::SIGTERM);
        thread::sleep(Duration::from_millis(500));
        libc::killpg(pgid as i32, libc::SIGKILL);
    }

    let _ = child.kill();
    let _ = child.wait();
}

#[derive(Default)]
struct ProcessGroupSamples {
    memory_kb: Vec<u64>,
    cpu_percent: Vec<f64>,
}

struct ProcessGroupStat {
    rss_kb: u64,
    pids: Vec<i32>,
}

/// Samples the total RSS and CPU usage of process group `pgid` until `stop`
/// fires. The deadline is generous: the server must outlive the wrk run, not
/// the other way around.
fn sample_process_group(pgid: u32, stop: channel::Receiver<()>) -> ProcessGroupSamples {
    let deadline = Instant::now() + Duration::from_secs(WRK_DURATION_SECS + 30);
    let mut samples = ProcessGroupSamples::default();
    let mut previous_cpu: Option<(Instant, f64)> = None;
    loop {
        if let Some(stat) = process_group_stat(pgid) {
            if stat.rss_kb > 0 {
                samples.memory_kb.push(stat.rss_kb);
            }
            if let Some(cpu_secs) = process_group_cpu_time_secs(pgid, &stat.pids) {
                let now = Instant::now();
                if let Some((prev_at, prev_secs)) = previous_cpu
                    && let Some(percent) =
                        cpu_usage_percent(prev_secs, cpu_secs, now.duration_since(prev_at))
                {
                    samples.cpu_percent.push(percent);
                }
                previous_cpu = Some((now, cpu_secs));
            }
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            println!("Failed to stop server: timed out waiting for stop signal");
            break;
        }

        match stop.recv_timeout(SAMPLE_INTERVAL.min(remaining)) {
            Ok(()) | Err(channel::RecvTimeoutError::Disconnected) => break,
            Err(channel::RecvTimeoutError::Timeout) => {}
        }
    }
    samples
}

/// RSS and PIDs of every process in process group `pgid`.
fn process_group_stat(pgid: u32) -> Option<ProcessGroupStat> {
    #[cfg(unix)]
    {
        let output = Command::new("ps")
            .args(["-axo", "pgid=,rss=,pid="])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_process_group_stat(&stdout, pgid)
    }

    #[cfg(not(unix))]
    {
        let _ = pgid;
        None
    }
}

/// Sums `rss` (KiB) and collects PIDs from `ps -axo pgid=,rss=,pid=` lines
/// belonging to `pgid`.
fn parse_process_group_stat(ps_output: &str, pgid: u32) -> Option<ProcessGroupStat> {
    let mut rss_kb = 0u64;
    let mut pids = Vec::new();
    let mut found = false;
    for line in ps_output.lines() {
        let mut cols = line.split_whitespace();
        let (Some(group), Some(rss), Some(pid)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        if group.parse::<u32>().ok() != Some(pgid) {
            continue;
        }
        let (Ok(rss), Ok(pid)) = (rss.parse::<u64>(), pid.parse::<i32>()) else {
            continue;
        };
        rss_kb += rss;
        pids.push(pid);
        found = true;
    }
    found.then_some(ProcessGroupStat { rss_kb, pids })
}

/// Total CPU time in seconds consumed by process group `pgid`.
fn process_group_cpu_time_secs(pgid: u32, pids: &[i32]) -> Option<f64> {
    #[cfg(target_os = "macos")]
    {
        let _ = pgid;
        let mut total_secs = 0.0;
        let mut found = false;
        for &pid in pids {
            let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::uninit();
            // SAFETY: `proc_pid_rusage` writes a `rusage_info_v4` into `info`
            // when `RUSAGE_INFO_V4` is requested and returns 0 on success.
            let status = unsafe {
                libc::proc_pid_rusage(
                    pid,
                    libc::RUSAGE_INFO_V4,
                    info.as_mut_ptr().cast::<libc::rusage_info_t>(),
                )
            };
            if status == 0 {
                // SAFETY: a zero return means the call initialized `info`.
                let info = unsafe { info.assume_init() };
                total_secs += (info.ri_user_time + info.ri_system_time) as f64 / 1_000_000_000.0;
                found = true;
            }
        }
        found.then_some(total_secs)
    }

    #[cfg(target_os = "linux")]
    {
        let ticks_per_sec = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks_per_sec <= 0 {
            return None;
        }
        let mut total_ticks = 0u64;
        let mut found = false;
        for &pid in pids {
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let Some((pgrp, utime, stime)) = parse_proc_stat(&stat) else {
                continue;
            };
            if pgrp == pgid {
                total_ticks = total_ticks.saturating_add(utime).saturating_add(stime);
                found = true;
            }
        }
        found.then_some(total_ticks as f64 / ticks_per_sec as f64)
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (pgid, pids);
        None
    }
}

/// Extracts `(pgrp, utime, stime)` from a `/proc/<pid>/stat` line.
#[cfg(target_os = "linux")]
fn parse_proc_stat(stat: &str) -> Option<(u32, u64, u64)> {
    // `comm` may contain spaces or parentheses, so parse from its last `)`.
    let close = stat.rfind(')')?;
    let mut fields = stat[close + 1..].split_whitespace();
    let _state = fields.next()?;
    let _ppid = fields.next()?;
    let pgrp = fields.next()?.parse().ok()?;
    // Fields 6..=13: session through cmajflt.
    for _ in 0..8 {
        fields.next()?;
    }
    let utime = fields.next()?.parse().ok()?;
    let stime = fields.next()?.parse().ok()?;
    Some((pgrp, utime, stime))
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

fn run_wrk_benchmark(framework: &str, port: u16) -> Result<BenResult, String> {
    let url = format!("http://localhost:{port}");
    let wrk_cmd = format!("wrk -t{WRK_THREADS} -c{WRK_CONNECTIONS} -d{WRK_DURATION_SECS}s {url}");

    let output = Command::new("sh")
        .arg("-c")
        .arg(&wrk_cmd)
        .output()
        .map_err(|e| format!("Failed to execute wrk command: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "wrk benchmark failed: {}",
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

/// Kills processes still bound to `port` that belong to this benchmark's process
/// group `pgid`; a foreign service on the same port is reported, never killed.
#[cfg(unix)]
fn cleanup_port_processes(port: u16, pgid: u32) {
    for pid in port_listener_pids(port) {
        match process_group_of(pid) {
            Some(group) if group == pgid => {
                println!("Killing remaining benchmark process on port {port}: PID {pid}");
                unsafe {
                    libc::kill(pid, libc::SIGTERM);
                    thread::sleep(Duration::from_millis(100));
                    libc::kill(pid, libc::SIGKILL);
                }
            }
            Some(group) => eprintln!(
                "Warning: port {port} still held by PID {pid} (process group {group}), \
                 not part of this benchmark; leaving it alone"
            ),
            // Process already gone between the lsof snapshot and this check.
            None => {}
        }
    }
}

#[cfg(not(unix))]
fn cleanup_port_processes(_port: u16, _pgid: u32) {}

/// PIDs listening on `port` via `lsof -ti`; empty when lsof is unavailable.
#[cfg(unix)]
fn port_listener_pids(port: u16) -> Vec<i32> {
    let port_arg = port.to_string();
    match Command::new("lsof")
        .args(["-ti", port_arg.as_str()])
        .output()
    {
        Ok(output) => parse_listener_pids(&String::from_utf8_lossy(&output.stdout)),
        Err(_) => Vec::new(),
    }
}

#[cfg(unix)]
fn parse_listener_pids(stdout: &str) -> Vec<i32> {
    stdout
        .lines()
        .filter_map(|line| line.trim().parse::<i32>().ok())
        .collect()
}

/// Process group of `pid`, or `None` when the process is gone.
#[cfg(unix)]
fn process_group_of(pid: i32) -> Option<u32> {
    let pid_arg = pid.to_string();
    let output = Command::new("ps")
        .args(["-o", "pgid=", "-p", pid_arg.as_str()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u32>()
        .ok()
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
    fn parse_process_group_stat_collects_matching_group_only() {
        let ps = "  1    ?    ?\n 42  1000  101\n 42  2000  102\n 43  9999  103\n";
        let stat = parse_process_group_stat(ps, 42).expect("matching group");
        assert_eq!(stat.rss_kb, 3000);
        assert_eq!(stat.pids, vec![101, 102]);
        assert!(parse_process_group_stat(ps, 44).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn process_group_stat_reads_live_process_group() {
        use std::os::unix::process::CommandExt;

        let mut child = Command::new("sleep")
            .arg("5")
            .process_group(0)
            .spawn()
            .expect("spawn sleep");
        let pgid = child.id();
        // Give the kernel a moment to account the process.
        thread::sleep(Duration::from_millis(100));
        let stat = process_group_stat(pgid);
        let _ = child.kill();
        let _ = child.wait();
        let stat = stat.expect("live process group");
        assert!(
            stat.rss_kb > 0,
            "expected positive RSS for process group {pgid}"
        );
        assert!(stat.pids.contains(&(child.id() as i32)));
    }

    #[cfg(unix)]
    #[test]
    fn process_group_cpu_time_secs_reads_live_process_group() {
        use std::os::unix::process::CommandExt;

        let mut child = Command::new("sh")
            .args(["-c", "while :; do :; done"])
            .process_group(0)
            .stdout(process::Stdio::null())
            .stderr(process::Stdio::null())
            .spawn()
            .expect("spawn busy loop");
        let pgid = child.id();
        thread::sleep(Duration::from_millis(200));
        let stat = process_group_stat(pgid);
        let cpu = stat.and_then(|stat| process_group_cpu_time_secs(pgid, &stat.pids));
        let _ = child.kill();
        let _ = child.wait();
        assert!(
            cpu.unwrap_or(0.0) > 0.0,
            "expected positive CPU time for process group {pgid}"
        );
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

    #[cfg(target_os = "linux")]
    #[test]
    fn parse_proc_stat_reads_pgrp_and_cpu_ticks() {
        let stat = "1234 (my server) S 1 42 42 0 -1 4194560 100 0 0 0 150 50 0 0 20 0 1 0 100 12345 678 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n";
        assert_eq!(parse_proc_stat(stat), Some((42, 150, 50)));
        assert_eq!(parse_proc_stat("malformed"), None);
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

    #[test]
    fn log_tail_keeps_only_the_end() {
        let tail = LogTail::default();
        // 'z' does not occur in the error-message framing, so any survivor is
        // dropped server output.
        tail.push(&vec![b'z'; 2 * LOG_TAIL_BYTES]);
        tail.push(&vec![b'b'; LOG_TAIL_BYTES]);
        tail.push(b"END");

        let out = tail.suffix();
        assert!(out.ends_with("END"));
        assert!(!out.contains('z'), "old output should be dropped");
        assert!(
            out.len() <= 2 * LOG_TAIL_BYTES + 64,
            "suffix len {}",
            out.len()
        );
    }

    #[cfg(unix)]
    #[test]
    fn parse_listener_pids_skips_non_numeric_lines() {
        assert_eq!(parse_listener_pids("123\n456\ncmd\n"), vec![123, 456]);
        assert!(parse_listener_pids("").is_empty());
    }
}
