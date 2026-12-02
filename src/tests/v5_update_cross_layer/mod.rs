use crate::testing::*;
use field::Address;
use sys::Account;

const PASSWORD: &str = "123457";
const ADMIN_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const ATTACKER_PASSWORD: &str = "v5_update_auth_attacker";
const FEE: &str = "1:248";
const GAS: u8 = 96;

pub fn register(registry: &mut TestRegistry) {
    register_update_storage_migration(registry);
    register_update_selector_change(registry);
    register_update_callback_version(registry);
    register_abst_update_version(registry);
    register_update_sameblock_call(registry);
    register_update_fail_rollback(registry);
    register_update_auth(registry);
    register_update_abst_permit(registry);
    register_update_callback_sameblock(registry);
}

fn meta(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Contract,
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

fn trigger_payable_hac(contract_key: &str, zhu: u64) -> TestStep {
    call(
        contract_key,
        &format!("transfer_hac_to(address_ptr(1), zhu_to_hac({}))", zhu),
    )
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

fn update(contract_key: &str, new_contract_name: &str, description: &str) -> TestStep {
    TestStep::UpdateContract {
        description: description.to_string(),
        contract_key: contract_key.to_string(),
        new_contract_name: new_contract_name.to_string(),
        gas_max: Some(GAS),
    }
}

fn update_with_signer(
    password: &str,
    contract_key: &str,
    new_contract_name: &str,
    description: &str,
) -> TestStep {
    TestStep::UpdateContractWithSigner {
        description: description.to_string(),
        password: password.to_string(),
        contract_key: contract_key.to_string(),
        new_contract_name: new_contract_name.to_string(),
        gas_max: Some(GAS),
    }
}

fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test account");
    Address::from(*acc.address()).to_readable()
}

fn sandbox(contract_key: &str, function: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Sandbox {}.{}", contract_key, function),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn read_key(contract_key: &str, key: &str) -> TestStep {
    sandbox(
        contract_key,
        "read",
        &format!("0x{}:bytes", hex::encode(key.as_bytes())),
    )
}

fn return_eq(expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Return equals {}", expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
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

fn recent_txs_mined(count: usize, same_block: bool, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::RecentTxsMined { count, same_block },
    }
}

fn submitted_txs_in_block_order(offsets_from_end: Vec<usize>, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::SubmittedTxsInBlockOrder {
            offsets_from_end,
            block_height: None,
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

fn tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn update_contract_source(name: &str, version: u64, callback_marker: &str) -> String {
    simple_contract(
        name,
        &format!(
            r#"
abstract PayableHAC(from_addr: address, amount: bytes) {{
    self.put("callback_marker", "{callback_marker}")
    return 0
}}

abstract Change() {{
    return 0
}}

function put(k: bytes, v: bytes) -> u64 {{
    var old = storage_load(k)
    if old is nil {{
        storage_new(k, v, 100)
    }} else {{
        storage_edit(k, v)
    }}
    return 0
}}

function external ircode seed() -> u64 {{
    self.put("reserve", "v1-reserve")
    self.put("share", "v1-share")
    return 1
}}

function external ircode migrate() -> u64 {{
    var old = storage_load("reserve")
    if old is nil {{
        return 0
    }}
    self.put("reserve_v2", old ++ "|migrated")
    return 1
}}

function external ircode read(k: bytes) -> bytes {{
    var v = storage_load(k)
    if v is nil {{
        return ""
    }}
    return v
}}

function external ircode version() -> u64 {{
    return {version}
}}

function external ircode selector_probe() -> u64 {{
    return {version} + 100
}}
"#,
        ),
    )
}

fn selector_v1() -> String {
    simple_contract(
        "V5UpdateSelector",
        r#"
abstract Change() { return 0 }
function external ircode version() -> u64 { return 1 }
function external ircode selector_probe() -> u64 { return 101 }
function external ircode legacy_only() -> u64 { return 11 }
"#,
    )
}

fn selector_v2() -> String {
    simple_contract(
        "V5UpdateSelectorV2",
        r#"
abstract Change() { return 0 }
function external ircode version() -> u64 { return 2 }
function external ircode selector_probe() -> u64 { return 202 }
function external ircode new_only() -> u64 { return 22 }
"#,
    )
}

fn sameblock_v1() -> String {
    simple_contract(
        "V5UpdateSameBlock",
        r#"
abstract Change() { return 0 }

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode version() -> u64 { return 1 }

function external ircode sameblock_call() -> u64 {
    self.put("sameblock_marker", "v1-call")
    return 1
}

function external ircode read_marker() -> bytes {
    var v = storage_load("sameblock_marker")
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn sameblock_v2() -> String {
    simple_contract(
        "V5UpdateSameBlockV2",
        r#"
abstract Change() { return 0 }

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode version() -> u64 { return 2 }

function external ircode sameblock_call() -> u64 {
    self.put("sameblock_marker", "v2-call")
    return 2
}

function external ircode read_marker() -> bytes {
    var v = storage_load("sameblock_marker")
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn fail_rollback_v1() -> String {
    simple_contract(
        "V5UpdateFailRollback",
        r#"
abstract Change() { return 0 }

function put(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil {
        storage_new(k, v, 100)
    } else {
        storage_edit(k, v)
    }
    return 0
}

function external ircode seed() -> u64 {
    self.put("reserve", "v1-reserve")
    return 1
}

function external ircode version() -> u64 { return 1 }

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn fail_rollback_v2_bad_change() -> String {
    simple_contract(
        "V5UpdateFailRollbackV2",
        r#"
abstract Change() {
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

function external ircode version() -> u64 { return 2 }

function external ircode fail_after_update() -> u64 {
    self.put("update_phase", "dirty")
    throw 2
}

function external ircode read(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn auth_v1() -> String {
    simple_contract(
        "V5UpdateAuth",
        &format!(
            r#"
abstract Change() {{
    assert tx_main_addr() == ({ADMIN_ADDR} as address)
    return 0
}}

function external ircode version() -> u64 {{ return 1 }}
"#,
        ),
    )
}

fn auth_v2() -> String {
    simple_contract(
        "V5UpdateAuthV2",
        r#"
abstract Change() { return 0 }
function external ircode version() -> u64 { return 2 }
"#,
    )
}

fn abst_permit_v1() -> String {
    simple_contract(
        "V5UpdateAbstPermit",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    self.put("funded", "seen")
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    self.put("permit_attempt", "v1")
    return 1
}

abstract Change() { return 0 }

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
    if v is nil { return "" }
    return v
}

function external ircode version() -> u64 { return 1 }
"#,
    )
}

fn abst_permit_v2() -> String {
    simple_contract(
        "V5UpdateAbstPermitV2",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    self.put("funded", "seen")
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    self.put("permit_allowed", "v2")
    return 0
}

abstract Change() { return 0 }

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
    if v is nil { return "" }
    return v
}

function external ircode version() -> u64 { return 2 }
"#,
    )
}

fn register_update_storage_migration(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateStorage");
    steps.push(call("V5UpdateStorage", "C.seed()"));
    steps.push(mint("Mint V5UpdateStorage seed"));
    steps.push(tx_success("Seed tx succeeded"));
    steps.push(drain("Drain V5UpdateStorage seed"));
    steps.push(sandbox("V5UpdateStorage", "read", "0x72657365727665:bytes"));
    steps.push(return_contains("v1-reserve"));
    steps.push(update(
        "V5UpdateStorage",
        "V5UpdateStorageV2",
        "Update storage contract to V2",
    ));
    steps.push(mint("Mint V5UpdateStorage update"));
    steps.push(tx_success("Update tx succeeded"));
    steps.push(drain("Drain V5UpdateStorage update"));
    steps.push(sandbox("V5UpdateStorage", "version", ""));
    steps.push(return_eq("2"));
    steps.push(sandbox("V5UpdateStorage", "read", "0x7368617265:bytes"));
    steps.push(return_contains("v1-share"));
    steps.push(call("V5UpdateStorage", "C.migrate()"));
    steps.push(mint("Mint V5UpdateStorage migration"));
    steps.push(tx_success("Migration tx succeeded"));
    steps.push(drain("Drain V5UpdateStorage migration"));
    steps.push(sandbox(
        "V5UpdateStorage",
        "read",
        "0x726573657276655f7632:bytes",
    ));
    steps.push(return_contains("migrated"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.STORAGE.MIGRATION.1",
            "Update preserves and migrates storage",
            "V1 writes reserve/share, V2 reads old keys and writes a migrated reserve_v2 key at the same address.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source(
                "V5UpdateStorage",
                &update_contract_source("V5UpdateStorage", 1, "v1"),
            ),
            make_contract_source(
                "V5UpdateStorageV2",
                &update_contract_source("V5UpdateStorageV2", 2, "v2"),
            ),
        ],
        steps,
    }));
}

fn register_update_selector_change(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateSelector");
    steps.push(sandbox("V5UpdateSelector", "selector_probe", ""));
    steps.push(return_eq("101"));
    steps.push(update(
        "V5UpdateSelector",
        "V5UpdateSelectorV2",
        "Update selector contract to V2",
    ));
    steps.push(mint("Mint V5UpdateSelector update"));
    steps.push(tx_success("Selector update tx succeeded"));
    steps.push(drain("Drain V5UpdateSelector update"));
    steps.push(sandbox("V5UpdateSelector", "version", ""));
    steps.push(return_eq("2"));
    steps.push(sandbox("V5UpdateSelector", "selector_probe", ""));
    steps.push(return_eq("202"));
    steps.push(sandbox("V5UpdateSelector", "new_only", ""));
    steps.push(return_eq("22"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.SELECTOR.CHANGE.1",
            "Update selector dispatch changes to V2",
            "After update, selector_probe and new_only resolve against the V2 code at the original address.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5UpdateSelector", &selector_v1()),
            make_contract_source("V5UpdateSelectorV2", &selector_v2()),
        ],
        steps,
    }));
}

fn register_update_callback_version(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateCallback");
    steps.push(trigger_payable_hac("V5UpdateCallback", 10));
    steps.push(mint("Mint V1 callback trigger"));
    steps.push(tx_success("V1 callback tx succeeded"));
    steps.push(drain("Drain V1 callback trigger"));
    steps.push(sandbox(
        "V5UpdateCallback",
        "read",
        "0x63616c6c6261636b5f6d61726b6572:bytes",
    ));
    steps.push(return_contains("v1"));
    steps.push(update(
        "V5UpdateCallback",
        "V5UpdateCallbackV2",
        "Update callback contract to V2",
    ));
    steps.push(mint("Mint callback update"));
    steps.push(tx_success("Callback update tx succeeded"));
    steps.push(drain("Drain callback update"));
    steps.push(trigger_payable_hac("V5UpdateCallback", 11));
    steps.push(mint("Mint V2 callback trigger"));
    steps.push(tx_success("V2 callback tx succeeded"));
    steps.push(drain("Drain V2 callback trigger"));
    steps.push(sandbox(
        "V5UpdateCallback",
        "read",
        "0x63616c6c6261636b5f6d61726b6572:bytes",
    ));
    steps.push(return_contains("v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.CALLBACK.VERSION.1",
            "Updated callback version is active",
            "PayableHAC writes v1 before update and v2 after update at the same contract address.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source(
                "V5UpdateCallback",
                &update_contract_source("V5UpdateCallback", 1, "v1"),
            ),
            make_contract_source(
                "V5UpdateCallbackV2",
                &update_contract_source("V5UpdateCallbackV2", 2, "v2"),
            ),
        ],
        steps,
    }));
}

fn register_abst_update_version(registry: &mut TestRegistry) {
    let mut steps = deploy("V5AbstUpdateVersion");
    steps.push(trigger_payable_hac("V5AbstUpdateVersion", 10));
    steps.push(mint("Mint V1 ABST callback trigger"));
    steps.push(tx_success("V1 ABST callback tx succeeded"));
    steps.push(drain("Drain V1 ABST callback trigger"));
    steps.push(sandbox(
        "V5AbstUpdateVersion",
        "read",
        "0x63616c6c6261636b5f6d61726b6572:bytes",
    ));
    steps.push(return_contains("v1"));
    steps.push(update(
        "V5AbstUpdateVersion",
        "V5AbstUpdateVersionV2",
        "Update ABST callback contract to V2",
    ));
    steps.push(mint("Mint ABST callback update"));
    steps.push(tx_success("ABST callback update tx succeeded"));
    steps.push(drain("Drain ABST callback update"));
    steps.push(sandbox("V5AbstUpdateVersion", "version", ""));
    steps.push(return_eq("2"));
    steps.push(trigger_payable_hac("V5AbstUpdateVersion", 11));
    steps.push(mint("Mint V2 ABST callback trigger"));
    steps.push(tx_success("V2 ABST callback tx succeeded"));
    steps.push(drain("Drain V2 ABST callback trigger"));
    steps.push(sandbox(
        "V5AbstUpdateVersion",
        "read",
        "0x63616c6c6261636b5f6d61726b6572:bytes",
    ));
    steps.push(return_contains("v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.ABST.UPDATE.VERSION.1",
            "ABST callback dispatch follows updated code",
            "A PayableHAC callback writes a V1 marker before ContractUpdate, then writes a V2 marker after update at the same address.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source(
                "V5AbstUpdateVersion",
                &update_contract_source("V5AbstUpdateVersion", 1, "v1"),
            ),
            make_contract_source(
                "V5AbstUpdateVersionV2",
                &update_contract_source("V5AbstUpdateVersionV2", 2, "v2"),
            ),
        ],
        steps,
    }));
}

