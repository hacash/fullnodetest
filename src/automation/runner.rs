use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use super::config::AutoTestConfig;
use crate::testing::*;

/// Shared server-readiness poll, used by the binary entry point
/// (`main.rs`). Polling parameters (300ms per-request timeout, 50ms
/// sleep between probes, success on any 2xx of `{api_base}query/latest`)
/// are the byte-identical union of the two pre-dedup implementations.
pub fn wait_for_api_ready(api_base: &str, timeout: Duration) -> bool {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());
    let start = Instant::now();
    let url = format!("{}query/latest", api_base);

    while start.elapsed() < timeout {
        if let Ok(resp) = client.get(&url).send()
            && resp.status().is_success()
        {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Shared test selection for the binary entry point: registry order is
/// preserved; the id / category / priority filters compare case-insensitively
/// against the Debug form of the metadata (the union semantics of the two
/// pre-dedup filters — the binary entry used exact-case comparisons, the
/// automation runner case-insensitive ones); the ini parser already trims
/// the configured values; `test_expected` applies when set.
pub fn select_test_ids(registry: &TestRegistry, config: &AutoTestConfig) -> Vec<String> {
    let mut tests = Vec::new();

    for test in registry.all_tests() {
        let meta = test.metadata();

        if !config.test_ids.is_empty()
            && !config
                .test_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&meta.id))
        {
            continue;
        }

        if !config.test_categories.is_empty() {
            let cat_str = format!("{:?}", meta.category);
            if !config
                .test_categories
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&cat_str))
            {
                continue;
            }
        }

        if !config.test_priorities.is_empty() {
            let pri_str = format!("{:?}", meta.priority);
            if !config
                .test_priorities
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&pri_str))
            {
                continue;
            }
        }

        if let Some(ref expected) = config.test_expected {
            let exp_str = format!("{:?}", meta.expected);
            if !expected.eq_ignore_ascii_case(&exp_str) {
                continue;
            }
        }

        tests.push(meta.id.clone());
    }

    tests
}

/// Shared report writer for the binary entry point: renders the HTML report and
/// writes it to `report_path`, creating the parent directory first (a
/// failed directory creation is logged but the write is still attempted —
/// pre-dedup behavior). `log` receives the exact pre-dedup message lines so
/// each entry point keeps its own output stream.
pub fn write_report_html(report: &TestReport, report_path: &str, log: impl Fn(&str)) {
    let html = report.to_html();
    if let Some(parent) = std::path::Path::new(report_path).parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        log(&format!(
            "[AutoTest] Failed to create report directory: {}",
            e
        ));
    }
    if let Err(e) = std::fs::write(report_path, html) {
        log(&format!("[AutoTest] Failed to write report: {}", e));
    } else {
        log(&format!("[AutoTest] Report saved to: {}", report_path));
    }
}

pub fn clear_test_data(data_dir: &str) -> std::io::Result<()> {
    let path = std::path::Path::new(data_dir);
    if path.exists() {
        println!("[AutoTest] Clearing data directory: {}", data_dir);
        fs::remove_dir_all(path)?;
    }
    Ok(())
}
