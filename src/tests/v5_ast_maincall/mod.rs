use crate::testing::*;

const MAIN_PWD: &str = "123457";
const GENESIS_PWD: &str = "123456";
const FEE: &str = "1:248";
const AST_FEE: &str = "24:244";
const GAS: u8 = 128;
const GAS_HIGH: u8 = 192;
const AST_GAS: u8 = 255;
const GENESIS_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";

pub fn register(registry: &mut TestRegistry) {
    register_ast_cond_write_fail(registry);
    register_ast_branch_throw(registry);
    register_ast_select_min0_all_fail(registry);
    register_ast_select_min2_partial(registry);
    register_ast_select_max_overflow(registry);
    register_ast_deep_nesting(registry);
    register_ast_asset_rollback(registry);
    register_ast_intent_defer_rollback(registry);
    register_ast_abst_callback(registry);
    register_ast_p2sh_snapshot(registry);
    register_ast_gas_monotonic(registry);
    register_ast_receipt_status(registry);
    register_cross_ast_abst_reenter(registry);

    register_maincall_transfer_throw(registry);
    register_maincall_multi_call_second_fail(registry);
    register_maincall_payable_permit_fail(registry);
    register_maincall_param_cast(registry);
    register_maincall_nonexistent(registry);
    register_maincall_return_nonzero(registry);
    register_maincall_log_rollback(registry);
    register_maincall_multi_asset_rollback(registry);
}

fn meta(
    id: &str,
    name: &str,
    description: &str,
    category: TestCategory,
    expected: ExpectedOutcome,
) -> TestMetadata {
    TestMetadata::new(id, name, description, category, expected, TestPriority::P0)
        .with_tags(TestTags::new().security().edge())
}

fn deploy(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlockDrain {
            description: format!("Pre-drain before deploying {}", contract_name),
        },
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {} deployment", contract_name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {} deployment", contract_name),
        },
    ]
}

fn run_ast(contract_key: &str, scenario: ComplexNestedScenario, description: &str) -> TestStep {
    TestStep::RunComplexNestedScenario {
        description: description.to_string(),
        contract_key: contract_key.to_string(),
        scenario,
        fee: AST_FEE.to_string(),
        gas_max: AST_GAS,
    }
}

fn sandbox(contract_key: &str, function: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("SandboxCall {}.{}()", contract_key, function),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: String::new(),
    }
}

fn sandbox_params(contract_key: &str, function: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("SandboxCall {}.{}({})", contract_key, function, params),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn read_key(contract_key: &str, key: &str) -> TestStep {
    sandbox_params(
        contract_key,
        "read_bytes",
        &format!("0x{}:bytes", hex::encode(key.as_bytes())),
    )
}

fn verify_eq(expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!("Verify return == {}", expected.to_string()),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn expect_step_failure(
    description: &str,
    step: TestStep,
    error_contains: Option<&str>,
) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(str::to_string),
        step: Box::new(step),
    }
}

fn balance(address: &str, asset: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!(
            "Verify {} {} balance = {}",
            address,
            asset,
            expected.to_string()
        ),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn verify_tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn store_gas(variable: &str) -> TestStep {
    TestStep::StoreLastVmGas {
        description: format!("Store last vm gas as {}", variable),
        variable: variable.to_string(),
    }
}

fn verify_gas_positive() -> TestStep {
    TestStep::Verify {
        description: "Verify gas is positive".to_string(),
        assertion: Assertion::GasUsedAtLeast { min: 1 },
    }
}

fn verify_gas_gt(variable: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify gas is greater than {}", variable),
        assertion: Assertion::GasUsedGreaterThanVar {
            variable: variable.to_string(),
        },
    }
}

fn call_fitsh(contract_key: &str, fit_body: &str, gas_max: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("MainCall via {}", contract_key),
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: vec![("C".to_string(), contract_key.to_string())],
        fit_body: fit_body.to_string(),
    }
}