fn register_update_sameblock_call(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateSameBlock");
    steps.push(sandbox("V5UpdateSameBlock", "version", ""));
    steps.push(return_eq("1"));
    steps.push(update(
        "V5UpdateSameBlock",
        "V5UpdateSameBlockV2",
        "Submit same-block update to V2",
    ));
    steps.push(call("V5UpdateSameBlock", "C.sameblock_call()"));
    steps.push(mint("Mint V5 same-block update+call"));
    steps.push(recent_txs_mined(
        2,
        true,
        "Verify update and call mined in one block",
    ));
    steps.push(submitted_txs_in_block_order(
        vec![1, 0],
        "Verify update transaction is before same-block call",
    ));
    steps.push(drain("Drain V5 same-block update+call"));
    steps.push(sandbox("V5UpdateSameBlock", "version", ""));
    steps.push(return_eq("2"));
    steps.push(sandbox("V5UpdateSameBlock", "read_marker", ""));
    steps.push(return_contains("v2-call"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.SAMEBLOCK.CALL.1",
            "Same-block update and call obey block order",
            "Submits ContractUpdate and a same-selector call before one mint; debug block order must place update before call, and the call must write the V2 marker.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5UpdateSameBlock", &sameblock_v1()),
            make_contract_source("V5UpdateSameBlockV2", &sameblock_v2()),
        ],
        steps,
    }));
}

