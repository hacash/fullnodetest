use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use fullnodetest::automation::clear_test_data;
use fullnodetest::automation::config::AutoTestConfig;
use fullnodetest::testing::{TestResult, TestRunner, TestStep};
use fullnodetest::{deploy, fullnode, tests, web};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
struct CallGasRecord {
    rank: usize,
    gas_total: u64,
    gas_compute: Option<u64>,
    gas_resource: Option<u64>,
    gas_storage: Option<u64>,
    test_id: String,
    test_name: String,
    step_index: usize,
    step_type: String,
    description: String,
    call_label: String,
    contract_key: Option<String>,
    contract_address: Option<String>,
    function: Option<String>,
    params: Option<String>,
    gas_max: Option<u8>,
    fitsh_preview: Option<String>,
    reason: String,
    output: String,
}

#[derive(Debug, Clone, Serialize)]
struct MissingGasRecord {
    test_id: String,
    test_name: String,
    step_index: usize,
    step_type: String,
    description: String,
    call_label: String,
    output: String,
}

#[derive(Debug, Serialize)]
struct GasReport {
    api_base: String,
    elapsed_ms: u64,
    total_tests: usize,
    passed_tests: usize,
    failed_tests: usize,
    measured_calls: usize,
    missing_gas_calls: usize,
    gas_total_sum: u64,
    gas_compute_sum: u64,
    gas_resource_sum: u64,
    gas_storage_sum: u64,
    measured: Vec<CallGasRecord>,
    missing: Vec<MissingGasRecord>,
}