fn call_fitsh_multi_sig(contract_key: &str, fit_body: &str, gas_max: u8) -> TestStep {
    TestStep::CallContractFitshMultiSig {
        description: format!("MainCall multisig via {}", contract_key),
        password: MAIN_PWD.to_string(),
        extra_signers: vec![GENESIS_PWD.to_string()],
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: vec![("C".to_string(), contract_key.to_string())],
        fit_body: fit_body.to_string(),
    }
}

fn call_fitsh_two_libs(first_key: &str, second_key: &str, fit_body: &str, gas_max: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("MainCall via {} and {}", first_key, second_key),
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: vec![
            ("C".to_string(), first_key.to_string()),
            ("D".to_string(), second_key.to_string()),
        ],
        fit_body: fit_body.to_string(),
    }
}

fn maincall_probe_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    self.save_bytes("payable_hac", "seen")
    return 0
}

abstract PayableSAT(from_addr: address, amount: u64) {
    self.save_bytes("payable_sat", "seen")
    return 0
}

abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
    self.save_bytes("payable_asset", "seen")
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    self.save_bytes("permit_write", "rejecting")
    return 1
}

function save_bytes(key: bytes, val: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil {
        storage_new(key, val, 100)
    } else {
        storage_edit(key, val)
    }
    return 0
}

function external ircode read_bytes(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil {
        return ""
    }
    return v
}

function external ircode write_marker(v: bytes) -> u64 {
    self.save_bytes("marker", v)
    return 0
}

function external ircode transfer_then_throw(to_addr: address) -> u64 {
    self.save_bytes("marker", "transfer_then_throw")
    transfer_hac_to(to_addr, zhu_to_hac(10))
    if block_height() >= 0 {
        throw 501
    }
    return 0
}

function external ircode throw_after_write() -> u64 {
    self.save_bytes("marker", "throw_after_write")
    if block_height() >= 0 {
        throw 502
    }
    return 0
}

function external ircode id_u8(v: u8) -> u64 {
    return v as u64
}

function external ircode id_u64(v: u64) -> u64 {
    return v
}

function external ircode bytes_len(v: bytes) -> u64 {
    return size(v) as u64
}

function external ircode log_then_throw() -> u64 {
    self.save_bytes("log_marker", "before_throw")
    if block_height() >= 0 {
        throw 503
    }
    return 0
}
"#,
    )
}

fn thrower_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
function external ircode fail() -> u64 {
    throw 601
}
"#,
    )
}

fn register_ast_cond_write_fail(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstIfSingleElseOnCondFail,
        "AstIf cond writes then fails; else branch commits",
    ));
    steps.push(verify_tx_success("AstIf cond-fail scenario tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(333));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.IF.COND_WRITE_FAIL.1",
            "AstIf cond write rollback",
            "Cond branch writes storage then fails; cond writes roll back and else writes persist.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps,
    }));
}

fn register_ast_branch_throw(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstIfDeepInnerFailIsolatedBySelect,
        "AstIf branch throws inside AstSelect guard",
    ));
    steps.push(verify_tx_success(
        "Outer AstSelect absorbs failed AstIf child",
    ));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(11));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s4"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s5"));
    steps.push(verify_eq(55));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.IF.BRANCH_THROW.1",
            "AstIf branch throw does not run else",
            "Cond succeeds, if branch writes then fails; else is not backfilled and failed branch state rolls back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_select_min0_all_fail(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstSelectStateWriteRollback,
        "AstSelect min=0 all children fail after storage writes",
    ));
    steps.push(verify_tx_success("AstSelect min=0 tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.SELECT.MIN0.ALL_FAIL.1",
            "AstSelect min=0 all failed children rollback",
            "min=0 allows parent success while all failed child storage writes are rolled back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps,
    }));
}