fn register_update_fail_rollback(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateFailRollback");
    steps.push(call("V5UpdateFailRollback", "C.seed()"));
    steps.push(mint("Mint fail-rollback seed"));
    steps.push(tx_success("Seed before failed update succeeded"));
    steps.push(drain("Drain fail-rollback seed"));
    steps.push(sandbox("V5UpdateFailRollback", "version", ""));
    steps.push(return_eq("1"));
    steps.push(sandbox(
        "V5UpdateFailRollback",
        "read",
        "0x72657365727665:bytes",
    ));
    steps.push(return_contains("v1-reserve"));
    steps.push(update(
        "V5UpdateFailRollback",
        "V5UpdateFailRollbackV2",
        "Update to V2 containing failing migration entry",
    ));
    steps.push(mint("Mint fail-rollback update"));
    steps.push(tx_success(
        "Update to V2 succeeded before failing migration",
    ));
    steps.push(drain("Drain fail-rollback update"));
    steps.push(sandbox("V5UpdateFailRollback", "version", ""));
    steps.push(return_eq("2"));
    steps.push(expect_step_failure(
        "Run V2 migration entry that writes then fails",
        call("V5UpdateFailRollback", "C.fail_after_update()"),
    ));
    steps.push(drain("Drain after failed migration"));
    steps.push(sandbox("V5UpdateFailRollback", "version", ""));
    steps.push(return_eq("2"));
    steps.push(sandbox(
        "V5UpdateFailRollback",
        "read",
        "0x72657365727665:bytes",
    ));
    steps.push(return_contains("v1-reserve"));
    steps.push(sandbox(
        "V5UpdateFailRollback",
        "read",
        "0x7570646174655f7068617365:bytes",
    ));
    steps.push(return_eq(""));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.FAIL.ROLLBACK.1",
            "Failed post-update migration rolls back storage",
            "After ContractUpdate succeeds, a V2 migration entry writes a marker and fails; the failed migration tx must keep V2 code active, preserve V1 storage, and roll back the marker.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5UpdateFailRollback", &fail_rollback_v1()),
            make_contract_source("V5UpdateFailRollbackV2", &fail_rollback_v2_bad_change()),
        ],
        steps,
    }));
}

