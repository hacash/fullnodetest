use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, RwLock};

use super::{ApiRequest, ApiResponse};
use crate::wire::Builder;
use crate::wire::curtimes;
use base::types::TxProtocol;
use field::{Address, Amount, Encode, Uint4};
use sys::Account;

use crate::testing::{TestRegistry, TestResult};
use crate::tests;

lazy_static::lazy_static! {
    static ref TEST_RESULTS: RwLock<HashMap<String, TestResult>> = RwLock::new(HashMap::new());
}
static TEST_REGISTRY: LazyLock<TestRegistry> = LazyLock::new(tests::create_registry);

static USER_NONCE_COUNTER: AtomicU32 = AtomicU32::new(1);

fn next_user_deploy_nonce() -> u32 {
    let mut random = [0u8; 4];
    let entropy = getrandom::fill(&mut random)
        .map(|_| u32::from_be_bytes(random))
        .unwrap_or_else(|_| curtimes() as u32);
    let seq = USER_NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    (entropy ^ seq.rotate_left(13) ^ 0x6A09_E667) | 0x4000_0000
}

pub fn init_registry() -> &'static TestRegistry {
    LazyLock::force(&TEST_REGISTRY)
}

pub fn set_test_results(results: Vec<TestResult>) {
    let mut stored = TEST_RESULTS.write().expect("test result lock");
    stored.clear();
    for result in results {
        stored.insert(result.metadata.id.clone(), result);
    }
}

fn json_error(message: &str) -> ApiResponse {
    ApiResponse::json(format!(
        r#"{{"ret":1,"err":{}}}"#,
        field::json_escape(message)
    ))
}

fn deploy_error(message: impl Into<String>) -> ApiResponse {
    ApiResponse::json(serde_json::json!({"success": false, "error": message.into()}).to_string())
}

pub(crate) fn status_response(_req: ApiRequest) -> ApiResponse {
    let count = TEST_REGISTRY.count();
    let result_count = TEST_RESULTS.read().expect("test result lock").len();
    ApiResponse::json(format!(
        r#"{{"ret":0,"tests":{},"results":{}}}"#,
        count, result_count
    ))
}