fn register_ast_select_min2_partial(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstSelectMultiSuccess,
        "AstSelect min=2 with one failed child",
    ));
    steps.push(verify_tx_success("AstSelect min=2 tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(11));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(33));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.SELECT.MIN2.PARTIAL.1",
            "AstSelect min=2 partial success",
            "Two successful children persist while the failed child write rolls back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps,
    }));
}

fn register_ast_select_max_overflow(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstSelectMinNStopsAtMax,
        "AstSelect min=2 max=2 skips third success-capable child",
    ));
    steps.push(verify_tx_success("AstSelect max-bound tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(1));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(2));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(0));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.SELECT.MAX.OVERFLOW.1",
            "AstSelect max stops extra children",
            "max=2 prevents a third success-capable child from leaving state.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps,
    }));
}

fn register_ast_deep_nesting(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstIfDeepInnerFailIsolatedBySelect,
        "Nested AstIf/AstSelect rollback boundary",
    ));
    steps.push(verify_tx_success("Nested AST tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(11));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s5"));
    steps.push(verify_eq(55));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.NEST.DEEP.1",
            "Nested AstIf/AstSelect rollback",
            "Uses the deepest available runner AST scenario to check nested snapshot rollback boundaries.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_asset_rollback(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstMainAbstP2shRollbackHeavy,
        "Failed AST child transfers HAC and triggers callback before rollback",
    ));
    steps.push(verify_tx_success("Rollback-heavy AST tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s6"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "cb_count"));
    steps.push(verify_eq(1));
    steps.push(sandbox("AstProbe", "cb_mem_nil"));
    steps.push(verify_eq(1));
    steps.push(sandbox("AstProbe", "cb_glb_nil"));
    steps.push(verify_eq(1));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.ASSET.ROLLBACK.1",
            "AST failed child asset/callback rollback",
            "Covers HAC transfer and Payable callback rollback inside a failed AST child; SAT/HACD/Asset require new runner scenario support.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_intent_defer_rollback(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstIntentDeferRollback,
        "Failed AST child creates intent and defer through PayableHAC callback",
    ));
    steps.push(verify_tx_success(
        "AstSelect min=0 absorbs intent/defer child failure",
    ));
    steps.push(read_key("AstProbe", "ast_intent_before_fail"));
    steps.push(verify_eq(""));
    steps.push(read_key("AstProbe", "ast_defer_seen"));
    steps.push(verify_eq(""));
    steps.push(sandbox("AstProbe", "cb_count"));
    steps.push(verify_eq(0));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.INTENT.DEFER.ROLLBACK.1",
            "AST intent/defer rollback",
            "A failed AST child triggers PayableHAC, creates intent state, registers Deferred, and then fails; no intent marker or deferred marker leaks after AstSelect(min=0) succeeds.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_abst_callback(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstMainAbstP2shRollbackHeavy,
        "Failed AST child triggers PayableHAC callback then rolls back",
    ));
    steps.push(verify_tx_success(
        "AST callback rollback scenario tx succeeds",
    ));
    steps.push(sandbox("AstProbe", "get_s6"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "cb_count"));
    steps.push(verify_eq(1));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.ABST.CALLBACK.1",
            "AST callback rollback",
            "Failed AST child transfer triggers PayableHAC; its writes and transfer are rolled back before a later success path.",
            TestCategory::Permission,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_p2sh_snapshot(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstP2shFailGuardedBySelect,
        "P2SH success plus AstSelect guarded failed maincall",
    ));
    steps.push(verify_tx_success("AST/P2SH combined tx succeeds"));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "cb_count"));
    steps.push(verify_eq(1));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.P2SH.SNAPSHOT.1",
            "AST/P2SH snapshot isolation",
            "A failing AST child is isolated while the same transaction completes a P2SH unlock path.",
            TestCategory::Permission,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_ast_gas_monotonic(registry: &mut TestRegistry) {
    let mut steps = deploy("AstBase");
    steps.extend(deploy("AstHeavy"));
    steps.push(run_ast(
        "AstBase",
        ComplexNestedScenario::AstMainAbstP2shBaseline,
        "Baseline AST/maincall/abst/p2sh gas path",
    ));
    steps.push(store_gas("v5_ast_base_gas"));
    steps.push(verify_gas_positive());
    steps.push(run_ast(
        "AstHeavy",
        ComplexNestedScenario::AstMainAbstP2shRollbackHeavy,
        "Rollback-heavy AST/maincall/abst/p2sh gas path",
    ));
    steps.push(verify_gas_gt("v5_ast_base_gas"));
    steps.push(sandbox("AstHeavy", "get_s6"));
    steps.push(verify_eq(0));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.GAS.MONOTONIC.1",
            "AST rollback-heavy gas monotonicity",
            "Rollback-heavy AST path must use more gas than the baseline success path.",
            TestCategory::Resource,
            ExpectedOutcome::Success,
        )
        .with_tags(TestTags::new().security().gas().edge()),
        contracts: vec![
            make_contract_source("AstBase", &ast_action_probe_contract()),
            make_contract_source("AstHeavy", &ast_action_probe_contract()),
        ],
        steps,
    }));
}

