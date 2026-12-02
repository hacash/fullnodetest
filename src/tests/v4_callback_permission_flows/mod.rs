// The V4 callback-permission flows: real TestRunner cases via crate::testing::*.
// (the `focused` cfg scaffold was removed 2026-11-28; see
// backup-20261128/zombies/v4_callback_permission_flows_focused_scaffold.rs)

use crate::testing::*;

const MAIN_PASSWORD: &str = "123457";
const DEFAULT_FEE: &str = "1:248";
const DEFAULT_GAS: u8 = 96;
const UPDATE_GAS: u8 = 96;
const GENESIS_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";

fn sc(name: &str, body: &str) -> String {
    simple_contract(name, body)
}

fn put_bytes(key: &str, val: &str) -> String {
    format!(
        r#"
        var old = storage_load("{key}")
        if old is nil {{
            storage_new("{key}", "{val}", 100)
        }} else {{
            storage_edit("{key}", "{val}")
        }}
"#
    )
}

fn append_seq(symbol: &str) -> String {
    format!(
        r#"
        var seq_old = storage_load("seq")
        if seq_old is nil {{
            storage_new("seq", "{symbol}", 100)
        }} else {{
            storage_edit("seq", seq_old ++ "{symbol}")
        }}
"#
    )
}

fn read_bytes_fn(name: &str, key: &str) -> String {
    format!(
        r#"
    function external ircode {name}() -> bytes {{
        var v = storage_load("{key}")
        if v is nil {{
            return ""
        }}
        return v
    }}
"#
    )
}

fn read_flag_fn(name: &str, key: &str) -> String {
    format!(
        r#"
    function external ircode {name}() -> u64 {{
        var v = storage_load("{key}")
        if v is nil {{
            return 0
        }}
        return 1
    }}
"#
    )
}

fn v4_defi_pool_contract() -> String {
    sc(
        "V4CbDefiPool",
        r#"
    function external ircode deposit_like() -> u64 {
        var old = storage_load("pool_touched")
        if old is nil {
            storage_new("pool_touched", "1", 100)
        } else {
            storage_edit("pool_touched", "1")
        }
        transfer_sat_to(address_ptr(1), 1 as u64)
        return 1
    }

    function external ircode touched() -> u64 {
        var v = storage_load("pool_touched")
        if v is nil { return 0 }
        return 1
    }
"#,
    )
}

fn v4_defi_callback_trap_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4CbDefiTrap {
    library [
        Pool: {{V4CbDefiPool}}
    ]

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var old = storage_load("cb_entered")
        if old is nil {
            storage_new("cb_entered", "1", 100)
        } else {
            storage_edit("cb_entered", "1")
        }
        var r = Pool.deposit_like()
        transfer_hac_to(address_ptr(1), zhu_to_hac(1))
        return 0
    }

    function external ircode marker() -> bytes {
        var v = storage_load("cb_entered")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 11
    }
}
"#
    .to_string()
}

fn v4_payable_permit_rollback_contract() -> String {
    sc(
        "V4CbPayablePermitRollback",
        &format!(
            r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {{
{}
        return 0
    }}

    abstract PermitHAC(to_addr: address, amount: bytes) {{
{}
        return 1
    }}

{}
{}
    function external ircode ping() -> u64 {{
        return 12
    }}
"#,
            put_bytes("payable_write", "before_permit_reject"),
            put_bytes("permit_write", "rejecting"),
            read_bytes_fn("payable_marker", "payable_write"),
            read_bytes_fn("permit_marker", "permit_write")
        ),
    )
}

fn v4_nested_callbacks_contract() -> String {
    sc(
        "V4CbNestedCallbacks",
        &format!(
            r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {{
{}
        return 0
    }}

    abstract PayableSAT(from_addr: address, amount: u64) {{
{}
        return 0
    }}

    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {{
{}
        return 0
    }}

{}
    function external ircode ping() -> u64 {{
        return 13
    }}
"#,
            append_seq("H"),
            append_seq("S"),
            append_seq("A"),
            read_bytes_fn("sequence", "seq")
        ),
    )
}