fn wait_for_api_ready(api_base: &str, timeout: Duration) -> bool {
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

fn output_dir() -> PathBuf {
    PathBuf::from("target/gas_reports")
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

fn fitsh_preview(fit_body: &str) -> Option<String> {
    let lines = fit_body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .take(4)
        .collect::<Vec<_>>();
    if lines.is_empty() {
        None
    } else {
        Some(truncate(&compact_ws(&lines.join(" | ")), 180))
    }
}

fn missing_output(step_result: &fullnodetest::testing::StepResult) -> String {
    truncate(&compact_ws(&step_result.output), 180)
}

type CallLabel = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<u8>,
    Option<String>,
);

fn call_label(step: &TestStep, contract_addresses: &HashMap<String, String>) -> CallLabel {
    match step {
        TestStep::SandboxCall {
            description,
            contract_key,
            function,
            params,
        } => (
            format!("{}.{}({})", contract_key, function, params),
            Some(contract_key.clone()),
            contract_addresses.get(contract_key).cloned(),
            Some(function.clone()),
            None,
            Some(description.clone()),
        ),
        TestStep::SandboxCallHighGas {
            description,
            contract_key,
            function,
            params,
            gas_max,
        } => (
            format!("{}.{}({})", contract_key, function, params),
            Some(contract_key.clone()),
            contract_addresses.get(contract_key).cloned(),
            Some(function.clone()),
            *gas_max,
            Some(description.clone()),
        ),
        TestStep::CallContractFitsh {
            description,
            lib_bindings,
            gas_max,
            fit_body,
            ..
        } => {
            let target = lib_bindings
                .first()
                .map(|(lib_name, contract_key)| format!("{}=>{}", lib_name, contract_key))
                .unwrap_or_else(|| "inline-maincall".to_string());
            (
                format!("{} [{}]", description, target),
                lib_bindings.first().map(|(_, k)| k.clone()),
                lib_bindings
                    .first()
                    .and_then(|(_, k)| contract_addresses.get(k).cloned()),
                None,
                Some(*gas_max),
                fitsh_preview(fit_body),
            )
        }
        TestStep::CallContractFitshMultiSig {
            description,
            lib_bindings,
            gas_max,
            fit_body,
            ..
        } => {
            let target = lib_bindings
                .first()
                .map(|(lib_name, contract_key)| format!("{}=>{}", lib_name, contract_key))
                .unwrap_or_else(|| "inline-maincall-multisig".to_string());
            (
                format!("{} [{}]", description, target),
                lib_bindings.first().map(|(_, k)| k.clone()),
                lib_bindings
                    .first()
                    .and_then(|(_, k)| contract_addresses.get(k).cloned()),
                None,
                Some(*gas_max),
                fitsh_preview(fit_body),
            )
        }
        TestStep::SimulateContractFitsh {
            description,
            lib_bindings,
            gas_max,
            fit_body,
            ..
        } => {
            let target = lib_bindings
                .first()
                .map(|(lib_name, contract_key)| format!("{}=>{}", lib_name, contract_key))
                .unwrap_or_else(|| "inline-sim".to_string());
            (
                format!("{} [{}]", description, target),
                lib_bindings.first().map(|(_, k)| k.clone()),
                lib_bindings
                    .first()
                    .and_then(|(_, k)| contract_addresses.get(k).cloned()),
                None,
                Some(*gas_max),
                fitsh_preview(fit_body),
            )
        }
        TestStep::CallContract {
            description,
            gas_max,
            ..
        } => (description.clone(), None, None, None, Some(*gas_max), None),
        TestStep::RunComplexNestedScenario {
            description,
            contract_key,
            scenario,
            gas_max,
            ..
        } => (
            format!("{} [{:?}]", description, scenario),
            Some(contract_key.clone()),
            contract_addresses.get(contract_key).cloned(),
            Some(format!("{:?}", scenario)),
            Some(*gas_max),
            Some(description.clone()),
        ),
        _ => (
            "non-contract-call".to_string(),
            None,
            None,
            None,
            None,
            None,
        ),
    }
}

fn explain_sandbox_fn(function: &str, description: &str) -> String {
    let f = function.to_lowercase();
    let d = description.to_lowercase();
    if f.contains("parse_diamond") {
        return "Reads the on-chain diamond inscription first, then parses the protocol text, splits fields and checks boundaries, so it is clearly heavier than a plain pure function.".to_string();
    }
    if f.contains("parse_") || d.contains("parser") || d.contains("protocol") {
        return "Cost mostly goes to byte scanning, protocol field splitting, and number/hex/address validation logic."
            .to_string();
    }
    if f.contains("write") || f.contains("marker") || f.contains("set_") {
        return "Includes state writes or pre-write checks; gas covers not just dispatch but also the storage_save tier."
            .to_string();
    }
    if f.contains("read") || f.contains("get_") || d.contains("query") {
        return "Mostly a read path; gas comes from argument parsing, contract dispatch and some storage_load/return-value encoding."
            .to_string();
    }
    if f.contains("nested")
        || f.contains("outer")
        || f.contains("inner")
        || f.contains("self")
        || f.contains("super")
        || f.contains("this")
    {
        return "Main cost is nested CALL boundary switching, argument pushing and inner dispatch, not a single-opcode pure-compute path.".to_string();
    }
    if f.contains("pure") || f.contains("add") || f.contains("sub") || f.contains("mul") {
        return "Basically pure computation; gas is mostly the call framework plus a few arithmetic/cast instructions, so usually low."
            .to_string();
    }
    "This step enters the contract via sandbox; gas comes from argument parsing, dispatch and the body's own reads/writes/computation."
        .to_string()
}

fn explain_fitsh(description: &str, fit_body: &str) -> String {
    let text = format!(
        "{} {}",
        description.to_lowercase(),
        compact_ws(fit_body).to_lowercase()
    );

    if text.contains("hacdfrac.deposit") || text.contains("confirm deposit") {
        return "HACD split deposit converts the transferred diamond into shares, updating the share ledger and positions, notably higher than a plain query.".to_string();
    }
    if text.contains("hacdfrac.withdraw") {
        return "HACD withdraw validates and redeems shares and returns the diamond, with both state updates and asset transfers, so gas runs high.".to_string();
    }
    if text.contains("hacdfrac.transfer") {
        return "Split share transfer updates sender/receiver share records and related rent state; cost is mainly several storage writes."
            .to_string();
    }
    if text.contains("add liquidity")
        || text.contains("first add liquidity")
        || text.contains("add first liquidity")
    {
        return "Adding liquidity reads/writes both reserves, LP shares and rent/state items plus several asset transfers, so gas is very high.".to_string();
    }
    if text.contains("swap ") || text.contains("a -> b") || text.contains("b -> a") {
        return "A stable-pool swap is more than the exchange formula: it checks the price band, updates both reserves and settles assets, so gas is very high.".to_string();
    }
    if text.contains("first deposit") || text.contains(".prepare(") {
        return "First deposit initializes the pool, computes pricing, writes reserves and shares, and transfers HAC/SAT — the heaviest AMM tier.".to_string();
    }
    if text.contains("buy ") || text.contains(".buy(") {
        return "Buying reads current pool reserves, runs the pricing formula, updates pool balances and transfers assets, a typically high-gas path.".to_string();
    }
    if text.contains("sell ") || text.contains(".sell(") {
        return "Selling does the same pricing, reserve write-back and fund transfer as buying; cost is mainly state updates and transfers."
            .to_string();
    }
    if text.contains("remove") || text.contains("withdraw") {
        return "Removing liquidity/withdrawal settles shares, recomputes owed assets and updates many balances and storage slots, so it usually ranks high.".to_string();
    }
    if text.contains("rent_extend") || text.contains("rent pool") || text.contains("rent extension")
    {
        return "Gas here goes mainly to rent-state renewal, locating target storage slots and related write-backs, not as light as a pure query."
            .to_string();
    }
    if text.contains("fund ")
        || text.contains("transfer_asset_to(")
        || text.contains("transfer_hac_to(")
    {
        return "This step transfers assets directly or prepares a payout; cost is the transfer itself plus accompanying account/asset state updates.".to_string();
    }
    if text.contains("balance")
        || text.contains("has_balance")
        || text.contains("status")
        || text.contains("probe")
        || text.contains("check final")
    {
        return "Mostly read paths or assertion checks; gas goes to a few storage_loads, list/map reads and result encoding.".to_string();
    }
    if text.contains("callview")
        || text.contains("callpure")
        || text.contains("call ")
        || text.contains("nested")
        || text.contains("usecode")
    {
        return "Cost here is mainly the MainCall entry plus multi-level CALL/CALLVIEW/CALLPURE dispatch and permission boundary checks.".to_string();
    }
    "This step is a MainCall/Fitsh maincall tx; gas comes from entry dispatch, argument assembly and in-contract state reads/writes."
        .to_string()
}

fn explain_scenario(name: &str) -> String {
    if name.contains("RollbackHeavy") {
        return "Rollback-heavy scenario: multi-layer AST/maincall/p2sh branches restore snapshots on failure, inherently ultra-high gas.".to_string();
    }
    if name.contains("SnapshotRecover") {
        return "Core cost is multi-layer snapshot/restore and nested conditional branches rather than a single call, so gas rises significantly."
            .to_string();
    }
    if name.contains("P2sh") {
        return "These scenarios handle witnesses, script verification and possible multi-leaf path selection, a much larger execution surface than a normal call.".to_string();
    }
    if name.contains("AstMainAbstP2sh") {
        return "It stacks AST, maincall, abst and p2sh paths in one scenario; high gas comes from both execution depth and rollback points.".to_string();
    }
    if name.contains("AstIf") || name.contains("AstSelect") {
        return "Main cost is AST condition/selector execution plus sub-branch snapshot and commit/rollback management.".to_string();
    }
    "A built-in compound scenario call; gas comes mostly from chained multi-layer VM component execution, not a single contract function body.".to_string()
}

fn explain_call(step: &TestStep, step_result: &fullnodetest::testing::StepResult) -> String {
    let base = match step {
        TestStep::SandboxCall {
            description,
            function,
            ..
        }
        | TestStep::SandboxCallHighGas {
            description,
            function,
            ..
        } => explain_sandbox_fn(function, description),
        TestStep::CallContractFitsh {
            description,
            fit_body,
            ..
        }
        | TestStep::SimulateContractFitsh {
            description,
            fit_body,
            ..
        } => explain_fitsh(description, fit_body),
        TestStep::CallContract { description, .. } => {
            if description.to_lowercase().contains("fail") {
                "Failure is expected, but the MainCall entry, argument handling and partial execution still run before it, so considerable gas is consumed.".to_string()
            } else {
                "A direct ContractMainCall path; cost is mainly the maincall entry, argument decoding and in-contract execution."
                    .to_string()
            }
        }
        TestStep::RunComplexNestedScenario { scenario, .. } => {
            explain_scenario(&format!("{:?}", scenario))
        }
        _ => "Gas here comes from contract entry dispatch and function body execution.".to_string(),
    };

    if step_result.success {
        base
    } else {
        format!(
            "{} This step ultimately failed, but part of the entry or business logic ran before the failure point, so recorded gas still accrues.",
            base
        )
    }
}

fn is_contract_call_step(step: &TestStep) -> bool {
    matches!(
        step,
        TestStep::CallContract { .. }
            | TestStep::CallContractFitsh { .. }
            | TestStep::CallContractFitshMultiSig { .. }
            | TestStep::SimulateContractFitsh { .. }
            | TestStep::SandboxCall { .. }
            | TestStep::SandboxCallHighGas { .. }
            | TestStep::RunComplexNestedScenario { .. }
    )
}

fn collect_records(
    result: &TestResult,
    steps: &[TestStep],
    measured: &mut Vec<CallGasRecord>,
    missing: &mut Vec<MissingGasRecord>,
) {
    for (step, step_result) in steps.iter().zip(result.steps.iter()) {
        if !is_contract_call_step(step) {
            continue;
        }
        let (call_label, contract_key, contract_address, function, gas_max, fitsh_preview) =
            call_label(step, &result.contract_addresses);

        if let Some(gas_total) = step_result.vm_gas_used {
            measured.push(CallGasRecord {
                rank: 0,
                gas_total,
                gas_compute: step_result.vm_gas_compute,
                gas_resource: step_result.vm_gas_resource,
                gas_storage: step_result.vm_gas_storage,
                test_id: result.metadata.id.clone(),
                test_name: result.metadata.name.clone(),
                step_index: step_result.step_index,
                step_type: step_result.step_type.clone(),
                description: step_result.description.clone(),
                call_label,
                contract_key,
                contract_address,
                function,
                params: match step {
                    TestStep::SandboxCall { params, .. }
                    | TestStep::SandboxCallHighGas { params, .. } => Some(params.clone()),
                    _ => None,
                },
                gas_max,
                fitsh_preview,
                reason: explain_call(step, step_result),
                output: missing_output(step_result),
            });
        } else {
            missing.push(MissingGasRecord {
                test_id: result.metadata.id.clone(),
                test_name: result.metadata.name.clone(),
                step_index: step_result.step_index,
                step_type: step_result.step_type.clone(),
                description: step_result.description.clone(),
                call_label,
                output: missing_output(step_result),
            });
        }
    }
}

fn render_markdown(report: &GasReport) -> String {
    let mut out = String::new();
    out.push_str("# Contract Call Gas Report\n\n");
    out.push_str(&format!(
        "- API base: `{}`\n- Total tests: `{}`\n- Passed tests: `{}`\n- Failed tests: `{}`\n- Measured contract calls: `{}`\n- Contract calls without gas: `{}`\n- Gas sum total: `{}`\n- Gas sum compute: `{}`\n- Gas sum resource: `{}`\n- Gas sum storage: `{}`\n- Elapsed: `{} ms`\n\n",
        report.api_base,
        report.total_tests,
        report.passed_tests,
        report.failed_tests,
        report.measured_calls,
        report.missing_gas_calls,
        report.gas_total_sum,
        report.gas_compute_sum,
        report.gas_resource_sum,
        report.gas_storage_sum,
        report.elapsed_ms
    ));

    out.push_str("## Ranked By Gas\n\n");
    out.push_str("| Rank | Total | Compute | Resource | Storage | Test | Step | Call | Reason |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | --- | --- | --- | --- |\n");
    for row in &report.measured {
        let compute = row
            .gas_compute
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".to_string());
        let resource = row
            .gas_resource
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".to_string());
        let storage = row
            .gas_storage
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".to_string());
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} {} | {} | {} |\n",
            row.rank,
            row.gas_total,
            compute,
            resource,
            storage,
            row.test_id,
            row.step_type,
            row.step_index,
            row.call_label.replace('|', "\\|"),
            row.reason.replace('|', "\\|"),
        ));
    }

    if !report.missing.is_empty() {
        out.push_str("\n## Calls Without Gas Reading\n\n");
        out.push_str("| Test | Step | Call | Output |\n");
        out.push_str("| --- | --- | --- | --- |\n");
        for row in &report.missing {
            out.push_str(&format!(
                "| {} | {} {} | {} | {} |\n",
                row.test_id,
                row.step_type,
                row.step_index,
                row.call_label.replace('|', "\\|"),
                row.output.replace('|', "\\|"),
            ));
        }
    }

    out
}