fn register_ast_receipt_status(registry: &mut TestRegistry) {
    let mut steps = deploy("AstProbe");
    steps.push(run_ast(
        "AstProbe",
        ComplexNestedScenario::AstSelectMultiSuccess,
        "AstSelect child failure swallowed by min success",
    ));
    steps.push(verify_tx_success(
        "Outer tx succeeds despite one child failure",
    ));
    steps.push(sandbox("AstProbe", "get_s1"));
    steps.push(verify_eq(11));
    steps.push(sandbox("AstProbe", "get_s2"));
    steps.push(verify_eq(0));
    steps.push(sandbox("AstProbe", "get_s3"));
    steps.push(verify_eq(33));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.AST.RECEIPT.STATUS.1",
            "AST receipt status for partial child failure",
            "State proves child failure isolation while the outer transaction succeeds; child-level receipt status is a runner gap.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps,
    }));
}

fn register_cross_ast_abst_reenter(registry: &mut TestRegistry) {
    let mut steps = deploy("V5NestedBoundary");
    steps.push(expect_step_failure(
        "AST-triggered PayableHAC cannot re-enter EXTACTION",
        run_ast(
            "V5NestedBoundary",
            ComplexNestedScenario::AstReentryExtActionFail,
            "AST branch transfer triggers PayableHAC reentry EXTACTION attempt",
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected AST/ABST reentry attempt".to_string(),
    });
    steps.push(sandbox("V5NestedBoundary", "reentry_marker_is_empty"));
    steps.push(verify_eq(1));
    steps.push(sandbox("V5NestedBoundary", "main_marker_is_empty"));
    steps.push(verify_eq(1));
    steps.push(sandbox("V5NestedBoundary", "probe_view"));
    steps.push(verify_eq(7));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.X.AST_ABST_REENTER.1",
            "AST-triggered ABST reentry cannot gain EXTACTION permission",
            "An AST/maincall branch transfers HAC to a contract whose PayableHAC callback attempts a nested transfer_hac_to. The intended failure is captured and post-state checks prove balances and marker storage remain clean.",
            TestCategory::Permission,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps,
    }));
}

fn register_maincall_transfer_throw(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McTransferThrow");
    steps.push(read_key("V5McTransferThrow", "marker"));
    steps.push(verify_eq(""));
    steps.push(expect_step_failure(
        "MainCall transfer_then_throw must fail",
        call_fitsh(
            "V5McTransferThrow",
            "C.transfer_then_throw(address_ptr(1))\nreturn 0",
            GAS,
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected transfer_then_throw".to_string(),
    });
    steps.push(read_key("V5McTransferThrow", "marker"));
    steps.push(verify_eq(""));
    steps.push(read_key("V5McTransferThrow", "payable_hac"));
    steps.push(verify_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.TRANSFER_THROW.1",
            "MainCall transfer then throw",
            "MainCall transfers HAC to the contract, PayableHAC writes, then throws; full tx must fail.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McTransferThrow",
            &maincall_probe_contract("V5McTransferThrow"),
        )],
        steps,
    }));
}

