use crate::entity::{BenResult, default_results};
use charts_rs::{BarChart, Color, THEME_ANT, svg_to_png};
use clap::{Parser, Subcommand};
use std::collections::HashMap;
use std::fs;
use std::fs::read_to_string;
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
    let cli = Cli::parse();

    match &cli.command {
        Commands::CreateChart {
            file,
            output,
            memory_output,
        } => {
            create_chart(file, output);
            println!("Chart created successfully from {} to {}", file, output);
            create_memory_chart(file, memory_output);
            println!(
                "Memory chart created successfully from {} to {}",
                file, memory_output
            );
        }
        Commands::CreateDefault { output } => {
            create_default_ben_result(output);
            println!(
                "Default benchmark results created successfully at {}",
                output
            );
        }
        Commands::RunBenchmarks {
            output,
            chart_output,
            memory_chart_output,
            port,
        } => {
            run_all_benchmarks(output, chart_output, memory_chart_output, *port);
        }
        Commands::RunBenchmark { framework, port } => {
            run_single_benchmark(framework, *port);
        }
    }
}

fn create_chart<T: AsRef<Path>>(fp: T, output: T) {
    create_bar_chart(fp, output, "QPS", |it| it.qps);
}

fn create_memory_chart<T: AsRef<Path>>(fp: T, output: T) {
    create_bar_chart(fp, output, "Memory (MB)", |it| it.memory_mb);
}

fn create_bar_chart<T: AsRef<Path>>(fp: T, output: T, legend: &str, value: fn(&BenResult) -> f32) {
    let content = read_to_string(fp).unwrap();
    let mut rs: Vec<BenResult> = serde_json::from_str(&content).unwrap();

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

    let png = svg_to_png(&bar_chart.svg().unwrap()).unwrap();

    fs::write(output, png).unwrap();
}

fn create_default_ben_result(output: &str) {
    let default_ben_result = default_results();
    let content = serde_json::to_string_pretty(&default_ben_result).unwrap();
    fs::write(output, content).unwrap();
}

fn color_by_lang(lang: &str, lang_map: &HashMap<String, usize>) -> Option<Color> {
    let i = lang_map.get(lang)?;

    let c = colorous::COOL.eval_rational(*i, lang_map.len());

    Some(c.as_tuple().into())
}

use crossbeam_channel as channel;
use regex::Regex;
use std::process;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

/// Time to let a framework warm up after its process starts, before benchmarking.
const FRAMEWORK_WARMUP: Duration = Duration::from_secs(60);
/// Time to let the machine settle after a benchmark finishes, before the next one.
const POST_BENCHMARK_COOLDOWN: Duration = Duration::from_secs(120);
/// wrk load duration, matching the `mise run-benchmark` task.
const WRK_DURATION_SECS: u64 = 30;
/// Interval between resident-memory samples of the framework process group.
const MEMORY_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

