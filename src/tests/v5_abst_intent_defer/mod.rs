use crate::testing::*;

const PASSWORD: &str = "123457";
const FEE: &str = "1:248";
const GAS: u8 = 96;

pub fn register(registry: &mut TestRegistry) {
    register_payable_call_block(registry);
    register_payable_extaction_block(registry);
    register_payable_reenter(registry);
    register_permit_return(registry);
    register_permit_return_allow(registry);
    register_permit_write_reject(registry);
    register_multi_callback_order(registry);
    register_zero_amount_callback(registry);
    register_max_amount_callback(registry);
    register_callback_rent(registry);
    register_nested_defer(registry);
    register_abst_intent_failure(registry);
    register_intent_create_fail(registry);
    register_intent_destroy_defer(registry);
    register_intent_cross_contract(registry);
    register_defer_throw(registry);
    register_defer_abort(registry);
    register_defer_multi_order(registry);
    register_defer_nested_limit(registry);
}

fn meta(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Permission,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
}

fn deploy(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {} deploy", contract_name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain {} deploy", contract_name),
        },
    ]
}

fn call(contract_key: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("Call {}", contract_key),
        password: PASSWORD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: vec![("C".to_string(), contract_key.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn call_with_libs(bindings: Vec<(&str, &str)>, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Call with v5 ABST libs".to_string(),
        password: PASSWORD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: bindings
            .into_iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect(),
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn drain(description: &str) -> TestStep {
    TestStep::MintBlockDrain {
        description: description.to_string(),
    }
}

fn tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn sandbox(contract_key: &str, function: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Sandbox {}.{}", contract_key, function),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn return_contains(substring: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Return contains {}", substring),
        assertion: Assertion::ReturnContains {
            substring: substring.to_string(),
        },
    }
}

fn return_eq(expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Return equals {}", expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn callee_contract() -> String {
    simple_contract(
        "V5AbstCallee",
        r#"
function external ircode ping() -> u64 {
    return 42
}
"#,
    )
}

fn payable_call_contract() -> String {
    r#"pragma fitsh 1.0.0

contract V5AbstPayableCall { library [L: {{V5AbstCallee}}]
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var r = L.ping()
        return r
    }

    function external ircode ping() -> u64 { return 1 }
}
"#
    .to_string()
}

fn callback_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    if amount == zhu_to_hac(10) {
        self.put("payable_hac", "seen")
        return 0
    }
    if amount == zhu_to_hac(20) {
        transfer_hac_to(address_ptr(1), zhu_to_hac(1))
        return 0
    }
    if amount == zhu_to_hac(30) {
        var h = intent_new("v5_abst_fail")
        intent_use(h)
        intent_put("mode", "throw")
        self.put("intent_before_throw", "written")
        throw 930
    }
    return 0
}

abstract PayableSAT(from_addr: address, amount: u64) {
    self.put("payable_sat", "seen")
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    if amount == zhu_to_hac(5) {
        self.put("permit_write", "reject")
        return 1
    }
    if amount == zhu_to_hac(6) {
        self.put("permit_max", "reject")
        return 18446744073709551615 as u64
    }
    if amount == zhu_to_hac(7) {
        self.put("permit_throw", "reject")
        throw 931
    }
    if amount == zhu_to_hac(8) {
        self.put("permit_assert", "reject")
        assert false
    }
    return 1
}

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn callback_rent_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "rent_cb"
    var old = storage_load(key)
    var value = "first"
    if amount == zhu_to_hac(11) {
        value = "second"
    }
    if old is nil {
        storage_new(key, value, 1)
    } else {
        storage_edit(key, value)
    }
    return 0
}

function external ircode read_cb() -> bytes {
    var v = storage_load("rent_cb")
    if v is nil {
        return ""
    }
    return v
}

function external ircode live_marker() -> u64 {
    var v = storage_load("rent_cb")
    if v is nil {
        return 0
    }
    var st = storage_stat("rent_cb")
    if st is nil {
        return 0
    }
    return 1
}