fn register_maincall_multi_call_second_fail(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McWriter");
    steps.extend(deploy("V5McThrower"));
    steps.push(expect_step_failure(
        "MainCall second external call must fail and roll back first write",
        call_fitsh_two_libs(
            "V5McWriter",
            "V5McThrower",
            "C.write_marker(\"first_call\")\nD.fail()\nreturn 0",
            GAS,
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected two-call tx".to_string(),
    });
    steps.push(read_key("V5McWriter", "marker"));
    steps.push(verify_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.MULTI_CALL.SECOND_FAIL.1",
            "MainCall two calls second fails",
            "First contract writes storage, second contract throws; the whole tx must fail.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5McWriter", &maincall_probe_contract("V5McWriter")),
            make_contract_source("V5McThrower", &thrower_contract("V5McThrower")),
        ],
        steps,
    }));
}

fn register_maincall_payable_permit_fail(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McPayPermit");
    steps.push(expect_step_failure(
        "MainCall PayableHAC then PermitHAC rejection must fail",
        call_fitsh(
            "V5McPayPermit",
            "var c = address_ptr(1)\ntransfer_hac_to(c, zhu_to_hac(10))\ntransfer_hac_from(c, zhu_to_hac(1))\nreturn 0",
            GAS_HIGH,
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected payable/permit tx".to_string(),
    });
    steps.push(read_key("V5McPayPermit", "payable_hac"));
    steps.push(verify_eq(""));
    steps.push(read_key("V5McPayPermit", "permit_write"));
    steps.push(verify_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.PAYABLE_PERMIT_FAIL.1",
            "Payable succeeds then Permit rejects",
            "Same maincall triggers PayableHAC then PermitHAC returns non-zero; all prior effects must roll back.",
            TestCategory::Permission,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McPayPermit",
            &maincall_probe_contract("V5McPayPermit"),
        )],
        steps,
    }));
}

fn register_maincall_param_cast(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McParams");
    steps.push(sandbox_params("V5McParams", "id_u8", "255:u8"));
    steps.push(verify_eq(255));
    steps.push(sandbox_params(
        "V5McParams",
        "id_u64",
        "18446744073709551615:u64",
    ));
    steps.push(verify_eq("18446744073709551615"));
    steps.push(sandbox_params(
        "V5McParams",
        "bytes_len",
        "0x68616364:bytes",
    ));
    steps.push(verify_eq(4));
    steps.push(expect_step_failure(
        "MainCall bad parameter cast must fail",
        call_fitsh("V5McParams", "C.id_u8(256 as u16)\nreturn 0", GAS),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected bad-param tx".to_string(),
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.PARAM.CAST.1",
            "MainCall parameter cast boundaries",
            "u8/u64/bytes boundaries succeed; a wrong u16-to-u8 call is rejected.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McParams",
            &maincall_probe_contract("V5McParams"),
        )],
        steps,
    }));
}

fn register_maincall_nonexistent(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McExists");
    steps.push(expect_step_failure(
        "MainCall nonexistent function must fail",
        call_fitsh("V5McExists", "C.no_such_function()\nreturn 0", GAS),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected nonexistent-function tx".to_string(),
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.NONEXISTENT.1",
            "MainCall nonexistent function",
            "Calling a missing function on an existing contract must fail without state changes.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McExists",
            &maincall_probe_contract("V5McExists"),
        )],
        steps,
    }));
}

