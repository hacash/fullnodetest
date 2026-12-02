use std::thread;
use std::time::Duration;

use fullnodetest::automation::config::AutoTestConfig;
use fullnodetest::testing::*;
use fullnodetest::tests;

fn main() {
    let cnfpath = fullnodetest::automation::config::resolve_config_path();

    let config = AutoTestConfig::from_ini(&cnfpath);
    let api_base = config.api_base.clone();

    println!(
        "[HACD Transfer Test] Testing HACD transfer against {}",
        api_base
    );
    println!("[HACD Transfer Test] Waiting for server to be ready...");
    thread::sleep(Duration::from_secs(2));

    let registry = tests::create_registry();

    const HACD_TRANSFER_TEST_ID: &str = "HACD.2";
    let test = registry
        .get(HACD_TRANSFER_TEST_ID)
        .ok_or_else(|| format!("Test {} not found in registry", HACD_TRANSFER_TEST_ID));

    let test = match test {
        Ok(t) => t,
        Err(e) => {
            eprintln!("[HACD Transfer Test] ERROR: {}", e);
            std::process::exit(1);
        }
    };

    let mut runner = TestRunner::new(&api_base);
    let result = runner.run_single(test);

    if result.success {
        println!("[HACD Transfer Test] PASS: HACD transfer works correctly");
        println!("  Test: {} - {}", test.metadata().id, test.metadata().name);
        std::process::exit(0);
    } else {
        eprintln!("[HACD Transfer Test] FAIL: HACD transfer test failed");
        eprintln!("  Test: {} - {}", result.metadata.id, result.metadata.name);
        if let Some(ref err) = result.error_message {
            eprintln!("  Error: {}", err);
        }
        if let Some(last_step) = result.steps.iter().rev().find(|s| !s.output.is_empty()) {
            eprintln!("  Last step output: {}", last_step.output);
        }
        std::process::exit(1);
    }
}
