use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use fullnodetest::automation::clear_test_data;
use fullnodetest::automation::config::AutoTestConfig;
use fullnodetest::testing::{TestResult, TestRunner};
use fullnodetest::{deploy, fullnode, tests, web};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
struct StepGasRow {
    test_id: String,
    test_name: String,
    step_index: usize,
    step_type: String,
    description: String,
    success: bool,
    block_height: Option<u64>,
    gas_total: Option<u64>,
    gas_compute: Option<u64>,
    gas_resource: Option<u64>,
    gas_storage: Option<u64>,
    output: String,
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
struct BucketSum {
    total: u64,
    compute: u64,
    resource: u64,
    storage: u64,
    calls: u64,
}

#[derive(Debug, Serialize)]
struct TestSummary {
    test_id: String,
    test_name: String,
    success: bool,
    steps: usize,
    calls: u64,
    buckets: BucketSum,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct Report {
    api_base: String,
    started_at_unix: u64,
    elapsed_ms: u64,
    filter: String,
    tests: Vec<TestSummary>,
    gas_total_sum: u64,
    gas_compute_sum: u64,
    gas_resource_sum: u64,
    gas_storage_sum: u64,
    rows: Vec<StepGasRow>,
}

fn wait_for_api_ready(api_base: &str, timeout: Duration) -> bool {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());
    let url = format!("{}query/latest", api_base);
    let start = Instant::now();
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

fn configure_local_no_proxy() {
    fn append_env_list(key: &str, item: &str) {
        let merged = match std::env::var(key) {
            Ok(existing) if !existing.trim().is_empty() => {
                if existing
                    .split(',')
                    .any(|v| v.trim().eq_ignore_ascii_case(item))
                {
                    existing
                } else {
                    format!("{},{}", existing, item)
                }
            }
            _ => item.to_string(),
        };
        unsafe { std::env::set_var(key, merged) };
    }

    for host in ["127.0.0.1", "localhost", "::1"] {
        append_env_list("NO_PROXY", host);
        append_env_list("no_proxy", host);
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push_str("...");
            return out;
        }
        out.push(ch);
    }
    out
}

fn compact_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn collect_rows(result: &TestResult, rows: &mut Vec<StepGasRow>) -> BucketSum {
    let mut buckets = BucketSum::default();
    for step in &result.steps {
        let gas = step.vm_gas_used.map(|total| {
            buckets.total += total;
            buckets.calls += 1;
            let compute = step.vm_gas_compute.unwrap_or(0);
            let resource = step.vm_gas_resource.unwrap_or(0);
            let storage = step.vm_gas_storage.unwrap_or(0);
            buckets.compute += compute;
            buckets.resource += resource;
            buckets.storage += storage;
            (total, compute, resource, storage)
        });
        let (total, compute, resource, storage) = match gas {
            Some((t, c, r, s)) => (Some(t), Some(c), Some(r), Some(s)),
            None => (None, None, None, None),
        };
        rows.push(StepGasRow {
            test_id: result.metadata.id.clone(),
            test_name: result.metadata.name.clone(),
            step_index: step.step_index,
            step_type: step.step_type.clone(),
            description: step.description.clone(),
            success: step.success,
            block_height: step.block_height,
            gas_total: total,
            gas_compute: compute,
            gas_resource: resource,
            gas_storage: storage,
            output: truncate(&compact_ws(&step.output), 200),
        });
    }
    buckets
}

fn render_markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("# HacdsDeFi4000 chain-simulation gas report\n\n");
    out.push_str(&format!(
        "- API base: `{}`\n- Filter: `{}`\n- Tests: {}\n- Contract-call steps with gas: {}\n\
         - Gas total: {}\n- Gas compute: {}\n- Gas resource: {}\n- Gas storage: {}\n\
         - Elapsed: {} ms\n\n",
        report.api_base,
        report.filter,
        report.tests.len(),
        report.tests.iter().map(|t| t.calls).sum::<u64>(),
        report.gas_total_sum,
        report.gas_compute_sum,
        report.gas_resource_sum,
        report.gas_storage_sum,
        report.elapsed_ms
    ));

    out.push_str("## Per test\n\n");
    out.push_str(
        "| Test | Name | Result | Steps | Calls | Total | Compute | Resource | Storage |\n",
    );
    out.push_str("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for t in &report.tests {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            t.test_id,
            t.test_name.replace('|', "\\|"),
            if t.success { "PASS" } else { "FAIL" },
            t.steps,
            t.calls,
            t.buckets.total,
            t.buckets.compute,
            t.buckets.resource,
            t.buckets.storage
        ));
    }

    out.push_str("\n## Per step\n\n");
    out.push_str(
        "| Test | # | Step | Description | OK | Height | Total | Compute | Resource | Storage |\n",
    );
    out.push_str("| --- | ---: | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |\n");
    for row in &report.rows {
        let cell = |v: Option<u64>| v.map(|x| x.to_string()).unwrap_or_else(|| "-".into());
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row.test_id,
            row.step_index,
            row.step_type,
            row.description.replace('|', "\\|"),
            if row.success { "Y" } else { "N" },
            row.block_height
                .map(|h| h.to_string())
                .unwrap_or_else(|| "-".into()),
            cell(row.gas_total),
            cell(row.gas_compute),
            cell(row.gas_resource),
            cell(row.gas_storage),
        ));
    }

    let failures: Vec<_> = report.rows.iter().filter(|r| !r.success).collect();
    if !failures.is_empty() {
        out.push_str("\n## Failed steps\n\n");
        for row in failures {
            out.push_str(&format!(
                "- {} #{} {}: {}\n",
                row.test_id, row.step_index, row.step_type, row.output
            ));
        }
    }
    out
}