fn v4_nested_defer_contract() -> String {
    sc(
        "V4CbNestedDefer",
        &format!(
            r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {{
{}
        var h = intent_new("v4_cb_defer_outer")
        intent_use(h)
        intent_put("stage", "payable")
        defer(nil)
        return 0
    }}

    abstract Deferred() {{
{}
        var h = intent_new("v4_cb_defer_inner")
        intent_use(h)
        intent_put("stage", "deferred")
        defer(nil)
        return 0
    }}

{}
{}
    function external ircode ping() -> u64 {{
        return 14
    }}
"#,
            put_bytes("payable_defer_entered", "1"),
            put_bytes("deferred_entered", "1"),
            read_flag_fn("payable_marker", "payable_defer_entered"),
            read_flag_fn("deferred_marker", "deferred_entered")
        ),
    )
}

fn v4_intent_failure_contract() -> String {
    sc(
        "V4CbIntentFailure",
        &format!(
            r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {{
{}
        var h = intent_new("v4_cb_intent_after_failure")
        intent_use(h)
        intent_put("amount", amount)
        intent_put("stage", "before_throw")
        var len_before_throw = intent_len()
        var old_len = storage_load("intent_len_before_throw")
        if old_len is nil {{
            storage_new("intent_len_before_throw", len_before_throw as bytes, 100)
        }} else {{
            storage_edit("intent_len_before_throw", len_before_throw as bytes)
        }}
        throw 501
    }}

    function external ircode probe_fresh_intent() -> u64 {{
        var h = intent_new("v4_cb_intent_after_failure")
        intent_use(h)
        return intent_len()
    }}

{}
{}
    function external ircode ping() -> u64 {{
        return 15
    }}
"#,
            put_bytes("intent_callback_entered", "1"),
            read_flag_fn("intent_marker", "intent_callback_entered"),
            read_bytes_fn("intent_len_marker", "intent_len_before_throw")
        ),
    )
}

fn v4_reenter_attacker_contract() -> String {
    sc(
        "V4CbReenterAttacker",
        r#"
    function external ircode bounce() -> u64 {
        transfer_hac_to(address_ptr(1), zhu_to_hac(1))
        return 1
    }

    function external ircode ping() -> u64 {
        return 16
    }
"#,
    )
}

fn v4_reenter_victim_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4CbReenterVictim {
    library [
        Attacker: {{V4CbReenterAttacker}}
    ]

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var old = storage_load("victim_entered")
        if old is nil {
            storage_new("victim_entered", "1", 100)
        } else {
            storage_edit("victim_entered", "1")
        }
        var r = Attacker.bounce()
        return 0
    }

    function external ircode marker() -> bytes {
        var v = storage_load("victim_entered")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 17
    }
}
"#
    .to_string()
}

fn v4_update_callback_v1_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4CbUpdateV1 {
    abstract Change() { return 0 }

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var old = storage_load("cb_version")
        if old is nil {
            storage_new("cb_version", "cb_v1", 100)
        } else {
            storage_edit("cb_version", "cb_v1")
        }
        return 0
    }

    function external ircode read_marker() -> bytes {
        var v = storage_load("cb_version")
        if v is nil { return "" }
        return v
    }

    function external ircode version() -> u64 {
        return 1
    }
}
"#
    .to_string()
}

fn v4_update_callback_v2_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4CbUpdateV2 {
    abstract Change() { return 0 }

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var old = storage_load("cb_version")
        if old is nil {
            storage_new("cb_version", "cb_v2", 100)
        } else {
            storage_edit("cb_version", "cb_v2")
        }
        return 0
    }

    function external ircode read_marker() -> bytes {
        var v = storage_load("cb_version")
        if v is nil { return "" }
        return v
    }

    function external ircode version() -> u64 {
        return 2
    }
}
"#
    .to_string()
}

fn deploy(contract_name: &str) -> TestStep {
    TestStep::DeployContract {
        contract_name: contract_name.to_string(),
        description: format!("Deploy {}", contract_name),
        gas_max: None,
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

fn verify_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn verify_contains(description: &str, substring: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnContains {
            substring: substring.to_string(),
        },
    }
}

fn verify_equals(description: &str, expected: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn expect_failure(description: &str, step: TestStep, error_contains: Option<&str>) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(str::to_string),
        step: Box::new(step),
    }
}