fn main() {
    configure_local_no_proxy();
    let started_at = Instant::now();

    let cnfpath = fullnodetest::automation::config::resolve_config_path();
    let config = AutoTestConfig::from_ini(&cnfpath);

    let data_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("testnet_data")))
        .unwrap_or_else(|| PathBuf::from("./testnet_data"));
    if let Err(e) = clear_test_data(data_dir.to_str().unwrap_or("./testnet_data")) {
        eprintln!("[GasReport] Failed to clear data dir: {}", e);
    }

    deploy::run(&config.api_base);
    web::api::init_registry();

    let cnfpath_for_fullnode = cnfpath.clone();
    let _fullnode_handle = thread::spawn(move || {
        fullnode(&cnfpath_for_fullnode);
    });

    if !wait_for_api_ready(&config.api_base, Duration::from_secs(12)) {
        eprintln!("[GasReport] Warning: server readiness check timed out");
    }
    thread::sleep(Duration::from_millis(800));

    let registry = tests::create_registry();
    let all_tests = registry.all_tests();
    let mut runner = TestRunner::new(&config.api_base);

    let mut results = Vec::new();
    let mut measured = Vec::new();
    let mut missing = Vec::new();

    for test in all_tests {
        let step_defs = test.steps();
        let result = runner.run_single(test);
        collect_records(&result, &step_defs, &mut measured, &mut missing);
        eprintln!(
            "[GasReport] {} {}",
            result.metadata.id,
            if result.success { "PASS" } else { "FAIL" }
        );
        results.push(result);
    }

    measured.sort_by(|a, b| {
        b.gas_total
            .cmp(&a.gas_total)
            .then_with(|| a.test_id.cmp(&b.test_id))
            .then_with(|| a.step_index.cmp(&b.step_index))
    });
    for (idx, row) in measured.iter_mut().enumerate() {
        row.rank = idx + 1;
    }

    let passed_tests = results.iter().filter(|r| r.success).count();
    let gas_total_sum = measured.iter().map(|r| r.gas_total).sum::<u64>();
    let gas_compute_sum = measured
        .iter()
        .map(|r| r.gas_compute.unwrap_or(0))
        .sum::<u64>();
    let gas_resource_sum = measured
        .iter()
        .map(|r| r.gas_resource.unwrap_or(0))
        .sum::<u64>();
    let gas_storage_sum = measured
        .iter()
        .map(|r| r.gas_storage.unwrap_or(0))
        .sum::<u64>();
    let report = GasReport {
        api_base: config.api_base.clone(),
        elapsed_ms: started_at.elapsed().as_millis() as u64,
        total_tests: results.len(),
        passed_tests,
        failed_tests: results.len().saturating_sub(passed_tests),
        measured_calls: measured.len(),
        missing_gas_calls: missing.len(),
        gas_total_sum,
        gas_compute_sum,
        gas_resource_sum,
        gas_storage_sum,
        measured,
        missing,
    };

    if let Err(e) = fs::create_dir_all(output_dir()) {
        eprintln!("[GasReport] Failed to create output dir: {}", e);
        std::process::exit(1);
    }

    let json_path = output_dir().join("contract_call_gas_report.json");
    let md_path = output_dir().join("contract_call_gas_report.md");

    let json_body = match serde_json::to_string_pretty(&report) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[GasReport] JSON encode failed: {}", e);
            std::process::exit(1);
        }
    };

    if let Err(e) = fs::write(&json_path, json_body) {
        eprintln!("[GasReport] Failed to write JSON report: {}", e);
        std::process::exit(1);
    }

    if let Err(e) = fs::write(&md_path, render_markdown(&report)) {
        eprintln!("[GasReport] Failed to write Markdown report: {}", e);
        std::process::exit(1);
    }

    println!(
        "[GasReport] Wrote {} measured rows to {} and {}",
        report.measured_calls,
        json_path.display(),
        md_path.display()
    );
}