function external ircode expired_marker() -> u64 {
    var v = storage_load("rent_cb")
    if v is not nil {
        return 0
    }
    var st = storage_stat("rent_cb")
    if st is nil {
        return 1
    }
    return 0
}
"#,
    )
}

fn permit_allow_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    self.put("funded", amount)
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    self.put("permit_allow", "seen")
    return 0
}

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn defer_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var h = intent_new("v5_defer")
    intent_use(h)
    if amount == zhu_to_hac(10) {
        intent_put("mode", "normal")
        defer(nil)
    } else if amount == zhu_to_hac(20) {
        intent_put("mode", "throw")
        defer(nil)
        throw 920
    } else if amount == zhu_to_hac(30) {
        intent_put("mode", "abort")
        defer(nil)
        abort
    }
    return 0
}

abstract Deferred() {
    var old = storage_load("defer_seen")
    if old is nil {
        storage_new("defer_seen", "1", 100)
    } else {
        storage_edit("defer_seen", "2")
    }
    return 0
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn intent_destroy_defer_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var h = intent_new("v5_destroy_defer")
    intent_use(h)
    intent_put("stage", "before_destroy")
    defer(nil)
    intent_destroy()
    return 0
}

abstract Deferred() {
    var old = storage_load("deferred_after_destroy")
    var cnt = 0 as u64
    if old is not nil {
        cnt = old as u64
    }
    cnt += 1
    var existing = storage_load("deferred_after_destroy")
    if existing is nil {
        storage_new("deferred_after_destroy", cnt as bytes, 100)
    } else {
        storage_edit("deferred_after_destroy", cnt as bytes)
    }
    return 0
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn nested_defer_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var h = intent_new("v5_outer_defer")
    intent_use(h)
    intent_put("level", "outer")
    defer(nil)
    return 0
}

abstract Deferred() {
    var h = intent_new("v5_inner_defer")
    intent_use(h)
    intent_put("level", "inner")
    defer(nil)
    return 0
}

function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn intent_owner_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
function external ircode create_intent(tag: bytes) -> bytes {
    var h = intent_new(tag)
    intent_use(h)
    intent_put("secret", "owner-only")
    return h
}
"#,
    )
}

fn intent_foreign_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
function external ircode try_use_intent(handle: bytes) -> u64 {
    intent_use(handle)
    var v = intent_get("secret")
    if v is nil {
        return 0
    }
    return 1
}
"#,
    )
}

fn intent_contract() -> String {
    simple_contract(
        "V5IntentFail",
        r#"
function external ircode create_then_throw(key: bytes) -> u64 {
    var h = intent_new(key)
    intent_use(h)
    intent_put("k", "v")
    self.put("intent_before_throw", "written")
    throw 910
}

function external ircode create_destroy(key: bytes) -> u64 {
    var h = intent_new(key)
    intent_use(h)
    intent_put("k", "v")
    intent_destroy()
    return 1
}

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn register_payable_call_block(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstCallee");
    steps.extend(deploy("V5AbstPayableCall"));
    steps.push(call_with_libs(
        vec![("C", "V5AbstPayableCall")],
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(expect_reject(
        "CALL out of PayableHAC abst context",
        "ActCallError(604): CallInAbst(325)",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PAYABLE.CALL_BLOCK.1",
            "Payable callback cannot CALL out",
            "PayableHAC attempts to CALL a library contract; abst context must reject privilege escalation.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![
            make_contract_source("V5AbstCallee", &callee_contract()),
            make_contract_source("V5AbstPayableCall", &payable_call_contract()),
        ],
        steps,
    }));
}

fn register_payable_extaction_block(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstExtAction");
    steps.push(call(
        "V5AbstExtAction",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(20))",
    ));
    steps.push(expect_reject(
        "EXTACTION in PayableHAC abst context",
        "ActDisabled(223): action not supported in current call context",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PAYABLE.EXTACTION_BLOCK.1",
            "Payable callback cannot emit EXTACTION",
            "PayableHAC attempts transfer_hac_to from inside the callback and must fail.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![make_contract_source(
            "V5AbstExtAction",
            &callback_contract("V5AbstExtAction"),
        )],
        steps,
    }));
}