fn sandbox(contract_key: &str, function: &str, description: &str) -> TestStep {
    TestStep::SandboxCall {
        description: description.to_string(),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: "".to_string(),
    }
}

fn call_fitsh(
    description: &str,
    lib_bindings: Vec<(String, String)>,
    fit_body: impl Into<String>,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: MAIN_PASSWORD.to_string(),
        fee: DEFAULT_FEE.to_string(),
        gas_max: DEFAULT_GAS,
        lib_bindings,
        fit_body: format!("{}\nreturn 0", fit_body.into()),
    }
}

fn call_bound_contract(
    contract_key: &str,
    description: &str,
    fit_body: impl Into<String>,
) -> TestStep {
    call_fitsh(
        description,
        vec![("C".to_string(), contract_key.to_string())],
        fit_body,
    )
}

fn transfer_hac_to_bound_contract(
    contract_key: &str,
    amount_zhu: u64,
    description: &str,
) -> TestStep {
    call_bound_contract(
        contract_key,
        description,
        format!("var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac({amount_zhu}))"),
    )
}

fn mint_and_expect_success(description: &str) -> Vec<TestStep> {
    vec![
        mint(description),
        verify_success("Verify last transaction succeeded"),
        drain("Drain txpool after successful transaction"),
    ]
}

fn update_contract(contract_key: &str, new_contract_name: &str) -> TestStep {
    TestStep::UpdateContract {
        description: format!("Update {} to {}", contract_key, new_contract_name),
        contract_key: contract_key.to_string(),
        new_contract_name: new_contract_name.to_string(),
        gas_max: Some(UPDATE_GAS),
    }
}

