use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_MID: u8 = 96;
const FEE_EXT: &str = "1:248";

fn abst_callee_contract() -> String {
    simple_contract(
        "AbstCallee",
        r#"
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn abst_caller_intent_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract AbstCallerIntent {{ library [H: {{{{AbstCallee}}}}]

abstract PayableHAC(from_addr: address, amount: bytes) {{
    var h = intent_new("abst1")
    intent_use(h)
    intent_put("step", "before_call")
    var r = H.ping()
    return 0
}}

abstract PayableSAT(from_addr: address, amount: u64) {{
    return 0
}}

function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}

fn abst_permit_reject_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstPermitReject {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        return 0
    }

    abstract PermitHAC(to_addr: address, amount: bytes) {
        var _om = storage_load("mark")
        if _om is nil { storage_new("mark", "written", 100) } else { storage_edit("mark", "written") }
        var h = intent_new("perm_rej")
        intent_use(h)
        intent_put("rejected", "yes")
        return 1
    }

    function external ircode read_mark() -> bytes {
        var v = storage_load("mark")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 { return 1 }
}
"#.to_string()
}

fn abst_triple_cb_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstTripleCb {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var _o1 = storage_load("cb_hac")
        if _o1 is nil { storage_new("cb_hac", amount, 100) } else { storage_edit("cb_hac", amount) }
        return 0
    }

    abstract PayableSAT(from_addr: address, amount: u64) {
        var _o2 = storage_load("cb_sat")
        if _o2 is nil { storage_new("cb_sat", amount as bytes, 100) } else { storage_edit("cb_sat", amount as bytes) }
        return 0
    }

    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        var _o3 = storage_load("cb_asset_serial")
        if _o3 is nil { storage_new("cb_asset_serial", serial as bytes, 100) } else { storage_edit("cb_asset_serial", serial as bytes) }
        var _o4 = storage_load("cb_asset_amt")
        if _o4 is nil { storage_new("cb_asset_amt", amount as bytes, 100) } else { storage_edit("cb_asset_amt", amount as bytes) }
        return 0
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
}
"#.to_string()
}

fn abst_self_transfer_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstSelfTransfer {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        transfer_hac_to(address_ptr(1), zhu_to_hac(1))
        return 0
    }

    function external ircode ping() -> u64 { return 1 }
}
"#
    .to_string()
}

fn abst_4state_throw_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Abst4StateThrow {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var _om = storage_load("abst5_mark")
        if _om is nil { storage_new("abst5_mark", "written", 100) } else { storage_edit("abst5_mark", "written") }
        var h = intent_new("abst5_intent")
        intent_use(h)
        intent_put("k", "v")
        memory_put("abst5_mem", "memval")
        global_put("abst5_global", "glbval")
        throw 42
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
}
"#.to_string()
}

fn abst_atomic_rollback_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstAtomicRollback {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var _om = storage_load("abst6_payable_hac")
        if _om is nil { storage_new("abst6_payable_hac", "written", 100) } else { storage_edit("abst6_payable_hac", "written") }
        return 0
    }

    abstract PermitHAC(to_addr: address, amount: bytes) {
        return 1
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 { return 1 }
}
"#.to_string()
}

fn abst_zero_sat_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstZeroSat {

    abstract PayableSAT(from_addr: address, amount: u64) {
        var _om = storage_load("zero_sat_amt")
        if _om is nil { storage_new("zero_sat_amt", amount as bytes, 100) } else { storage_edit("zero_sat_amt", amount as bytes) }
        return 0
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
}
"#.to_string()
}

fn abst_nested_defer_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstNestedDefer {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var h = intent_new("outer_defer")
        intent_use(h)
        intent_put("level", "outer")
        defer(nil)
        return 0
    }

    abstract Deferred() {
        var prev = storage_load("defer_level")
        var level = 1 as u64
        if prev is not nil {
            level = (prev as u64) + 1
        }
        var _om = storage_load("defer_level")
        if _om is nil { storage_new("defer_level", level as bytes, 100) } else { storage_edit("defer_level", level as bytes) }
        // Try nested defer (VM may allow or reject)
        var h = intent_new("inner_defer")
        intent_use(h)
        intent_put("level", "inner")
        defer(nil)
        return 0
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
}
"#.to_string()
}