fn register_update_auth(registry: &mut TestRegistry) {
    let attacker = addr(ATTACKER_PASSWORD);
    let mut steps = deploy("V5UpdateAuth");
    steps.push(sandbox("V5UpdateAuth", "version", ""));
    steps.push(return_eq("1"));
    steps.push(expect_step_failure(
        "Non-admin update is rejected by V1 Change hook",
        update_with_signer(
            ATTACKER_PASSWORD,
            "V5UpdateAuth",
            "V5UpdateAuthV2",
            &format!("Attempt update with non-admin signer {attacker}"),
        ),
    ));
    steps.push(drain("Drain after rejected non-admin update"));
    steps.push(sandbox("V5UpdateAuth", "version", ""));
    steps.push(return_eq("1"));
    steps.push(update_with_signer(
        PASSWORD,
        "V5UpdateAuth",
        "V5UpdateAuthV2",
        "Admin signer updates contract to V2",
    ));
    steps.push(mint("Mint admin update"));
    steps.push(tx_success("Admin update tx succeeded"));
    steps.push(drain("Drain after admin update"));
    steps.push(sandbox("V5UpdateAuth", "version", ""));
    steps.push(return_eq("2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.AUTH.1",
            "ContractUpdate authorization is enforced by Change hook",
            "A V1 Change hook permits only the admin tx_main_addr; a non-admin update must fail and leave V1 active, while the admin update succeeds.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5UpdateAuth", &auth_v1()),
            make_contract_source("V5UpdateAuthV2", &auth_v2()),
        ],
        steps,
    }));
}

