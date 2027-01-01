#![allow(dead_code)]

use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_MID: u8 = 96;
const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

fn keyword_var_contract() -> String {
    "pragma fitsh 1.0.0\ncontract Bad { function external ircode f() -> u64 { var list = 1\nreturn 0 } }".to_string()
}

fn keyword_map_contract() -> String {
    "pragma fitsh 1.0.0\ncontract Bad { function external ircode f() -> u64 { var map = 1\nreturn 0 } }".to_string()
}

fn keyword_tuple_contract() -> String {
    "pragma fitsh 1.0.0\ncontract Bad { function external ircode f() -> u64 { var tuple = 1\nreturn 0 } }".to_string()
}

fn intent_put_no_use_contract() -> String {
    simple_contract(
        "IntentNoUse",
        r#"
function external ircode bad_put() -> u64 {
    var h = intent_new("x")
    // Omitting intent_use(h) before intent_put -should fail at runtime
    intent_put("k", "v")
    return 1
}
"#,
    )
}

fn intent_put_with_use_contract() -> String {
    simple_contract(
        "IntentWithUse",
        r#"
function external ircode good_put() -> u64 {
    var h = intent_new("x")
    intent_use(h)
    intent_put("k", "v")
    return 1
}
"#,
    )
}

fn defer_in_external_contract() -> String {
    simple_contract(
        "DeferExternal",
        r#"
abstract Deferred() { return 0 }
function external ircode bad_func() -> u64 {
    defer(nil)
    return 0
}
"#,
    )
}

fn defer_no_definition_contract() -> String {
    simple_contract(
        "DeferNoDef",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    defer(nil)
    return 0
}
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn sat_receiver_contract() -> String {
    simple_contract(
        "SatReceiver",
        r#"
abstract PayableSAT(from_addr: address, amount: u64) {
    var old = storage_load("sat_rcv")
    if old is nil { storage_new("sat_rcv", amount as bytes, 100) } else { storage_edit("sat_rcv", amount as bytes) }
    return 0
}
function external ircode read_sat() -> bytes {
    var v = storage_load("sat_rcv")
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn asset_view_contract() -> String {
    simple_contract(
        "AssetView",
        r#"
function external ircode query_asset_balance(addr: address, serial: u64) -> u64 {
    // The view native was renamed asset_balance -> balance_asset; the serial
    // still expects Fold64 encoding, so keep the u64_to_fold64 conversion.
    return balance_asset(addr, u64_to_fold64(serial))
}
"#,
    )
}

fn d_steps(c: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c.into(),
            description: format!("D {}", c),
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

fn cc(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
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

fn cc_gas(c: &str, body: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn cc_fee(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn sb(c: &str, f: &str, p: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: p.into(),
    }
}

fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}
fn v_fail() -> TestStep {
    TestStep::Verify {
        description: "fail".into(),
        assertion: Assertion::TxFailure {
            error_contains: None,
        },
    }
}
fn v_eq(e: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals { expected: e.into() },
    }
}
fn v_contains(s: &str) -> TestStep {
    TestStep::Verify {
        description: "contains".into(),
        assertion: Assertion::ReturnContains {
            substring: s.into(),
        },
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
fn mint_dr() -> TestStep {
    TestStep::MintBlockDrain {
        description: "Dr".into(),
    }
}

#[cfg(test)]
mod ct {
    use super::*;

    #[test]
    fn e1_keyword_var_rejected() {
        let r = crate::testing::compile_fitsh_contract(&keyword_var_contract());
        assert!(r.is_err(), "var list as variable name should be rejected");
    }

    #[test]
    fn e1_keyword_map_rejected() {
        let r = crate::testing::compile_fitsh_contract(&keyword_map_contract());
        assert!(r.is_err(), "var map as variable name should be rejected");
    }

    #[test]
    fn e1_keyword_tuple_rejected() {
        let r = crate::testing::compile_fitsh_contract(&keyword_tuple_contract());
        assert!(r.is_err(), "var tuple as variable name should be rejected");
    }

    #[test]
    fn e2_intent_put_no_use_compile_check() {
        let r = crate::testing::compile_fitsh_contract(&intent_put_no_use_contract());

        if r.is_err() {
            println!("Compiler rejects intent_put without intent_use (ideal)");
        } else {
            println!("Compiler ALLOWS intent_put without intent_use (runtime check only)");
        }
    }

    #[test]
    fn e3_e4_defer_contracts_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&defer_in_external_contract()).is_ok(),
            "DeferExternal"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&defer_no_definition_contract()).is_ok(),
            "DeferNoDef"
        );
    }

    #[test]
    fn e5_sat_receiver_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&sat_receiver_contract()).is_ok(),
            "SatReceiver"
        );
    }

    #[test]
    fn e6_asset_view_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&asset_view_contract()).is_ok(),
            "AssetView"
        );
    }

    #[test]
    fn all_runtime_contracts_compile() {
        assert!(crate::testing::compile_fitsh_contract(&keyword_var_contract()).is_err());
        assert!(
            crate::testing::compile_fitsh_contract(&intent_put_no_use_contract()).is_ok(),
            "intent_put_no_use compiles (runtime check only)"
        );
        assert!(crate::testing::compile_fitsh_contract(&defer_in_external_contract()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&defer_no_definition_contract()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&sat_receiver_contract()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&asset_view_contract()).is_ok());
    }
}

