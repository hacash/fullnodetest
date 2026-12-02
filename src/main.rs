use std::thread;
use std::time::Duration;

use automation::config::AutoTestConfig;

mod automation;
mod deploy;
mod mining;
mod minter;
mod testing;
mod tests;
mod web;

include!("./test.rs");
include!("./fullnode.rs");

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

    if test_config.clear_data_on_start {
        let data_dir = automation::config::engine_data_dir_from_ini(&cnfpath);
        if let Err(e) = automation::clear_test_data(data_dir.to_str().unwrap_or("./testnet_data")) {
            eprintln!("[AutoTest] Failed to clear data: {}", e);
        }
    }

    deploy::run(&test_config.api_base);

    web::api::init_registry();

    let web_port = std::env::var("FULLNODETEST_WEB_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8090);
    web::axum::serve(web_port);

    let run_tests = test_config.should_run();

    let cnfpath_for_fullnode = cnfpath.clone();
    let fullnode_handle = thread::spawn(move || {
        fullnode(&cnfpath_for_fullnode);
    });

    if !automation::runner::wait_for_api_ready(&test_config.api_base, Duration::from_secs(12)) {
        eprintln!("[AutoTest] Warning: server readiness check timed out");
    }
    thread::sleep(Duration::from_millis(800));

    if run_tests {
        eprintln!("[AutoTest] Auto-running tests...");
        let registry = tests::create_registry();
        let mut runner = crate::testing::TestRunner::new(&test_config.api_base);

        // Shared selection with the automation runner (registry order kept;
        // case-insensitive filters are the union semantics of the two
        // pre-dedup implementations).
        let all_tests: Vec<&dyn crate::testing::TestCase> =
            automation::runner::select_test_ids(&registry, &test_config)
                .iter()
                .filter_map(|id| registry.get(id))
                .collect();

        eprintln!("[AutoTest] Found {} tests to run", all_tests.len());

        let mut collector = crate::testing::ResultCollector::new();
        let results = runner.run_tests(all_tests);
        web::api::set_test_results(&results);
        collector.add_all(results);

        for result in collector.results() {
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
        }

        if test_config.generate_report {
            let report = collector.generate_report("VM Test Automation Report");
            automation::runner::write_report_html(&report, &test_config.report_path, |m| {
                eprintln!("{}", m)
            });
        }

        eprintln!("[AutoTest] Testing completed");
        if test_config.auto_exit {
            eprintln!(
                "[AutoTest] Auto exit in {}ms",
                test_config.auto_exit_delay_ms
            );
            thread::sleep(Duration::from_millis(test_config.auto_exit_delay_ms));
            std::process::exit(0);
        }
    }

    let _ = fullnode_handle.join();
}