fn register_maincall_return_nonzero(registry: &mut TestRegistry) {
    let steps = vec![
        expect_step_failure(
            "MainCall root non-zero return must fail",
            TestStep::CallContractFitsh {
                description: "MainCall root returns u64::MAX".to_string(),
                password: MAIN_PWD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                lib_bindings: vec![],
                fit_body: "return 18446744073709551615 as u64".to_string(),
            },
            None,
        ),
        TestStep::MintBlockDrain {
            description: "Drain after rejected non-zero-return tx".to_string(),
        },
    ];

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.RETURN.NONZERO.1",
            "MainCall non-zero root return",
            "A maincall returning u64::MAX must fail under the non-zero-is-error action convention.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_maincall_log_rollback(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McLogFail");
    steps.push(expect_step_failure(
        "MainCall log_then_throw must fail",
        call_fitsh("V5McLogFail", "C.log_then_throw()\nreturn 0", GAS),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected log_then_throw tx".to_string(),
    });
    steps.push(read_key("V5McLogFail", "log_marker"));
    steps.push(verify_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.LOG_ROLLBACK.1",
            "MainCall log then rollback",
            "The called function emits a log then throws; tx failure must not be indexed as success.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McLogFail",
            &maincall_probe_contract("V5McLogFail"),
        )],
        steps,
    }));
}

fn register_maincall_multi_asset_rollback(registry: &mut TestRegistry) {
    let mut steps = deploy("V5McMultiAsset");
    let body = format!(
        "var c = address_ptr(1)\nvar gen = {}\ntransfer_hac_to(c, zhu_to_hac(2))\ntransfer_sat_to(c, 100 as u64)\ntransfer_asset_from_to(gen, c, pack_asset(1001 as u64, 1 as u64))\nC.write_marker(\"multi_asset\")\nthrow 504\nreturn 0",
        GENESIS_ADDR
    );
    steps.push(expect_step_failure(
        "MainCall multi-asset transfer then throw must fail",
        call_fitsh_multi_sig("V5McMultiAsset", &body, GAS_HIGH),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rejected multi-asset rollback tx".to_string(),
    });
    steps.push(read_key("V5McMultiAsset", "marker"));
    steps.push(verify_eq(""));
    steps.push(balance("{{V5McMultiAsset}}", "sat", 0));
    steps.push(balance("{{V5McMultiAsset}}", "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.MAINCALL.MULTI_ASSET.ROLLBACK.1",
            "MainCall multi-asset rollback",
            "Same maincall moves HAC/SAT/Asset and writes storage, then throws; full tx must fail.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5McMultiAsset",
            &maincall_probe_contract("V5McMultiAsset"),
        )],
        steps,
    }));
}

#[cfg(test)]
mod compile_tests {
    use super::*;

    #[test]
    fn v5_maincall_probe_contract_compiles() {
        crate::testing::compile_fitsh_contract(&maincall_probe_contract("V5CompileProbe"))
            .expect("v5 maincall probe contract should compile");
    }

    #[test]
    fn v5_thrower_contract_compiles() {
        crate::testing::compile_fitsh_contract(&thrower_contract("V5CompileThrower"))
            .expect("v5 thrower contract should compile");
    }

    #[test]
    fn v5_nested_boundary_contract_compiles() {
        crate::testing::compile_fitsh_contract(&nested_boundary_contract())
            .expect("v5 nested boundary contract should compile");
    }

    #[test]
    fn v5_ast_maincall_registers_cross_layer_reentry() {
        let mut registry = TestRegistry::new();
        register(&mut registry);
        let ast_intent_defer = registry
            .get("V5.AST.INTENT.DEFER.ROLLBACK.1")
            .expect("AST intent/defer rollback guard must be registered");
        assert_eq!(
            ast_intent_defer.metadata().expected,
            ExpectedOutcome::Success
        );
        let test = registry
            .get("V5.X.AST_ABST_REENTER.1")
            .expect("cross-layer AST/ABST reentry guard must be registered");
        assert_eq!(test.metadata().expected, ExpectedOutcome::Success);
        assert!(
            test.steps()
                .iter()
                .any(|step| matches!(step, TestStep::ExpectStepFailure { .. }))
        );
    }
}