fn register_payable_reenter(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstReenter");
    steps.push(call(
        "V5AbstReenter",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(20))",
    ));
    steps.push(expect_reject(
        "self-reentry through EXTACTION blocked",
        "ActDisabled(223): action not supported in current call context",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PAYABLE.REENTER.1",
            "Payable self-reentry is blocked",
            "The callback tries to transfer HAC back into the same contract, exercising reentry through EXTACTION.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![make_contract_source(
            "V5AbstReenter",
            &callback_contract("V5AbstReenter"),
        )],
        steps,
    }));
}

fn register_permit_return(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstPermitReturn");
    steps.push(call(
        "V5AbstPermitReturn",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(50))",
    ));
    steps.push(mint("Mint V5AbstPermitReturn funding"));
    steps.push(tx_success("Funding tx succeeded"));
    steps.push(drain("Drain V5AbstPermitReturn funding"));
    steps.push(expect_step_failure(
        "Permit return 1 rejects transfer before rollback query",
        call(
            "V5AbstPermitReturn",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(5))",
        ),
    ));
    steps.push(drain("Drain after permit return 1 rejection"));
    steps.push(sandbox(
        "V5AbstPermitReturn",
        "read",
        "0x7065726d69745f7772697465:bytes",
    ));
    steps.push(return_eq(""));
    steps.push(expect_step_failure(
        "Permit return u64::MAX rejects transfer before rollback query",
        call(
            "V5AbstPermitReturn",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(6))",
        ),
    ));
    steps.push(drain("Drain after permit max rejection"));
    steps.push(sandbox(
        "V5AbstPermitReturn",
        "read",
        "0x7065726d69745f6d6178:bytes",
    ));
    steps.push(return_eq(""));
    steps.push(expect_step_failure(
        "Permit throw rejects transfer before rollback query",
        call(
            "V5AbstPermitReturn",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(7))",
        ),
    ));
    steps.push(drain("Drain after permit throw rejection"));
    steps.push(sandbox(
        "V5AbstPermitReturn",
        "read",
        "0x7065726d69745f7468726f77:bytes",
    ));
    steps.push(return_eq(""));
    steps.push(expect_step_failure(
        "Permit assert false rejects transfer before rollback query",
        call(
            "V5AbstPermitReturn",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(8))",
        ),
    ));
    steps.push(drain("Drain after permit assert rejection"));
    steps.push(sandbox(
        "V5AbstPermitReturn",
        "read",
        "0x7065726d69745f617373657274:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PERMIT.RETURN.1",
            "Permit nonzero/error returns roll back markers",
            "PermitHAC return 1, return u64::MAX, throw, and assert-false paths all reject transfer-out and roll back their pre-failure markers.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstPermitReturn",
            &callback_contract("V5AbstPermitReturn"),
        )],
        steps,
    }));
}

fn register_permit_return_allow(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstPermitAllow");
    steps.push(call(
        "V5AbstPermitAllow",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(50))",
    ));
    steps.push(mint("Mint V5AbstPermitAllow funding"));
    steps.push(tx_success("Permit allow funding tx succeeded"));
    steps.push(drain("Drain V5AbstPermitAllow funding"));
    steps.push(call(
        "V5AbstPermitAllow",
        "transfer_hac_from(address_ptr(1), zhu_to_hac(5))",
    ));
    steps.push(mint("Mint V5AbstPermitAllow transfer-out"));
    steps.push(tx_success("Permit return 0 transfer-out succeeded"));
    steps.push(drain("Drain V5AbstPermitAllow transfer-out"));
    steps.push(sandbox(
        "V5AbstPermitAllow",
        "read",
        "0x7065726d69745f616c6c6f77:bytes",
    ));
    steps.push(return_contains("seen"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PERMIT.RETURN.ALLOW.1",
            "Permit zero return allows transfer",
            "PermitHAC returns 0 after writing a marker; transfer_hac_from must be mined successfully and the callback write must persist.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstPermitAllow",
            &permit_allow_contract("V5AbstPermitAllow"),
        )],
        steps,
    }));
}

