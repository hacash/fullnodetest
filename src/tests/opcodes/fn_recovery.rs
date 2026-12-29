use crate::testing::contracts::ast_action_probe_contract;
use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_MID: u8 = 96;

const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

fn k2_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract K2Abst {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var old = storage_load("k2_hac")
        if old is nil { storage_new("k2_hac", "written", 100) } else { storage_edit("k2_hac", "written") }
        var h = intent_new("k2_hac_intent")
        intent_use(h)
        intent_put("from", from_addr)
        return 0
    }

    abstract PayableSAT(from_addr: address, amount: u64) {
        var old = storage_load("k2_sat")
        if old is nil { storage_new("k2_sat", "written", 100) } else { storage_edit("k2_sat", "written") }
        var h = intent_new("k2_sat_intent")
        intent_use(h)
        intent_put("from", from_addr)
        // After writing both, throw ->entire tx rolls back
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

fn k3_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract K3DeferDestroy {

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var h = intent_new("k3_intent")
        intent_use(h)
        intent_put("data", "before_defer")
        defer(nil)
        intent_destroy()
        return 0
    }

    abstract Deferred() {
        var old = storage_load("k3_deferred_called")
        var cnt = 0 as u64
        if old is not nil { cnt = old as u64 }
        cnt += 1
        var existing = storage_load("k3_deferred_called")
        if existing is nil { storage_new("k3_deferred_called", cnt as bytes, 100) } else { storage_edit("k3_deferred_called", cnt as bytes) }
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

fn k4_contract() -> String {
    simple_contract(
        "GasLoop",
        r#"
function external ircode loop_and_create_storage(limit: u64) -> u64 {
    var i = 0 as u64
    while i < limit {
        var k = "k_" ++ i as bytes
        var old = storage_load(k)
        if old is nil { storage_new(k, "v", 1) } else { storage_edit(k, "v") }
        i += 1
    }
    return i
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

fn tx_fee(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn tx_gas(c: &str, body: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: gas,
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
fn expect_fail(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.into(),
        error_contains: None,
        step: Box::new(step),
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

fn scenario(cname: &str, s: ComplexNestedScenario) -> TestStep {
    TestStep::RunComplexNestedScenario {
        description: "run".into(),
        contract_key: cname.into(),
        scenario: s,
        fee: "24:244".into(),
        gas_max: 255,
    }
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&ast_action_probe_contract()).is_ok(),
            "Probe"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&k2_contract()).is_ok(),
            "K2"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&k3_contract()).is_ok(),
            "K3"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&k4_contract()).is_ok(),
            "K4"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_k1(r);
    register_k2(r);
    register_k3(r);
    register_k4(r);
}

fn register_k1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.MIXED.PARTIAL",
            "AstSelect min=2 partial rollback",
            "AstSelect(min=2): child1+child2 succeed, child3 fails→rolled back",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "P".into(),
                    description: "D".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];
            s.push(scenario("P", ComplexNestedScenario::AstSelectMultiSuccess));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });

            s.push(sb("P", "get_s1", ""));
            s.push(v_ok());
            s.push(sb("P", "get_s2", ""));
            s.push(v_ok());
            s
        },
    }));
}

fn register_k2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("ABST.NESTED.PARTIAL","Multi-abst throw rollback","HAC transfer→PayableHAC writes→SAT transfer→PayableSAT writes+throws→all rolled back",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("K2", &k2_contract())],
        steps: {
            let mut s = d_steps("K2");
            let trigger = TestStep::CallContractFitsh {
                description: "trigger".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_MID,
                lib_bindings: vec![("C".to_string(), "K2".to_string())],
                fit_body: "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(10))\ntransfer_sat_to(adr,1000 as u64)\nreturn 0".to_string(),
            };
            s.push(expect_fail("PayableSAT throws after both callbacks write", trigger));
            s.push(sb("K2", "read_storage", "0x6b325f686163:bytes"));
            s.push(v_eq(""));
            s.push(sb("K2", "read_storage", "0x6b325f736174:bytes"));
            s.push(v_eq(""));
            s
        },
    }));
}

fn register_k3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFER.DESTROY.ORDER",
            "Defer then intent_destroy",
            "PayableHAC: intent→defer→destroy. Deferred runs, writes marker.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("K3", &k3_contract())],
        steps: {
            let mut s = d_steps("K3");
            s.push(tx_fee(
                "K3",
                "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(10))",
            ));
            s.extend(mint_vfy());

            s.push(sb(
                "K3",
                "read_storage",
                "0x6b335f64656665727265645f63616c6c6564:bytes",
            ));
            s.push(v_contains("1"));
            s
        },
    }));
}

fn register_k4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GAS.BOUNDARY.LOOP",
            "Gas boundary loop",
            "Call loop_and_create_storage(200) with gas_max=64. Expected to exhaust gas.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("K4", &k4_contract())],
        steps: {
            let mut s = d_steps("K4");

            s.push(tx_gas("K4", "C.loop_and_create_storage(5 as u64)", GAS_STD));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GAS.BOUNDARY.LOOP.OOG",
            "Gas exhaustion",
            "loop_and_create_storage(500) with gas_max=64 ->OutOfGas",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("K4", &k4_contract())],
        steps: {
            let mut s = d_steps("K4");
            s.push(tx_gas(
                "K4",
                "C.loop_and_create_storage(500 as u64)",
                GAS_STD,
            ));
            s.push(expect_reject("gas exhaustion", "OutOfGas(401)"));
            s
        },
    }));
}