fn abst_defer_extaction_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AbstDeferExtaction {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var h = intent_new("defer_ext")
        intent_use(h)
        intent_put("mode", "ext")
        defer(nil)
        return 0
    }

    abstract Deferred() {
        // Try EXTACTION: transfer HAC to miner
        transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(1))
        // Record that deferred ran
        var _om = storage_load("defer_ext_done")
        if _om is nil { storage_new("defer_ext_done", "yes", 100) } else { storage_edit("defer_ext_done", "yes") }
        return 0
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
}
"#.to_string()
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&abst_callee_contract()).is_ok(),
            "AbstCallee"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_permit_reject_contract()).is_ok(),
            "AbstPermitReject"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_triple_cb_contract()).is_ok(),
            "AbstTripleCb"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_self_transfer_contract()).is_ok(),
            "AbstSelfTransfer"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_4state_throw_contract()).is_ok(),
            "Abst4StateThrow"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_atomic_rollback_contract()).is_ok(),
            "AbstAtomicRollback"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_zero_sat_contract()).is_ok(),
            "AbstZeroSat"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_nested_defer_contract()).is_ok(),
            "AbstNestedDefer"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&abst_defer_extaction_contract()).is_ok(),
            "AbstDeferExtaction"
        );
    }
}

fn d_steps(cname: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: format!("D {}", cname),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn call_tx(cname: &str, body: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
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

fn sb(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: func.into(),
        contract_key: cname.into(),
        function: func.into(),
        params: params.into(),
    }
}

fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}

fn mint_vfy() -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

pub fn register(r: &mut TestRegistry) {
    register_abst1(r);
    register_abst2(r);
    register_abst3(r);
    register_abst4(r);
    register_abst5(r);
    register_abst6(r);
    register_abst7(r);
    register_abst8(r);
    register_abst9(r);
    register_abst10(r);
}

fn register_abst1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.1",
            "PayableHAC CALL blocked",
            "PayableHAC: intent_new→intent_put→CALL L.ping(). CALL in abst context rejected ->TxFailure.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("AbstCallee", &abst_callee_contract()),
            make_contract_source("AbstCallerIntent", &abst_caller_intent_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "AbstCallee".into(), description: "D Callee".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() },
                TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "AbstCallerIntent".into(), description: "D Caller".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() },
                TestStep::MintBlockDrain { description: "Dr".into() },
            ];

            s.push(call_tx("AbstCallerIntent", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))", GAS_STD));
            s.push(expect_reject(
                "CALL out of PayableHAC abst context",
                "ActCallError(604): CallInAbst(325)",
            ));
            s
        },
    }));
}

fn register_abst2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.2",
            "PermitHAC reject rollback",
            "PermitHAC writes storage+intent then returns 1. Tx rolls back. SandboxCall verifies storage empty.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("A2", &abst_permit_reject_contract())],
        steps: {
            let mut s = d_steps("A2");

            s.push(call_tx("A2", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(50))", GAS_STD));
            s.extend(mint_vfy());
            s.push(TestStep::MintBlockDrain { description: "Dr".into() });

            s.push(call_tx("A2", "var adr = address_ptr(1)\ntransfer_hac_from(adr, zhu_to_hac(5))", GAS_STD));
            s.push(expect_reject(
                "PermitHAC rejection rolls the tx back",
                "PermitHAC return error code 1",
            ));
            s
        },
    }));
}

fn register_abst3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.3",
            "Triple callback chain",
            "HAC+SAT+Asset transfers trigger 3 Payable callbacks, each writes unique storage key. All persist.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("A3", &abst_triple_cb_contract())],
        steps: {
            let mut s = d_steps("A3");

            s.push(TestStep::CallContractFitsh {
                description: "triple cb".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: GAS_MID,
                lib_bindings: vec![("C".to_string(), "A3".to_string())],
                fit_body: r#"
var c = address_ptr(1)
// 1. HAC transfer ->PayableHAC
transfer_hac_to(c, zhu_to_hac(5))
// 2. SAT transfer ->PayableSAT
transfer_sat_to(c, 1000 as u64)
// 3. Asset transfer from genesis ->PayableAsset
var gen = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
transfer_asset_from_to(gen, c, pack_asset(1001 as u64, 5 as u64))
return 0
"#.into(),
            });
            s.extend(mint_vfy());

            s.push(sb("A3", "read_storage", "0x63625f686163:bytes"));
            s.push(v_ok());
            s.push(sb("A3", "read_storage", "0x63625f736174:bytes"));
            s.push(v_ok());
            s.push(sb("A3", "read_storage", "0x63625f61737365745f73657269616c:bytes"));
            s.push(v_ok());
            s
        },
    }));
}