fn run_all_benchmarks(output: &str, chart_output: &str, memory_chart_output: &str, port: u16) {
    let frameworks = vec![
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

    for framework in frameworks {
        println!("Running benchmark for {}...", framework);
        match run_benchmark_for_framework(framework, port) {
            Ok(result) => {
                println!("Completed benchmark for {}: {} QPS", framework, result.qps);
                results.push(result);
            }
            Err(e) => {
                eprintln!("Failed to benchmark {}: {}", framework, e);
            }
        }
    }

    // Save results to JSON file
    let content = serde_json::to_string_pretty(&results).unwrap();
    std::fs::write(output, content).unwrap();
    println!("Benchmark results saved to {}", output);

    // Generate charts
    create_chart(output, chart_output);
    println!("Chart generated at {}", chart_output);
    create_memory_chart(output, memory_chart_output);
    println!("Memory chart generated at {}", memory_chart_output);
}

fn run_single_benchmark(framework: &str, port: u16) {
    println!("Running benchmark for {}...", framework);

    match run_benchmark_for_framework(framework, port) {
        Ok(result) => {
            println!("Benchmark result for {}: {} QPS", framework, result.qps);

            // Save single result
            let results = vec![result];
            let content = serde_json::to_string_pretty(&results).unwrap();
            std::fs::write("single-benchmark-result.json", content).unwrap();
            println!("Single benchmark result saved to single-benchmark-result.json");
        }
        Err(e) => {
            eprintln!("Failed to benchmark {}: {}", framework, e);
        }
    }
}

fn run_benchmark_for_framework(framework: &str, port: u16) -> Result<BenResult, String> {
    // Start the server in a separate thread
    let server_cmd = format!("mise run-{}", framework);
    let (tx, rx) = channel::unbounded();
    let (stop_tx, stop_rx) = channel::unbounded();
    let server_tx = tx.clone();

    let server_thread = thread::spawn(move || -> Vec<u64> {
        #[cfg(unix)]
        use std::os::unix::process::CommandExt;

        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c")
            .arg(&server_cmd)
            .stdout(process::Stdio::piped())
            .stderr(process::Stdio::piped());

        #[cfg(unix)]
        cmd.process_group(0); // Create new process group on Unix

        let mut child = cmd.spawn().expect("Failed to start server");
        let child_pid = child.id();

        // Give the server time to start and warm up
        thread::sleep(FRAMEWORK_WARMUP);

        // Send signal that server is ready
        server_tx.send(true).unwrap();

        // Sample the server's memory from now (benchmark start) until the stop
        // signal arrives, so the samples cover the loaded period only.
        // Must outlast the wrk run, otherwise the server is killed mid-benchmark.
        let deadline = Instant::now() + Duration::from_secs(WRK_DURATION_SECS + 30);
        let mut samples = Vec::new();
        loop {
            if let Some(kb) = process_group_rss_kb(child_pid)
                && kb > 0
            {
                samples.push(kb);
            }

            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                println!("Failed to stop server: timed out waiting for stop signal");
                break;
            }

            match stop_rx.recv_timeout(MEMORY_SAMPLE_INTERVAL.min(remaining)) {
                Ok(_) | Err(channel::RecvTimeoutError::Disconnected) => break,
                Err(channel::RecvTimeoutError::Timeout) => {}
            }
        }

        println!("Stopping server process for PID: {}", child_pid);

        #[cfg(unix)]
        {
            // Kill the entire process group to ensure all child processes are terminated
            unsafe {
                libc::killpg(child_pid as i32, libc::SIGTERM);
                thread::sleep(Duration::from_millis(500));
                libc::killpg(child_pid as i32, libc::SIGKILL);
            }
        }

        // Also kill the direct child process
        if let Err(e) = child.kill() {
            eprintln!("Failed to kill direct child process: {}", e);
        } else {
            println!("Successfully sent kill signal to direct process");
        }

        let _ = child.wait();
        samples
    });

    // Wait for server warmup (performed in the server thread)
    rx.recv().unwrap();

    // Run the benchmark
    let benchmark_result = run_wrk_benchmark(framework, port);

    // Send stop signal to terminate the server
    let _ = stop_tx.send(());

    // Wait a bit for server to stop gracefully
    thread::sleep(Duration::from_secs(1));

    // Ensure the thread finishes and collect the memory samples
    let mut samples = server_thread.join().unwrap_or_default();

    // Additional cleanup: kill any remaining processes on the port
    cleanup_port_processes(port);

    // Let the machine settle before the next benchmark
    thread::sleep(POST_BENCHMARK_COOLDOWN);

    let mut result = benchmark_result?;
    if samples.is_empty() {
        eprintln!("Warning: no memory samples collected for {}", framework);
    }
    let median_kb = median(&mut samples);
    result.memory_mb = (((median_kb / 1024.0) * 10.0).round() / 10.0) as f32;
    println!(
        "{}: median memory {:.1} MiB ({} samples)",
        framework,
        result.memory_mb,
        samples.len()
    );
    Ok(result)
}

/// Total resident set size in KiB of every process in process group `pgid`.
fn process_group_rss_kb(pgid: u32) -> Option<u64> {
    #[cfg(unix)]
    {
        let output = Command::new("ps")
            .args(["-axo", "pgid=,rss="])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_process_group_rss_kb(&stdout, pgid)
    }

    #[cfg(not(unix))]
    {
        let _ = pgid;
        None
    }
}