fn output_dir() -> PathBuf {
    PathBuf::from("target/gas_reports")
}

fn main() {
    configure_local_no_proxy();
    let started_at = Instant::now();
    let started_at_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let filter = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "HACDS.4000".to_string());

    let cnfpath = fullnodetest::automation::config::resolve_config_path();
    let config = AutoTestConfig::from_ini(&cnfpath);

    let data_dir = fullnodetest::automation::config::engine_data_dir_from_ini(&cnfpath);
    if let Err(e) = clear_test_data(data_dir.to_str().unwrap_or("./testnet_data")) {
        eprintln!("[HacdsDeFiReport] Failed to clear data dir: {}", e);
    }

    deploy::run(&config.api_base);
    web::api::init_registry();

    let cnfpath_for_fullnode = cnfpath.clone();
    let _fullnode_handle = thread::spawn(move || {
        fullnode(&cnfpath_for_fullnode);
    });

    if !wait_for_api_ready(&config.api_base, Duration::from_secs(20)) {
        eprintln!("[HacdsDeFiReport] Warning: server readiness check timed out");
    }
    thread::sleep(Duration::from_millis(800));

    let registry = tests::create_registry();
    let selected: Vec<_> = registry
        .all_tests()
        .into_iter()
        .filter(|t| t.metadata().id.starts_with(&filter))
        .collect();
    if selected.is_empty() {
        eprintln!("[HacdsDeFiReport] no test matches prefix {filter:?}");
        std::process::exit(2);
    }

    let mut runner = TestRunner::new(&config.api_base);
    let mut rows = Vec::new();
    let mut summaries = Vec::new();
    let mut all_ok = true;

    for test in selected {
        let id = test.metadata().id.clone();
        let name = test.metadata().name.clone();
        eprintln!("[HacdsDeFiReport] running {id} ({name})");
        let result = runner.run_single(test);
        let buckets = collect_rows(&result, &mut rows);
        let success = result.success;
        all_ok &= success;
        eprintln!(
            "[HacdsDeFiReport] {id} {} steps={} calls={} gas(total/compute/resource/storage)={}/{}/{}/{}",
            if success { "PASS" } else { "FAIL" },
            result.steps.len(),
            buckets.calls,
            buckets.total,
            buckets.compute,
            buckets.resource,
            buckets.storage
        );
        for step in &result.steps {
            eprintln!(
                "  [{:>2}] {:<26} ok={:<5} gas={:?} {}",
                step.step_index, step.step_type, step.success, step.vm_gas_used, step.description
            );
            if !step.success || step.step_type.starts_with("Sandbox") {
                eprintln!(
                    "        output: {}",
                    truncate(&compact_ws(&step.output), 300)
                );
            }
        }
        summaries.push(TestSummary {
            test_id: id,
            test_name: name,
            success,
            steps: result.steps.len(),
            calls: buckets.calls,
            buckets,
            error: result.error_message.clone(),
        });
    }

    let report = Report {
        api_base: config.api_base.clone(),
        started_at_unix,
        elapsed_ms: started_at.elapsed().as_millis() as u64,
        filter: filter.clone(),
        gas_total_sum: summaries.iter().map(|t| t.buckets.total).sum(),
        gas_compute_sum: summaries.iter().map(|t| t.buckets.compute).sum(),
        gas_resource_sum: summaries.iter().map(|t| t.buckets.resource).sum(),
        gas_storage_sum: summaries.iter().map(|t| t.buckets.storage).sum(),
        tests: summaries,
        rows,
    };

    if let Err(e) = fs::create_dir_all(output_dir()) {
        eprintln!("[HacdsDeFiReport] Failed to create output dir: {}", e);
        std::process::exit(1);
    }
    let json_path = output_dir().join("hacds_defi_4000_gas_report.json");
    let md_path = output_dir().join("hacds_defi_4000_gas_report.md");
    if let Ok(body) = serde_json::to_string_pretty(&report) {
        let _ = fs::write(&json_path, body);
    }
    let _ = fs::write(&md_path, render_markdown(&report));
    println!(
        "[HacdsDeFiReport] wrote {} and {}",
        json_path.display(),
        md_path.display()
    );

    if !all_ok {
        std::process::exit(1);
    }
}