fn register_update_abst_permit(registry: &mut TestRegistry) {
    let mut steps = deploy("V5UpdateAbstPermit");
    steps.push(call(
        "V5UpdateAbstPermit",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(100))",
    ));
    steps.push(mint("Mint V5UpdateAbstPermit funding"));
    steps.push(tx_success("Funding tx succeeded"));
    steps.push(drain("Drain V5UpdateAbstPermit funding"));
    steps.push(read_key("V5UpdateAbstPermit", "funded"));
    steps.push(return_contains("seen"));
    steps.push(expect_step_failure(
        "V1 PermitHAC reject prevents old transfer-out from entering txpool",
        call(
            "V5UpdateAbstPermit",
            "transfer_hac_from(address_ptr(1), zhu_to_hac(5))",
        ),
    ));
    steps.push(drain("Drain after rejected V1 Permit transfer"));
    steps.push(sandbox("V5UpdateAbstPermit", "version", ""));
    steps.push(return_eq("1"));
    steps.push(read_key("V5UpdateAbstPermit", "permit_attempt"));
    steps.push(return_eq(""));
    steps.push(update(
        "V5UpdateAbstPermit",
        "V5UpdateAbstPermitV2",
        "Update PermitHAC policy from V1 reject to V2 allow",
    ));
    steps.push(mint("Mint V5UpdateAbstPermit update"));
    steps.push(tx_success("Permit update tx succeeded"));
    steps.push(drain("Drain V5UpdateAbstPermit update"));
    steps.push(sandbox("V5UpdateAbstPermit", "version", ""));
    steps.push(return_eq("2"));
    steps.push(call(
        "V5UpdateAbstPermit",
        "transfer_hac_from(address_ptr(1), zhu_to_hac(5))",
    ));
    steps.push(mint("Mint V2 Permit transfer-out"));
    steps.push(tx_success("V2 Permit transfer-out tx succeeded"));
    steps.push(drain("Drain V2 Permit transfer-out"));
    steps.push(read_key("V5UpdateAbstPermit", "permit_allowed"));
    steps.push(return_contains("v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.UPDATE.ABST.PERMIT.1",
            "ContractUpdate cannot bypass PermitHAC restrictions",
            "V1 rejects PermitHAC transfer-out before it can become pending; after ContractUpdate, the same address executes V2 PermitHAC and only then allows transfer-out.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V5UpdateAbstPermit", &abst_permit_v1()),
            make_contract_source("V5UpdateAbstPermitV2", &abst_permit_v2()),
        ],
        steps,
    }));
}