/// Sums `rss` (KiB) of `ps -axo pgid=,rss=` lines belonging to `pgid`.
fn parse_process_group_rss_kb(ps_output: &str, pgid: u32) -> Option<u64> {
    let mut total = 0u64;
    let mut found = false;
    for line in ps_output.lines() {
        let mut cols = line.split_whitespace();
        let (Some(group), Some(rss)) = (cols.next(), cols.next()) else {
            continue;
        };
        if group.parse::<u32>().ok() == Some(pgid)
            && let Ok(rss_kb) = rss.parse::<u64>()
        {
            total += rss_kb;
            found = true;
        }
    }
    found.then_some(total)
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

fn run_wrk_benchmark(framework: &str, port: u16) -> Result<BenResult, String> {
    let url = format!("http://localhost:{}", port);
    let wrk_cmd = format!("wrk -t2 -c40 -d{WRK_DURATION_SECS}s {}", url);

    let output = Command::new("sh")
        .arg("-c")
        .arg(&wrk_cmd)
        .output()
        .map_err(|e| format!("Failed to execute wrk command: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "wrk benchmark failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8(output.stdout)
        .map_err(|e| format!("Failed to parse wrk output: {}", e))?;

    // Parse QPS from wrk output
    // Example wrk output: "Requests/sec:  123456.78"
    let re = Regex::new(r"Requests/sec:\s*([\d.]+)").unwrap();
    let qps = if let Some(captures) = re.captures(&stdout) {
        captures[1].parse::<f32>().unwrap_or(0.0)
    } else {
        return Err("Failed to parse QPS from wrk output".to_string());
    };

    // Determine language based on framework
    let lang = match framework {
        "gin" | "echo" | "fiber" | "std" => "go".to_string(),
        "actix-web" | "axum" => "rust".to_string(),
        "spring-boot" | "quarkus" => "java".to_string(),
        "express" | "fastify" => "nodejs".to_string(),
        "fastapi" => "python".to_string(),
        "bun" => "bun".to_string(),
        _ => "unknown".to_string(),
    };

    Ok(BenResult {
        lang,
        framework: framework.to_string(),
        qps,
        memory_mb: 0.0,
    })
}

fn cleanup_port_processes(port: u16) {
    // Find and kill any processes still using the port
    #[cfg(unix)]
    {
        let lsof_cmd = format!("lsof -ti:{}", port);

        if let Ok(output) = Command::new("sh").arg("-c").arg(&lsof_cmd).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if let Ok(pid) = line.trim().parse::<i32>() {
                    println!("Killing remaining process on port {}: PID {}", port, pid);
                    unsafe {
                        libc::kill(pid, libc::SIGTERM);
                        thread::sleep(Duration::from_millis(100));
                        libc::kill(pid, libc::SIGKILL);
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    {
        // On Windows, use netstat and taskkill
        let netstat_cmd = format!("netstat -ano | findstr :{}", port);

        if let Ok(output) = Command::new("cmd").arg("/C").arg(&netstat_cmd).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if let Some(pid_str) = parts.last() {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        println!("Killing remaining process on port {}: PID {}", port, pid);
                        let _ = Command::new("taskkill")
                            .arg("/F")
                            .arg("/PID")
                            .arg(&pid.to_string())
                            .output();
                    }
                }
            }
        }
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
    fn parse_process_group_rss_kb_sums_matching_group_only() {
        let ps = "  1    ?\n 42  1000\n 42  2000\n 43  9999\n";
        assert_eq!(parse_process_group_rss_kb(ps, 42), Some(3000));
        assert_eq!(parse_process_group_rss_kb(ps, 44), None);
    }

    #[cfg(unix)]
    #[test]
    fn process_group_rss_kb_reads_live_process_group() {
        use std::os::unix::process::CommandExt;

        let mut child = Command::new("sleep")
            .arg("5")
            .process_group(0)
            .spawn()
            .expect("spawn sleep");
        let pgid = child.id();
        // Give the kernel a moment to account the process.
        thread::sleep(Duration::from_millis(100));
        let rss = process_group_rss_kb(pgid);
        let _ = child.kill();
        let _ = child.wait();
        assert!(
            rss.unwrap_or(0) > 0,
            "expected positive RSS for process group {pgid}"
        );
    }
}
