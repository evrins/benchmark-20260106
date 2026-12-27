use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct BenResult {
    pub lang: String,
    pub framework: String,
    pub qps: f32,
    /// Median resident set size of the framework process group during the
    /// benchmark, in MiB.
    #[serde(default)]
    pub memory_mb: f32,
    /// Median CPU usage of the framework process group during the benchmark,
    /// as a percentage of one CPU core (can exceed 100 on multi-core).
    #[serde(default)]
    pub cpu_percent: f32,
}

pub fn default_results() -> Vec<BenResult> {
    vec![
        BenResult {
            lang: "rust".into(),
            framework: "actix-web".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "rust".into(),
            framework: "axum".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "python".into(),
            framework: "fastapi".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "go".into(),
            framework: "std".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "go".into(),
            framework: "echo".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "go".into(),
            framework: "gin".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "go".into(),
            framework: "fiber".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "nodejs".into(),
            framework: "express".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "nodejs".into(),
            framework: "fastify".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "bun".into(),
            framework: "bun".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "java".into(),
            framework: "spring-boot".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "java".into(),
            framework: "spring-boot-virtualthreads".into(),
            ..BenResult::default()
        },
        BenResult {
            lang: "java".into(),
            framework: "quarkus".into(),
            ..BenResult::default()
        },
    ]
}
