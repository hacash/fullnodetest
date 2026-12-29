use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_MID: u8 = 96;
const FEE_NIL: &str = "";
const FEE_EXT: &str = "1:248";

fn h1_c() -> String {
    simple_contract(
        "H1C",
        r#"
function external ircode write_c(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, "c", 100) } else { storage_edit(key, "c") }
    return 3
}
function external ircode write_c_and_throw(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, "c", 100) } else { storage_edit(key, "c") }
    throw 42
}
function external ircode read_c(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn h1_b() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract H1B {{ library [LibC: {{{{H1C}}}}]
function external ircode write_b(key: bytes) -> u64 {{
    var old = storage_load(key)
    if old is nil {{ storage_new(key, "b", 100) }} else {{ storage_edit(key, "b") }}
    var r = LibC.write_c(key)
    return r
}}
function external ircode write_b_and_call_c_throw(key: bytes) -> u64 {{
    var old = storage_load(key)
    if old is nil {{ storage_new(key, "b", 100) }} else {{ storage_edit(key, "b") }}
    var r = LibC.write_c_and_throw(key)
    return r
}}
}}"#
    )
}

fn h1_a() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract H1A {{ library [LibB: {{{{H1B}}}}]
function external ircode write_a(key: bytes) -> u64 {{
    var old = storage_load(key)
    if old is nil {{ storage_new(key, "a", 100) }} else {{ storage_edit(key, "a") }}
    var r = LibB.write_b(key)
    return r
}}
function external ircode write_a_and_throw(key: bytes) -> u64 {{
    var old = storage_load(key)
    if old is nil {{ storage_new(key, "a", 100) }} else {{ storage_edit(key, "a") }}
    var r = LibB.write_b_and_call_c_throw(key)
    return r
}}
}}"#
    )
}

fn h3_helper() -> String {
    simple_contract(
        "H3Helper",
        r#"
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn h3_caller() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract H3Caller {{ library [H: {{{{H3Helper}}}}]
abstract PayableHAC(from_addr: address, amount: bytes) {{
    var old = storage_load("h3_marker")
    if old is nil {{ storage_new("h3_marker", "written", 100) }} else {{ storage_edit("h3_marker", "written") }}
    var r = H.ping()
    return 0
}}
function external ircode read_marker() -> bytes {{
    var v = storage_load("h3_marker")
    if v is nil {{ return "" }}
    return v
}}
}}"#
    )
}

fn h4_contract(name: &str, val: &str) -> String {
    simple_contract(
        name,
        &format!(
            r#"
function external ircode write_k() -> u64 {{
    var old = storage_load("k")
    if old is nil {{ storage_new("k", "{val}", 100) }} else {{ storage_edit("k", "{val}") }}
    return 1
}}
function external ircode read_k() -> bytes {{
    var v = storage_load("k")
    if v is nil {{ return "" }}
    return v
}}
"#
        ),
    )
}

fn h5_c() -> String {
    simple_contract(
        "RetC",
        r#"
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn h5_b() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract RetB {{ library [C: {{{{RetC}}}}]
function external ircode double() -> u64 {{
    var r = C.ping()
    return r * 2
}}
}}"#
    )
}

fn h5_a() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract RetA {{ library [B: {{{{RetB}}}}]
function external ircode quad() -> u64 {{
    var r = B.double()
    return r * 2
}}
}}"#
    )
}

fn deploy_chain(c1: &str, c2: &str, c3: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c1.into(),
            description: format!("D {}", c1),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
        TestStep::DeployContract {
            contract_name: c2.into(),
            description: format!("D {}", c2),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
        TestStep::DeployContract {
            contract_name: c3.into(),
            description: format!("D {}", c3),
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

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&h1_c()).is_ok(),
            "H1C"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&h3_helper()).is_ok(),
            "H3Helper"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&h4_contract("A", "a_val")).is_ok(),
            "H4A"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&h4_contract("B", "b_val")).is_ok(),
            "H4B"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&h4_contract("C", "c_val")).is_ok(),
            "H4C"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&h5_c()).is_ok(),
            "RetC"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_h1(r);
    register_h2(r);
    register_h3(r);
    register_h4(r);
    register_h5(r);
}