pub(crate) fn results_response(_req: ApiRequest) -> ApiResponse {
    let results = TEST_RESULTS.read().expect("test result lock");
    match serde_json::to_string(&*results) {
        Ok(body) => ApiResponse::json(format!(r#"{{"ret":0,"data":{body}}}"#)),
        Err(error) => json_error(&error.to_string()),
    }
}

pub(crate) fn clear_results_response(_req: ApiRequest) -> ApiResponse {
    TEST_RESULTS.write().expect("test result lock").clear();
    ApiResponse::json(r#"{"ret":0,"cleared":true}"#.to_owned())
}

#[derive(serde::Serialize)]
struct TestListResponse {
    tests: Vec<TestMetadataView>,
    results: HashMap<String, TestResultView>,
    statistics: TestStatisticsView,
}

#[derive(serde::Serialize)]
struct TestMetadataView {
    id: String,
    name: String,
    description: String,
    category: String,
    expected: String,
    priority: String,
    tags: TestTagsView,
    contracts: Vec<ContractView>,
    steps: Vec<serde_json::Value>,
}

#[derive(serde::Serialize)]
struct TestTagsView {
    security: bool,
    gas: bool,
    edge: bool,
}

#[derive(serde::Serialize)]
struct ContractView {
    name: String,
    fitsh_code: String,
}

#[derive(serde::Serialize)]
struct TestResultView {
    success: bool,
    actual_outcome: String,
    block_heights: Vec<u64>,
    error_message: Option<String>,
    execution_time_ms: u64,
    steps: Vec<serde_json::Value>,
}

#[derive(serde::Serialize, Default)]
struct TestStatisticsView {
    total: usize,
    passed: usize,
    failed: usize,
    pass_rate: f64,
}

fn metadata_view(test: &dyn crate::testing::TestCase) -> TestMetadataView {
    let meta = test.metadata();
    let contracts = test
        .contracts()
        .into_iter()
        .map(|c| ContractView {
            name: c.name,
            fitsh_code: c.fitsh_code,
        })
        .collect();
    let steps = test
        .steps()
        .into_iter()
        .map(|s| serde_json::to_value(s).unwrap_or(serde_json::Value::Null))
        .collect();
    TestMetadataView {
        id: meta.id,
        name: meta.name,
        description: meta.description,
        category: format!("{:?}", meta.category),
        expected: format!("{:?}", meta.expected),
        priority: format!("{:?}", meta.priority),
        tags: TestTagsView {
            security: meta.tags.security,
            gas: meta.tags.gas,
            edge: meta.tags.edge,
        },
        contracts,
        steps,
    }
}

fn result_view(result: &TestResult) -> TestResultView {
    TestResultView {
        success: result.success,
        actual_outcome: result.actual_outcome.as_str().to_owned(),
        block_heights: result.block_heights.clone(),
        error_message: result.error_message.clone(),
        execution_time_ms: result.execution_time_ms,
        steps: result
            .steps
            .iter()
            .map(|s| serde_json::to_value(s).unwrap_or(serde_json::Value::Null))
            .collect(),
    }
}

pub(crate) fn test_list_response(_req: ApiRequest) -> ApiResponse {
    let registry = init_registry();
    let tests = registry
        .all_tests()
        .into_iter()
        .map(metadata_view)
        .collect();
    let stored = TEST_RESULTS.read().expect("test result lock");
    let results: HashMap<_, _> = stored
        .iter()
        .map(|(id, result)| (id.clone(), result_view(result)))
        .collect();
    let mut statistics = TestStatisticsView {
        total: registry.count(),
        ..Default::default()
    };
    for result in stored.values() {
        if result.success {
            statistics.passed += 1;
        } else {
            statistics.failed += 1;
        }
    }
    statistics.pass_rate = if statistics.total == 0 {
        0.0
    } else {
        statistics.passed as f64 * 100.0 / statistics.total as f64
    };
    match serde_json::to_string(&TestListResponse {
        tests,
        results,
        statistics,
    }) {
        Ok(body) => ApiResponse::json(body),
        Err(error) => json_error(&error.to_string()),
    }
}

pub(crate) fn test_detail_response(req: ApiRequest) -> ApiResponse {
    let Some(test_id) = req.query("test_id").or_else(|| req.query("id")) else {
        return json_error("missing test_id query parameter");
    };
    let registry = init_registry();
    let body = registry.get(test_id).map(metadata_view).map_or_else(
        || "null".to_owned(),
        |view| serde_json::to_string(&view).unwrap(),
    );
    ApiResponse::json(body)
}

pub(crate) fn deploy_info_response(_req: ApiRequest) -> ApiResponse {
    let account = Account::create_by_password("123457").expect("built-in test account");
    let address = Address::from(*account.address());
    let api_base = crate::automation::config::local_api_base_from_ini(
        &crate::automation::config::resolve_config_path(),
    );
    let balance = reqwest::blocking::Client::builder()
        .no_proxy()
        .build()
        .ok()
        .and_then(|client| {
            client
                .get(format!(
                    "{}balance?address={}",
                    api_base,
                    address.to_readable()
                ))
                .send()
                .ok()
        })
        .and_then(|response| response.text().ok())
        .unwrap_or_else(|| "Query failed".to_owned());
    ApiResponse::json(
        serde_json::json!({
            "next_nonce": next_user_deploy_nonce(),
            "account_address": address.to_readable(),
            "account_balance": balance,
        })
        .to_string(),
    )
}

pub(crate) fn compile_deploy_response(req: ApiRequest) -> ApiResponse {
    let input: serde_json::Value = match serde_json::from_slice(&req.body) {
        Ok(value) => value,
        Err(error) => return deploy_error(format!("invalid JSON body: {}", error)),
    };
    let Some(code) = input.get("code").and_then(|v| v.as_str()) else {
        return deploy_error("missing code");
    };
    let nonce = next_user_deploy_nonce();
    let source = crate::testing::contracts::normalize_fitsh_source(code);
    let (contract_obj, _, _) = match vm::fitshc::compile(&source, &mainnet::params::address_policy()) {
        Ok(value) => value,
        Err(error) => return ApiResponse::json(serde_json::json!({"success":false,"error":format!("Compilation error: {:?}", error),"nonce":nonce}).to_string()),
    };
    let account = Account::create_by_password("123457").expect("built-in test account");
    let address = Address::from(*account.address());
    let fee = Amount::from("8:244").expect("valid deploy fee");
    let mut action = crate::wire::deploy_action();
    action.nonce = Uint4::from(nonce);
    action.contract = contract_obj.into_sto();
    let contract_size = action.contract.size();
    action.protocol_cost = crate::testing::runner::estimate_contract_protocol_cost_auto(
        &fee,
        Uint4::from(nonce),
        &field::BytesW2::default(),
        &action.contract,
    );
    let contract_address = vm::ContractAddress::calculate(
        &address,
        &Uint4::from(nonce),
        &mainnet::params::address_policy(),
    )
    .unwrap();
    let mut tx =
        Builder::standard_by(3, address, fee.clone(), curtimes()).expect("type-3 transaction");
    tx.push_action(mainnet::Action::ContractDeploy(action.clone()))
        .unwrap();
    tx.set_gas_max(64).expect("standard transaction");
    if let Err(error) = tx.fill_sign_account(&account, &mainnet::params::address_policy()) {
        return deploy_error(format!("signing failed: {}", error));
    }
    let tx = tx.build();
    ApiResponse::json(
        serde_json::json!({
            "success": true,
            "error": null,
            "tx_json": serde_json::json!({"hex": hex::encode(tx.encode())}).to_string(),
            "contract_address": contract_address.to_readable(),
            "deploy_fee": fee.to_fin_string(),
            "protocol_cost": action.protocol_cost.to_fin_string(),
            "nonce": nonce,
            "account_address": tx.main().to_readable(),
            "contract_size": contract_size,
        })
        .to_string(),
    )
}

pub(crate) fn submit_deploy_response(req: ApiRequest) -> ApiResponse {
    let input: serde_json::Value = match serde_json::from_slice(&req.body) {
        Ok(value) => value,
        Err(error) => return deploy_error(format!("invalid JSON body: {}", error)),
    };
    let Some(code) = input.get("code").and_then(|v| v.as_str()) else {
        return deploy_error("missing code");
    };
    let Some(nonce) = input
        .get("nonce")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
    else {
        return deploy_error("missing nonce");
    };
    let source = crate::testing::contracts::normalize_fitsh_source(code);
    let (contract_obj, _, _) =
        match vm::fitshc::compile(&source, &mainnet::params::address_policy()) {
            Ok(value) => value,
            Err(error) => return deploy_error(format!("compilation failed: {:?}", error)),
        };
    let account = Account::create_by_password("123457").expect("built-in test account");
    let address = Address::from(*account.address());
    let fee = Amount::from("8:244").expect("valid deploy fee");
    let mut action = crate::wire::deploy_action();
    action.nonce = Uint4::from(nonce);
    action.contract = contract_obj.into_sto();
    action.protocol_cost = crate::testing::runner::estimate_contract_protocol_cost_auto(
        &fee,
        Uint4::from(nonce),
        &field::BytesW2::default(),
        &action.contract,
    );
    let contract_address = vm::ContractAddress::calculate(
        &address,
        &Uint4::from(nonce),
        &mainnet::params::address_policy(),
    )
    .unwrap();
    let mut tx = Builder::standard_by(3, address, fee, curtimes()).expect("type-3 transaction");
    tx.push_action(mainnet::Action::ContractDeploy(action))
        .unwrap();
    tx.set_gas_max(64).expect("standard transaction");
    if let Err(error) = tx.fill_sign_account(&account, &mainnet::params::address_policy()) {
        return deploy_error(format!("signing failed: {}", error));
    }
    let tx = tx.build();
    let api_base = crate::automation::config::local_api_base_from_ini(
        &crate::automation::config::resolve_config_path(),
    );
    let client = match reqwest::blocking::Client::builder().no_proxy().build() {
        Ok(client) => client,
        Err(error) => return deploy_error(format!("HTTP client failed: {}", error)),
    };
    let submit = match client
        .post(format!(
            "{}submit/transaction?encoding=raw&only_insert_txpool=true",
            api_base
        ))
        .body(tx.encode())
        .send()
        .and_then(|response| response.text())
    {
        Ok(body) => body,
        Err(error) => return deploy_error(format!("submit failed: {}", error)),
    };
    let parsed: serde_json::Value = serde_json::from_str(&submit).unwrap_or_default();
    if parsed.get("ret").and_then(|v| v.as_i64()) == Some(1) || parsed.get("err").is_some() {
        return ApiResponse::json(serde_json::json!({"success":false,"error":submit,"contract_address":contract_address.to_readable()}).to_string());
    }
    let mint = crate::mining::mine_block(&api_base);
    let latest = client
        .get(format!("{}latest", api_base))
        .send()
        .and_then(|response| response.text())
        .unwrap_or_default();
    let block_height = serde_json::from_str::<serde_json::Value>(&latest)
        .ok()
        .and_then(|v| v.get("height").and_then(|h| h.as_u64()));
    let tx_id = parsed
        .get("data")
        .and_then(|v| v.get("id"))
        .or_else(|| parsed.get("id"))
        .and_then(|v| v.as_str());
    let (success, mint_error) = match &mint {
        Ok(_) => (true, serde_json::Value::Null),
        Err(e) => (false, serde_json::json!(e)),
    };
    ApiResponse::json(
        serde_json::json!({
            "success": success,
            "error": mint_error,
            "tx_id": tx_id,
            "block_height": block_height,
            "contract_address": contract_address.to_readable(),
        })
        .to_string(),
    )
}