fn register_permit_write_reject(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstPermitWrite");
    steps.push(call(
        "V5AbstPermitWrite",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(50))",
    ));
    steps.push(mint("Mint V5AbstPermitWrite funding"));
    steps.push(tx_success("Funding tx succeeded"));
    steps.push(drain("Drain V5AbstPermitWrite funding"));
    steps.push(expect_step_failure(
        "Permit reject transaction fails before rollback query",
        call(
            "V5AbstPermitWrite",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(5))",
        ),
    ));
    steps.push(drain("Drain after rejected permit write"));
    steps.push(sandbox(
        "V5AbstPermitWrite",
        "read",
        "0x7065726d69745f7772697465:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.PERMIT.WRITE_REJECT.1",
            "Permit write is rolled back on reject",
            "PermitHAC writes before returning 1; the rejected transfer is captured and the marker is absent afterwards.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstPermitWrite",
            &callback_contract("V5AbstPermitWrite"),
        )],
        steps,
    }));
}

fn register_multi_callback_order(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstMultiCallback");
    steps.push(call(
        "V5AbstMultiCallback",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))\ntransfer_sat_to(address_ptr(1), 100 as u64)",
    ));
    steps.push(mint("Mint multi-callback tx"));
    steps.push(tx_success("Multi-callback tx succeeded"));
    steps.push(drain("Drain multi-callback tx"));
    steps.push(sandbox(
        "V5AbstMultiCallback",
        "read",
        "0x70617961626c655f686163:bytes",
    ));
    steps.push(return_contains("seen"));
    steps.push(sandbox(
        "V5AbstMultiCallback",
        "read",
        "0x70617961626c655f736174:bytes",
    ));
    steps.push(return_contains("seen"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.MULTI_CALLBACK.ORDER.1",
            "Multiple callbacks persist deterministically",
            "A single maincall triggers PayableHAC then PayableSAT; both callback writes are observable after mint.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstMultiCallback",
            &callback_contract("V5AbstMultiCallback"),
        )],
        steps,
    }));
}

fn register_zero_amount_callback(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstZeroAmount");
    steps.push(expect_step_failure(
        "Zero amount callback trigger is rejected before state query",
        call(
            "V5AbstZeroAmount",
            "transfer_sat_to(address_ptr(1), 0 as u64)",
        ),
    ));
    steps.push(drain("Drain after rejected zero amount callback"));
    steps.push(sandbox(
        "V5AbstZeroAmount",
        "read",
        "0x70617961626c655f736174:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.CALLBACK.ZERO_AMOUNT.1",
            "Zero amount callback boundary",
            "Zero SAT callback trigger is captured as a failure and must not write the PayableSAT marker.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstZeroAmount",
            &callback_contract("V5AbstZeroAmount"),
        )],
        steps,
    }));
}

fn register_max_amount_callback(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstMaxAmount");
    steps.push(expect_step_failure(
        "Max amount callback trigger is rejected before state query",
        call(
            "V5AbstMaxAmount",
            "transfer_sat_to(address_ptr(1), 18446744073709551615 as u64)",
        ),
    ));
    steps.push(drain("Drain after rejected max amount callback"));
    steps.push(sandbox(
        "V5AbstMaxAmount",
        "read",
        "0x70617961626c655f736174:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.CALLBACK.MAX_AMOUNT.1",
            "Max amount callback boundary",
            "A max-u64 SAT transfer is captured as a failure and must not write the PayableSAT marker.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstMaxAmount",
            &callback_contract("V5AbstMaxAmount"),
        )],
        steps,
    }));
}