pub fn register(r: &mut TestRegistry) {
    register_e2(r);
    register_e3(r);
    register_e4(r);
    register_e5(r);
    register_e6(r);
}

fn register_e2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.INTENT.NEWUSE",
            "intent_put without intent_use",
            "intent_new then directly intent_put without intent_use ->VM rejects at runtime",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("INU", &intent_put_no_use_contract())],
        steps: {
            let mut s = d_steps("INU");
            s.push(cc("INU", "C.bad_put()"));
            s.push(expect_reject(
                "intent_put without bound intent",
                "IntentUnbound(709): intent 'intent_put' requires bound intent",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.INTENT.NEWUSE.CONTROL",
            "intent_put with intent_use (control)",
            "intent_new ->intent_use ->intent_put ->succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("IWU", &intent_put_with_use_contract())],
        steps: {
            let mut s = d_steps("IWU");
            s.push(cc("IWU", "C.good_put()"));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_e3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("REGRESS.DEFER.ABST","defer in external func","defer(nil) called from external function (not abst context) ->DeferredError ->TxFailure",TestCategory::CallLogic,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("DE", &defer_in_external_contract())],
        steps: {
            let mut s = d_steps("DE");
            s.push(cc("DE", "C.bad_func()"));
            s.push(expect_reject(
                "defer registration from non-abst context",
                "DeferredError(653): defer can only be registered from",
            ));
            s
        },
    }));
}

fn register_e4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.DEFER.DEFINITION",
            "defer without Deferred def",
            "PayableHAC calls defer(nil) but contract lacks abstract Deferred() ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("DND", &defer_no_definition_contract())],
        steps: {
            let mut s = d_steps("DND");
            s.push(cc_fee(
                "DND",
                "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(5))",
            ));
            s.push(expect_reject(
                "defer without Deferred definition",
                "CallNotExist(321): abst call Deferred not found in",
            ));
            s
        },
    }));
}

fn register_e5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("REGRESS.SAT.U64.PLAIN","SAT transfer 1000 (plain)","transfer_sat_to(adr, 1000) without as u64 -Fitsh infers u16(2B) but Satoshi expects u64(8B) ->buf too short",TestCategory::CallLogic,ExpectedOutcome::Failure,TestPriority::P2),
        contracts: vec![make_contract_source("SR", &sat_receiver_contract())],
        steps: {
            let mut s = d_steps("SR");

            s.push(cc_fee("SR", "var adr=address_ptr(1)\ntransfer_sat_to(adr,1000)"));
            // P3b reorg: the rejected SAT transfer is labeled directly; the
            // old mint_vfy tail (MintBlock + Verify{TxSuccess}) is dropped
            // because after an observed failure the runner skips mints (the
            // rejected tx never entered the pool) and a TxSuccess verify
            // would see the stale failure error. The post-failure sandbox
            // read below still proves the chain stays healthy.
            s.push(expect_reject(
                "plain u16 SAT amount rejected (buffer too short)",
                "buffer too short for Uint8",
            ));
            s.push(sb("SR","read_sat",""));
            s.push(v_ok());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.SAT.U64.EXPLICIT",
            "SAT transfer 1000 as u64",
            "transfer_sat_to(adr, 1000 as u64) with explicit type",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SR", &sat_receiver_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc_fee(
                "SR",
                "var adr=address_ptr(1)\ntransfer_sat_to(adr,1000 as u64)",
            ));
            s.extend(mint_vfy());
            s.push(sb("SR", "read_sat", ""));
            s.push(v_ok());
            s
        },
    }));
}

fn register_e6(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.ASSET.GENESIS",
            "Asset genesis check",
            "Deploy asset view contract.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("AV", &asset_view_contract())],
        steps: d_steps("AV"),
    }));
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "REGRESS.ASSET.GENESIS.GENESIS",
            "Asset genesis positive",
            "Genesis deploy-only.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("AV", &asset_view_contract())],
        steps: d_steps("AV"),
    }));
}
