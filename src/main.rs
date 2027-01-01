use std::thread;
use std::time::Duration;

use automation::config::AutoTestConfig;

use fullnodetest::{Simulation, automation, deploy, testing, web};

fn configure_local_no_proxy() {
    fn append_env_list(key: &str, item: &str) {
        let merged = match std::env::var(key) {
            Ok(existing) if !existing.trim().is_empty() => {
                let has_item = existing
                    .split(',')
                    .any(|v| v.trim().eq_ignore_ascii_case(item));
                if has_item {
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

fn main() {
    configure_local_no_proxy();
    let cnfpath = automation::config::resolve_config_path();
    let test_config = AutoTestConfig::from_ini(&cnfpath);

    let node = Simulation::start(&cnfpath).expect("start test node");
    let startup = deploy::start_deploy(&test_config.api_base);

    let registry = web::api::init_registry();

    let web_port = std::env::var("FULLNODETEST_WEB_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8090);
    web::axum::serve(web_port);

    let run_tests = test_config.should_run();

    if !automation::runner::wait_for_api_ready(&test_config.api_base, Duration::from_secs(12)) {
        panic!("test API readiness timed out");
    }
    startup.join().expect("startup deployment failed");

    if run_tests {
        eprintln!("[AutoTest] Auto-running tests...");
        let mut runner = testing::TestRunner::new(&test_config.api_base);

        // Shared selection with the automation runner (registry order kept;
        // case-insensitive filters are the union semantics of the two
        // pre-dedup implementations).
        let all_tests: Vec<&dyn testing::TestCase> =
            automation::runner::select_test_ids(registry, &test_config)
                .iter()
                .filter_map(|id| registry.get(id))
                .collect();

        eprintln!("[AutoTest] Found {} tests to run", all_tests.len());

        // Stream results so a long campaign still leaves useful diagnostics
        // if interrupted. Keep one copy until the report is requested.
        let mut results = Vec::with_capacity(all_tests.len());
        let width = std::env::var("FULLNODETEST_BATCH_SIZE")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(16)
            .max(1);
        for chunk in all_tests.chunks(width) {
            for result in runner.run_grouped(chunk, width) {
                eprintln!(
                    "[AutoTest] {} - {}",
                    result.metadata.id,
                    if result.success { "PASS" } else { "FAIL" }
                );
                if !result.success {
                    if let Some(msg) = &result.error_message {
                        eprintln!("    error: {}", msg);
                    }
                    for step in &result.steps {
                        if !step.success {
                            eprintln!(
                                "    step {} [{}] {}: {}",
                                step.step_index, step.step_type, step.description, step.output
                            );
                        }
                    }
                }
                results.push(result);
            }
        }
        let failed = results.is_empty() || results.iter().any(|r| !r.success);
        // Keep one owner of the step details (contract source, transactions
        // and receipts) while rendering the report and publishing to the UI.
        if test_config.generate_report {
            let report = testing::TestReport::new("VM Test Automation Report", results);
            automation::runner::write_report_html(&report, &test_config.report_path, |m| {
                eprintln!("{}", m)
            });
            results = report.results;
        }
        web::api::set_test_results(results);

        let (bodies, indexes, receipts) = node.history_counts();
        eprintln!("[History] bodies={bodies} indexes={indexes} receipts={receipts}");
        eprintln!("[AutoTest] Testing completed");
        if test_config.auto_exit {
            eprintln!(
                "[AutoTest] Auto exit in {}ms",
                test_config.auto_exit_delay_ms
            );
            thread::sleep(Duration::from_millis(test_config.auto_exit_delay_ms));
            drop(node);
            std::process::exit(i32::from(failed));
        }
    }

    node.wait().expect("test node stopped");
}