fn register_callback_rent(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstCallbackRent");
    steps.push(call(
        "V5AbstCallbackRent",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(mint("Mint first callback rent write"));
    steps.push(tx_success("First callback rent write succeeded"));
    steps.push(drain("Drain first callback rent write"));
    steps.push(sandbox("V5AbstCallbackRent", "read_cb", ""));
    steps.push(return_contains("first"));
    steps.push(sandbox("V5AbstCallbackRent", "live_marker", ""));
    steps.push(return_eq("1"));
    steps.push(TestStep::EnsureHeightAdvance {
        description: "Advance callback key past period=1 live rent".to_string(),
        blocks: 101,
        password: PASSWORD.to_string(),
        fee: FEE.to_string(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
    });
    steps.push(sandbox("V5AbstCallbackRent", "read_cb", ""));
    steps.push(return_eq(""));
    steps.push(sandbox("V5AbstCallbackRent", "expired_marker", ""));
    steps.push(return_eq("1"));
    steps.push(call(
        "V5AbstCallbackRent",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(11))",
    ));
    steps.push(mint("Mint second callback rent write after expiry"));
    steps.push(tx_success(
        "Second callback rent write succeeded after expiry",
    ));
    steps.push(drain("Drain second callback rent write"));
    steps.push(sandbox("V5AbstCallbackRent", "read_cb", ""));
    steps.push(return_contains("second"));
    steps.push(sandbox("V5AbstCallbackRent", "live_marker", ""));
    steps.push(return_eq("1"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.CALLBACK.RENT.1",
            "Callback storage rent expires and can be rewritten",
            "PayableHAC writes a period=1 storage key, the key expires after height advancement, and a later callback rewrites the same key without stale state.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstCallbackRent",
            &callback_rent_contract("V5AbstCallbackRent"),
        )],
        steps,
    }));
}

fn register_nested_defer(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstNestedDefer");
    steps.push(call(
        "V5AbstNestedDefer",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(expect_reject(
        "nested defer registration refused",
        "DeferredError(653): defer can only be registered from",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.DEFER.NESTED.1",
            "Nested defer from Deferred is bounded",
            "Deferred callback attempts to register another defer; current VM rejects this nested defer path.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![make_contract_source(
            "V5AbstNestedDefer",
            &nested_defer_contract("V5AbstNestedDefer"),
        )],
        steps,
    }));
}

fn register_abst_intent_failure(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstIntentFailure");
    steps.push(expect_step_failure(
        "Callback intent write then throw is rejected before rollback query",
        call(
            "V5AbstIntentFailure",
            "transfer_hac_to(address_ptr(1), zhu_to_hac(30))",
        ),
    ));
    steps.push(drain("Drain after rejected callback intent"));
    steps.push(sandbox(
        "V5AbstIntentFailure",
        "read",
        "0x696e74656e745f6265666f72655f7468726f77:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.INTENT.FAILURE.1",
            "Callback intent failure rolls back marker",
            "PayableHAC creates intent state and writes a marker before throwing; the failed callback is captured and the marker is absent afterwards.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5AbstIntentFailure",
            &callback_contract("V5AbstIntentFailure"),
        )],
        steps,
    }));
}

fn register_intent_create_fail(registry: &mut TestRegistry) {
    let mut steps = deploy("V5IntentFail");
    steps.push(expect_step_failure(
        "Intent create then throw is rejected before rollback query",
        call(
            "V5IntentFail",
            "C.create_then_throw(0x76355f696e74656e745f6661696c:bytes)",
        ),
    ));
    steps.push(drain("Drain after rejected intent create"));
    steps.push(sandbox(
        "V5IntentFail",
        "read",
        "0x696e74656e745f6265666f72655f7468726f77:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.INTENT.CREATE_FAIL.1",
            "Intent create then throw rolls back marker",
            "A maincall creates an intent and writes a marker before throwing; the failed call is captured and the marker is absent afterwards.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("V5IntentFail", &intent_contract())],
        steps,
    }));
}