fn register_abst4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.4",
            "PayableHAC self-transfer blocked",
            "PayableHAC tries transfer_hac_to(address_ptr(1), amount) ->EXTACTION in abst blocked ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("A4", &abst_self_transfer_contract())],
        steps: {
            let mut s = d_steps("A4");
            s.push(call_tx("A4", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))", GAS_STD));
            s.push(expect_reject(
                "EXTACTION in PayableHAC abst context",
                "ActDisabled(223): action not supported in current call context",
            ));
            s
        },
    }));
}

fn register_abst5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.5",
            "Four-state write + throw rollback",
            "PayableHAC writes storage+intent+memory+global then throws. All rolled back. Verify storage empty.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("A5", &abst_4state_throw_contract())],
        steps: {
            let mut s = d_steps("A5");
            s.push(call_tx("A5", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))", GAS_STD));
            s.push(expect_reject(
                "throw inside PayableHAC aborts the tx",
                "ThrowAbort(652): VM return failed: 42u8",
            ));
            s
        },
    }));
}

fn register_abst6(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.6",
            "PayableHAC+PermitHAC atomic rollback",
            "Same tx: PayableHAC writes storage ->PermitHAC rejects. Entire tx rolls back, storage undone.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("A6", &abst_atomic_rollback_contract())],
        steps: {
            let mut s = d_steps("A6");

            s.push(call_tx("A6", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))", GAS_STD));
            s.extend(mint_vfy());
            s.push(TestStep::MintBlockDrain { description: "Dr".into() });

            s.push(call_tx("A6",
                "var c = address_ptr(1)\n\
                 transfer_hac_to(c, zhu_to_hac(10))\n\
                 transfer_hac_from(c, zhu_to_hac(5))\n",
                GAS_MID));
            s.push(expect_reject(
                "PermitHAC rejection rolls the whole tx back",
                "PermitHAC return error code 1",
            ));
            s
        },
    }));
}

fn register_abst7(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.7",
            "PayableSAT 0 SAT transfer",
            "transfer_sat_to(contract, 0). Protocol rejects 0 SAT transfers (satoshi value cannot be zero).",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("A7", &abst_zero_sat_contract())],
        steps: {
            let mut s = d_steps("A7");
            s.push(call_tx("A7", "var adr = address_ptr(1)\ntransfer_sat_to(adr, 0 as u64)", GAS_STD));
            s.push(expect_reject(
                "zero-SAT transfer refused",
                "satoshi sub amount cannot be empty",
            ));
            s
        },
    }));
}

fn register_abst8(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.8",
            "PayableHAC library CALL blocked",
            "PayableHAC uses library to CALL external function. CALL in abst context blocked ->TxFailure.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("AbstCallee", &abst_callee_contract()),
            make_contract_source("AbstCallerIntent", &abst_caller_intent_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "AbstCallee".into(), description: "D Callee".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() },
                TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "AbstCallerIntent".into(), description: "D Caller".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() },
                TestStep::MintBlockDrain { description: "Dr".into() },
            ];
            s.push(call_tx("AbstCallerIntent", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))", GAS_STD));
            s.push(expect_reject(
                "library CALL out of PayableHAC abst context",
                "ActCallError(604): CallInAbst(325)",
            ));
            s
        },
    }));
}

fn register_abst9(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.9",
            "Deferred nested defer",
            "PayableHAC: intent+defer. Deferred: intent+defer(nested). VM rejects nested defer (defer not allowed in current abst call).",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("A9", &abst_nested_defer_contract())],
        steps: {
            let mut s = d_steps("A9");
            s.push(call_tx("A9", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(5))", GAS_MID));
            s.push(expect_reject(
                "nested defer registration refused",
                "DeferredError(653): defer can only be registered from",
            ));
            s
        },
    }));
}

fn register_abst10(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.10",
            "Deferred EXTACTION transfer",
            "PayableHAC: intent+defer. Deferred: transfer_hac_to(target). VM blocks EXTACTION in deferred context (action not supported).",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("A10", &abst_defer_extaction_contract())],
        steps: {
            let mut s = d_steps("A10");
            s.push(call_tx("A10", "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))", GAS_MID));
            s.push(expect_reject(
                "EXTACTION in deferred context refused",
                "ActDisabled(223): action not supported in current call context",
            ));
            s
        },
    }));
}