fn register_update_callback_sameblock(registry: &mut TestRegistry) {
    let mut steps = deploy("V5XUpdateCallbackSameBlock");
    steps.push(sandbox("V5XUpdateCallbackSameBlock", "version", ""));
    steps.push(return_eq("1"));
    steps.push(update(
        "V5XUpdateCallbackSameBlock",
        "V5XUpdateCallbackSameBlockV2",
        "Submit same-block callback update to V2",
    ));
    steps.push(trigger_payable_hac("V5XUpdateCallbackSameBlock", 12));
    steps.push(mint("Mint same-block update+callback trigger"));
    steps.push(recent_txs_mined(
        2,
        true,
        "Verify update and callback trigger mined in one block",
    ));
    steps.push(submitted_txs_in_block_order(
        vec![1, 0],
        "Verify update transaction is before callback trigger",
    ));
    steps.push(drain("Drain same-block update+callback"));
    steps.push(sandbox("V5XUpdateCallbackSameBlock", "version", ""));
    steps.push(return_eq("2"));
    steps.push(read_key("V5XUpdateCallbackSameBlock", "callback_marker"));
    steps.push(return_contains("v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.X.UPDATE_CALLBACK_SAMEBLOCK.1",
            "Same-block update chooses callback version by block order",
            "Submits ContractUpdate and a PayableHAC trigger before one mint; debug block order must place update first, and the callback marker must be written by V2.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source(
                "V5XUpdateCallbackSameBlock",
                &update_contract_source("V5XUpdateCallbackSameBlock", 1, "v1"),
            ),
            make_contract_source(
                "V5XUpdateCallbackSameBlockV2",
                &update_contract_source("V5XUpdateCallbackSameBlockV2", 2, "v2"),
            ),
        ],
        steps,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 9] = [
        "V5.UPDATE.STORAGE.MIGRATION.1",
        "V5.UPDATE.SELECTOR.CHANGE.1",
        "V5.UPDATE.CALLBACK.VERSION.1",
        "V5.ABST.UPDATE.VERSION.1",
        "V5.UPDATE.SAMEBLOCK.CALL.1",
        "V5.UPDATE.FAIL.ROLLBACK.1",
        "V5.UPDATE.AUTH.1",
        "V5.UPDATE.ABST.PERMIT.1",
        "V5.X.UPDATE_CALLBACK_SAMEBLOCK.1",
    ];

    #[test]
    fn registers_executable_v5_update_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }

    #[test]
    fn update_contract_sources_compile() {
        for (name, src) in [
            (
                "update_v1",
                update_contract_source("V5UpdateCompileV1", 1, "v1"),
            ),
            (
                "update_v2",
                update_contract_source("V5UpdateCompileV2", 2, "v2"),
            ),
            ("selector_v1", selector_v1()),
            ("selector_v2", selector_v2()),
            ("sameblock_v1", sameblock_v1()),
            ("sameblock_v2", sameblock_v2()),
            ("fail_rollback_v1", fail_rollback_v1()),
            ("fail_rollback_v2", fail_rollback_v2_bad_change()),
            ("auth_v1", auth_v1()),
            ("auth_v2", auth_v2()),
            ("abst_permit_v1", abst_permit_v1()),
            ("abst_permit_v2", abst_permit_v2()),
        ] {
            assert!(
                crate::testing::compile_fitsh_contract(&src).is_ok(),
                "{name}"
            );
        }
    }
}