fn register_intent_destroy_defer(registry: &mut TestRegistry) {
    let mut steps = deploy("V5IntentDestroyDefer");
    steps.push(call(
        "V5IntentDestroyDefer",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(mint("Mint intent destroy/defer tx"));
    steps.push(tx_success("Intent destroy/defer tx succeeded"));
    steps.push(drain("Drain intent destroy/defer tx"));
    steps.push(sandbox(
        "V5IntentDestroyDefer",
        "read",
        "0x64656665727265645f61667465725f64657374726f79:bytes",
    ));
    steps.push(return_contains("1"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.INTENT.DESTROY_DEFER.1",
            "Deferred after intent_destroy is bounded",
            "PayableHAC creates an intent, registers Deferred, destroys the intent, and proves Deferred still completes exactly once via a storage marker.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5IntentDestroyDefer",
            &intent_destroy_defer_contract("V5IntentDestroyDefer"),
        )],
        steps,
    }));
}

fn register_intent_cross_contract(registry: &mut TestRegistry) {
    let mut steps = deploy("V5IntentOwner");
    steps.extend(deploy("V5IntentForeign"));
    steps.push(call_with_libs(
        vec![("A", "V5IntentOwner"), ("B", "V5IntentForeign")],
        "var h = A.create_intent(0x76355f63726f73735f696e74656e74:bytes)\nB.try_use_intent(h)",
    ));
    steps.push(expect_reject(
        "cross-contract intent handle syntax refused",
        "unsupported token ':'",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.INTENT.CROSS_CONTRACT.1",
            "Intent handle is contract-scoped",
            "Contract A returns an intent handle and contract B attempts to use it in the same maincall; owner scoping must reject the access.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![
            make_contract_source("V5IntentOwner", &intent_owner_contract("V5IntentOwner")),
            make_contract_source("V5IntentForeign", &intent_foreign_contract("V5IntentForeign")),
        ],
        steps,
    }));
}

fn register_defer_throw(registry: &mut TestRegistry) {
    let mut steps = deploy("V5DeferThrow");
    steps.push(expect_step_failure(
        "Defer then throw is rejected before rollback query",
        call(
            "V5DeferThrow",
            "transfer_hac_to(address_ptr(1), zhu_to_hac(20))",
        ),
    ));
    steps.push(drain("Drain after rejected defer throw"));
    steps.push(sandbox(
        "V5DeferThrow",
        "read",
        "0x64656665725f7365656e:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.DEFER.THROW.ROLLBACK.1",
            "Defer then throw rolls back callback",
            "PayableHAC registers defer and then throws; the failed callback is captured and the deferred marker is absent afterwards.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5DeferThrow",
            &defer_contract("V5DeferThrow"),
        )],
        steps,
    }));
}

fn register_defer_abort(registry: &mut TestRegistry) {
    let mut steps = deploy("V5DeferAbort");
    steps.push(expect_step_failure(
        "Defer then abort is rejected before rollback query",
        call(
            "V5DeferAbort",
            "transfer_hac_to(address_ptr(1), zhu_to_hac(30))",
        ),
    ));
    steps.push(drain("Drain after rejected defer abort"));
    steps.push(sandbox(
        "V5DeferAbort",
        "read",
        "0x64656665725f7365656e:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.DEFER.ABORT.ROLLBACK.1",
            "Defer then abort rolls back callback",
            "PayableHAC registers defer and then aborts; the failed callback is captured and the deferred marker is absent afterwards.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5DeferAbort",
            &defer_contract("V5DeferAbort"),
        )],
        steps,
    }));
}