fn security_meta(
    id: &str,
    name: &str,
    description: &str,
    expected: ExpectedOutcome,
) -> TestMetadata {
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

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.DEFI.1",
            "Callback cannot enter DeFi action path",
            "PayableHAC attempts a DeFi-like external deposit/swap path and direct EXTACTION; callback context must not gain permission",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V4CbDefiPool", &v4_defi_pool_contract()),
            make_contract_source("V4CbDefiTrap", &v4_defi_callback_trap_contract()),
        ],
        steps: vec![
            deploy("V4CbDefiPool"),
            mint("Mint pool deploy"),
            drain("Drain after pool deploy"),
            deploy("V4CbDefiTrap"),
            mint("Mint trap deploy"),
            drain("Drain after trap deploy"),
            sandbox("V4CbDefiTrap", "ping", "Verify trap is deployed"),
            verify_equals("Trap ping returns 11", "11"),
            expect_failure(
                "Blocked DeFi callback transaction fails",
                transfer_hac_to_bound_contract(
                    "V4CbDefiTrap",
                    10,
                    "Trigger PayableHAC that attempts DeFi CALL/EXTACTION",
                ),
                None,
            ),
            drain("Drain after blocked DeFi callback transaction"),
            sandbox(
                "V4CbDefiTrap",
                "marker",
                "Callback marker remains empty after rollback",
            ),
            verify_equals("Trap marker stayed empty", ""),
            sandbox(
                "V4CbDefiPool",
                "touched",
                "Pool was not touched by failed callback",
            ),
            verify_equals("Pool touched flag stayed zero", "0"),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.DEFI.2",
            "Permit rejection rolls back Payable writes",
            "A single tx triggers PayableHAC then PermitHAC reject; Payable storage must not survive the failing transaction",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V4CbPayablePermitRollback",
            &v4_payable_permit_rollback_contract(),
        )],
        steps: vec![
            deploy("V4CbPayablePermitRollback"),
            mint("Mint callback rollback contract"),
            drain("Drain after deploy"),
            sandbox(
                "V4CbPayablePermitRollback",
                "ping",
                "Verify rollback contract is deployed",
            ),
            verify_equals("Rollback contract ping returns 12", "12"),
            expect_failure(
                "Permit rejection fails the transaction",
                call_bound_contract(
                    "V4CbPayablePermitRollback",
                    "Trigger PayableHAC then rejecting PermitHAC in one transaction",
                    "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))\ntransfer_hac_from(adr, zhu_to_hac(1))",
                ),
                None,
            ),
            drain("Drain after permit rejection transaction"),
            sandbox(
                "V4CbPayablePermitRollback",
                "payable_marker",
                "Payable marker rolls back",
            ),
            verify_equals("Payable marker stayed empty", ""),
            sandbox(
                "V4CbPayablePermitRollback",
                "permit_marker",
                "Permit marker rolls back",
            ),
            verify_equals("Permit marker stayed empty", ""),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.NEST.1",
            "HAC SAT Asset callback order",
            "One maincall triggers PayableHAC, PayableSAT, and PayableAsset in order without permission escalation",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V4CbNestedCallbacks",
            &v4_nested_callbacks_contract(),
        )],
        steps: {
            let mut steps = vec![
                deploy("V4CbNestedCallbacks"),
                mint("Mint nested callback contract"),
                drain("Drain after deploy"),
            ];
            steps.push(call_bound_contract(
                "V4CbNestedCallbacks",
                "Trigger HAC, SAT, and Asset callbacks in one maincall",
                format!(
                    "var adr = address_ptr(1)\n\
                     transfer_hac_to(adr, zhu_to_hac(3))\n\
                     transfer_sat_to(adr, 7 as u64)\n\
                     var gen = {GENESIS_ADDR}\n\
                     transfer_asset_from_to(gen, {{{{V4CbNestedCallbacks}}}}, pack_asset(1001 as u64, 5 as u64))"
                ),
            ));
            steps.extend(mint_and_expect_success("Mint nested callbacks transaction"));
            steps.push(sandbox(
                "V4CbNestedCallbacks",
                "sequence",
                "Read callback sequence",
            ));
            steps.push(verify_contains("Callback sequence should contain HSA", "HSA"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.DEFER.1",
            "Nested defer from callback is constrained",
            "PayableHAC registers Deferred, then Deferred attempts a second defer; only protocol-authorized defer paths should run",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V4CbNestedDefer",
            &v4_nested_defer_contract(),
        )],
        steps: vec![
            deploy("V4CbNestedDefer"),
            mint("Mint nested defer contract"),
            drain("Drain after deploy"),
            sandbox("V4CbNestedDefer", "ping", "Verify nested defer contract"),
            verify_equals("Nested defer ping returns 14", "14"),
            expect_failure(
                "Nested defer callback transaction fails",
                transfer_hac_to_bound_contract(
                    "V4CbNestedDefer",
                    10,
                    "Trigger PayableHAC defer then nested Deferred defer",
                ),
                None,
            ),
            drain("Drain after nested defer failure"),
            sandbox(
                "V4CbNestedDefer",
                "payable_marker",
                "Payable defer marker rolls back",
            ),
            verify_equals("Payable defer marker stayed zero", "0"),
            sandbox(
                "V4CbNestedDefer",
                "deferred_marker",
                "Deferred marker rolls back",
            ),
            verify_equals("Deferred marker stayed zero", "0"),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.INTENT.1",
            "Callback intent rollback on failure",
            "PayableHAC creates and populates an intent, then throws; tx-local intent state must not leak",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            "V4CbIntentFailure",
            &v4_intent_failure_contract(),
        )],
        steps: vec![
            deploy("V4CbIntentFailure"),
            mint("Mint intent failure contract"),
            drain("Drain after deploy"),
            sandbox(
                "V4CbIntentFailure",
                "probe_fresh_intent",
                "Fresh intent probe starts empty before failure",
            ),
            verify_equals("Fresh intent length is zero", "0"),
            expect_failure(
                "Intent callback transaction fails",
                transfer_hac_to_bound_contract(
                    "V4CbIntentFailure",
                    10,
                    "Trigger callback that creates intent then throws",
                ),
                None,
            ),
            drain("Drain after callback intent failure"),
            sandbox(
                "V4CbIntentFailure",
                "intent_marker",
                "Intent marker rolls back",
            ),
            verify_equals("Intent marker stayed zero", "0"),
            sandbox(
                "V4CbIntentFailure",
                "probe_fresh_intent",
                "Fresh intent probe remains empty after failure",
            ),
            verify_equals("Fresh intent length remains zero", "0"),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.REENTER.1",
            "Callback external bounce cannot reenter",
            "Victim PayableHAC calls attacker; attacker tries to transfer back to victim and reenter the callback",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V4CbReenterAttacker", &v4_reenter_attacker_contract()),
            make_contract_source("V4CbReenterVictim", &v4_reenter_victim_contract()),
        ],
        steps: vec![
            deploy("V4CbReenterAttacker"),
            mint("Mint attacker deploy"),
            drain("Drain after attacker deploy"),
            deploy("V4CbReenterVictim"),
            mint("Mint victim deploy"),
            drain("Drain after victim deploy"),
            sandbox("V4CbReenterVictim", "ping", "Verify victim is deployed"),
            verify_equals("Victim ping returns 17", "17"),
            expect_failure(
                "Callback reentry transaction fails",
                transfer_hac_to_bound_contract(
                    "V4CbReenterVictim",
                    10,
                    "Trigger callback external bounce reentry attempt",
                ),
                None,
            ),
            drain("Drain after callback reentry failure"),
            sandbox(
                "V4CbReenterVictim",
                "marker",
                "Victim marker rolls back",
            ),
            verify_equals("Victim marker stayed empty", ""),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: security_meta(
            "V4.CB.UPDATE.1",
            "Updated callback implementation is used",
            "After ContractUpdate, PayableHAC must execute the new callback body at the same address",
            ExpectedOutcome::Success,
        ),
        contracts: vec![
            make_contract_source("V4CbUpdateV1", &v4_update_callback_v1_contract()),
            make_contract_source("V4CbUpdateV2", &v4_update_callback_v2_contract()),
        ],
        steps: {
            let mut steps = vec![
                deploy("V4CbUpdateV1"),
                mint("Mint callback V1 deploy"),
                drain("Drain after V1 deploy"),
            ];
            steps.push(transfer_hac_to_bound_contract(
                "V4CbUpdateV1",
                10,
                "Trigger V1 PayableHAC",
            ));
            steps.extend(mint_and_expect_success("Mint V1 callback transaction"));
            steps.push(sandbox("V4CbUpdateV1", "read_marker", "Read V1 marker"));
            steps.push(verify_equals("V1 callback marker is cb_v1", "cb_v1"));
            steps.push(update_contract("V4CbUpdateV1", "V4CbUpdateV2"));
            steps.extend(mint_and_expect_success("Mint callback update transaction"));
            steps.push(transfer_hac_to_bound_contract(
                "V4CbUpdateV1",
                5,
                "Trigger PayableHAC after update",
            ));
            steps.extend(mint_and_expect_success("Mint V2 callback transaction"));
            steps.push(sandbox("V4CbUpdateV1", "read_marker", "Read V2 marker"));
            steps.push(verify_equals("Updated callback marker is cb_v2", "cb_v2"));
            steps
        },
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPILE_ADDR: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";

    fn resolve_for_compile(src: String) -> String {
        src.replace("{{V4CbDefiPool}}", COMPILE_ADDR)
            .replace("{{V4CbReenterAttacker}}", COMPILE_ADDR)
    }

    fn assert_fitsh_compiles(name: &str, src: String) {
        let resolved = resolve_for_compile(src);
        let result = crate::testing::compile_fitsh_snippet(&resolved);
        assert!(
            result.is_ok(),
            "{} should compile: {:?}",
            name,
            result.err()
        );
    }

    #[test]
    fn v4_callback_permission_contracts_compile() {
        assert_fitsh_compiles("V4CbDefiPool", v4_defi_pool_contract());
        assert_fitsh_compiles("V4CbDefiTrap", v4_defi_callback_trap_contract());
        assert_fitsh_compiles(
            "V4CbPayablePermitRollback",
            v4_payable_permit_rollback_contract(),
        );
        assert_fitsh_compiles("V4CbNestedCallbacks", v4_nested_callbacks_contract());
        assert_fitsh_compiles("V4CbNestedDefer", v4_nested_defer_contract());
        assert_fitsh_compiles("V4CbIntentFailure", v4_intent_failure_contract());
        assert_fitsh_compiles("V4CbReenterAttacker", v4_reenter_attacker_contract());
        assert_fitsh_compiles("V4CbReenterVictim", v4_reenter_victim_contract());
        assert_fitsh_compiles("V4CbUpdateV1", v4_update_callback_v1_contract());
        assert_fitsh_compiles("V4CbUpdateV2", v4_update_callback_v2_contract());
    }
}