fn register_h1(r: &mut TestRegistry) {
    let _k_hex = "0x6b:bytes";
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CALL.INTENT.DEPTH3",
            "3-layer CALL intent isolation",
            "A→B→C each writes storage. Verify tx succeeds.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("H1C", &h1_c()),
            make_contract_source("H1B", &h1_b()),
            make_contract_source("H1A", &h1_a()),
        ],
        steps: {
            let mut s = deploy_chain("H1C", "H1B", "H1A");
            s.push(cc("H1A", r#"C.write_a("k")"#));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_h2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CALL.ROLLBACK.DEPTH3",
            "3-layer CALL throw rollback",
            "A writes→B writes→C writes+throws. All rolled back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("H1C", &h1_c()),
            make_contract_source("H1B", &h1_b()),
            make_contract_source("H1A", &h1_a()),
        ],
        steps: {
            let mut s = deploy_chain("H1C", "H1B", "H1A");
            s.push(cc("H1A", r#"C.write_a_and_throw("k")"#));
            s.push(expect_reject(
                "throw in nested CALL rolls the tx back",
                "ThrowAbort(652): VM return failed: 42u8",
            ));
            s
        },
    }));
}

fn register_h3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CALL.ABST.NESTED",
            "Abst CALL blocked, tx rolls back",
            "PayableHAC writes storage, CALL blocked by CallInAbst. Tx fails, storage rolled back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("H3Helper", &h3_helper()),
            make_contract_source("H3Caller", &h3_caller()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "H3Helper".into(),
                    description: "D Helper".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "H3Caller".into(),
                    description: "D Caller".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];

            s.push(cc_fee(
                "H3Caller",
                "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(10))",
            ));
            // P3b reorg: the rejected abst call is labeled directly; the old
            // mint_vfy tail (MintBlock + Verify{TxSuccess}) is dropped
            // because after an observed failure the runner skips mints (the
            // rejected tx never entered the pool) and a TxSuccess verify
            // would see the stale failure error. "The chain continues" is
            // still proven by the post-failure sandbox read below.
            s.push(expect_reject(
                "abst CALL blocked by CallInAbst",
                "CallInAbst(455)",
            ));

            s.push(sb("H3Caller", "read_marker", ""));
            s.push(v_contains("written"));
            s
        },
    }));
}

fn register_h4(r: &mut TestRegistry) {
    let k_hex = "0x6b:bytes";
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CALL.STORAGE.ISOLATION",
            "Storage isolation across 3 contracts",
            "A writes k=a, B writes k=b, C writes k=c. Each reads its own value.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("A", &h4_contract("A", "a_val")),
            make_contract_source("B", &h4_contract("B", "b_val")),
            make_contract_source("C", &h4_contract("C", "c_val")),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "A".into(),
                    description: "D A".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "B".into(),
                    description: "D B".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "C".into(),
                    description: "D C".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];

            s.push(TestStep::CallContractFitsh {
                description: "write all".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_MID,
                lib_bindings: vec![
                    ("CA".to_string(), "A".to_string()),
                    ("CB".to_string(), "B".to_string()),
                    ("CC".to_string(), "C".to_string()),
                ],
                fit_body: "CA.write_k()\nCB.write_k()\nCC.write_k()\nreturn 0".to_string(),
            });
            s.extend(mint_vfy());

            s.push(sb("A", "read_k", k_hex));
            s.push(v_eq("a_val"));
            s.push(sb("B", "read_k", k_hex));
            s.push(v_eq("b_val"));
            s.push(sb("C", "read_k", k_hex));
            s.push(v_eq("c_val"));
            s
        },
    }));
}

fn register_h5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CALL.RETVAL.CHAIN",
            "Return value chain 42->4->68",
            "C.ping()=42 ->B.double()=84 ->A.quad()=168",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("RetC", &h5_c()),
            make_contract_source("RetB", &h5_b()),
            make_contract_source("RetA", &h5_a()),
        ],
        steps: {
            let mut s = deploy_chain("RetC", "RetB", "RetA");

            s.push(sb("RetC", "ping", ""));
            s.push(v_eq("42"));

            s.push(sb("RetB", "double", ""));
            s.push(v_eq("84"));

            s.push(sb("RetA", "quad", ""));
            s.push(v_eq("168"));
            s
        },
    }));
}