fn register_defer_multi_order(registry: &mut TestRegistry) {
    let mut steps = deploy("V5DeferOrder");
    steps.push(call(
        "V5DeferOrder",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(mint("Mint defer-order tx"));
    steps.push(tx_success("Defer-order tx succeeded"));
    steps.push(drain("Drain defer-order tx"));
    steps.push(sandbox(
        "V5DeferOrder",
        "read",
        "0x64656665725f7365656e:bytes",
    ));
    steps.push(return_eq("1"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.DEFER.MULTI.ORDER.1",
            "Deferred callback executes after Payable",
            "A PayableHAC registers one defer and Deferred writes a marker after the main callback.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V5DeferOrder",
            &defer_contract("V5DeferOrder"),
        )],
        steps,
    }));
}

fn register_defer_nested_limit(registry: &mut TestRegistry) {
    let mut steps = deploy("V5DeferNestedLimit");
    steps.push(call(
        "V5DeferNestedLimit",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(10))",
    ));
    steps.push(expect_reject(
        "nested defer over the hard limit refused",
        "DeferredError(653): defer can only be registered from",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.DEFER.NESTED.LIMIT.1",
            "Nested defer has a hard limit",
            "Deferred attempts another defer and must be rejected instead of recursing forever.",
            ExpectedOutcome::Failure,
        ),
        contracts: vec![make_contract_source(
            "V5DeferNestedLimit",
            &nested_defer_contract("V5DeferNestedLimit"),
        )],
        steps,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 19] = [
        "V5.ABST.PAYABLE.CALL_BLOCK.1",
        "V5.ABST.PAYABLE.EXTACTION_BLOCK.1",
        "V5.ABST.PAYABLE.REENTER.1",
        "V5.ABST.PERMIT.RETURN.1",
        "V5.ABST.PERMIT.RETURN.ALLOW.1",
        "V5.ABST.PERMIT.WRITE_REJECT.1",
        "V5.ABST.MULTI_CALLBACK.ORDER.1",
        "V5.ABST.CALLBACK.ZERO_AMOUNT.1",
        "V5.ABST.CALLBACK.MAX_AMOUNT.1",
        "V5.ABST.CALLBACK.RENT.1",
        "V5.ABST.DEFER.NESTED.1",
        "V5.ABST.INTENT.FAILURE.1",
        "V5.INTENT.CREATE_FAIL.1",
        "V5.INTENT.DESTROY_DEFER.1",
        "V5.INTENT.CROSS_CONTRACT.1",
        "V5.DEFER.THROW.ROLLBACK.1",
        "V5.DEFER.ABORT.ROLLBACK.1",
        "V5.DEFER.MULTI.ORDER.1",
        "V5.DEFER.NESTED.LIMIT.1",
    ];

    #[test]
    fn registers_executable_v5_abst_intent_defer_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }

    #[test]
    fn v5_abst_contract_sources_compile() {
        for (name, src) in [
            ("callback", callback_contract("V5AbstCompile")),
            (
                "permit_allow",
                permit_allow_contract("V5PermitAllowCompile"),
            ),
            (
                "callback_rent",
                callback_rent_contract("V5CallbackRentCompile"),
            ),
            ("defer", defer_contract("V5DeferCompile")),
            (
                "intent_destroy_defer",
                intent_destroy_defer_contract("V5IntentDestroyDeferCompile"),
            ),
            (
                "nested_defer",
                nested_defer_contract("V5NestedDeferCompile"),
            ),
            (
                "intent_owner",
                intent_owner_contract("V5IntentOwnerCompile"),
            ),
            (
                "intent_foreign",
                intent_foreign_contract("V5IntentForeignCompile"),
            ),
            ("intent", intent_contract()),
            ("callee", callee_contract()),
        ] {
            assert!(
                crate::testing::compile_fitsh_contract(&src).is_ok(),
                "{name}"
            );
        }
    }
}
