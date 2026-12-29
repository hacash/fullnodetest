use crate::testing::*;

fn cb1_contract() -> String {
    simple_contract(
        "Cb1Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "hac_received"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, "yes", 100)
    } else {
        storage_edit(key, "yes")
    }
    return 0
}

function external ircode check_hac_flag() -> bytes {
    var v = storage_load("hac_received")
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn cb2_contract() -> String {
    simple_contract(
        "Cb2Contract",
        r#"
abstract PayableSAT(from_addr: address, amount: u64) {
    var key = "sat_received"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, "sat_yes", 100)
    } else {
        storage_edit(key, "sat_yes")
    }
    return 0
}

function external ircode check_sat_flag() -> bytes {
    var v = storage_load("sat_received")
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn cb3_contract() -> String {
    simple_contract(
        "Cb3Contract",
        r#"
abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
    var key = "asset_received"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, "asset_yes", 100)
    } else {
        storage_edit(key, "asset_yes")
    }
    return 0
}

function external ircode check_asset_flag() -> bytes {
    var v = storage_load("asset_received")
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn cb4_helper() -> String {
    simple_contract(
        "Cb4Helper",
        r#"
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn cb4_caller() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract Cb4Caller {{ library [H: {{{{Cb4Helper}}}}]
abstract PayableHAC(from_addr: address, amount: bytes) {{
    var r = H.ping()
    return 0
}}

function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}

fn cb5_contract() -> String {
    simple_contract(
        "Cb5Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    transfer_hac_to(address_ptr(1), zhu_to_hac(1))
    return 0
}

function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn cb6_contract() -> String {
    simple_contract(
        "Cb6Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "cb6_marker"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, "written_before_throw", 100)
    } else {
        storage_edit(key, "written_before_throw")
    }
    throw 99
}

function external ircode check_marker() -> bytes {
    var v = storage_load("cb6_marker")
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn cb7_contract() -> String {
    simple_contract(
        "Cb7Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "cb7_marker"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, "persisted", 100)
    } else {
        storage_edit(key, "persisted")
    }
    return 0
}

function external ircode check_marker() -> bytes {
    var v = storage_load("cb7_marker")
    if v is nil {
        return ""
    }
    return v
}
"#,
    )
}

fn cb8_contract() -> String {
    simple_contract(
        "Cb8Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    return 0
}

function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn cb9_contract() -> String {
    simple_contract(
        "Cb9Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    return 0
}

abstract PermitHAC(to_addr: address, amount: bytes) {
    if amount == zhu_to_hac(40) {
        return 0
    }
    return 1
}

function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn cb10_contract() -> String {
    simple_contract(
        "Cb10Contract",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "cb_count"
    var v = storage_load(key)
    var n = 1 as u64
    if v is nil {
        n = 1
    } else {
        n = (v as u64) + 1
    }
    var old = storage_load(key)
    if old is nil {
        storage_new(key, n as bytes, 100)
    } else {
        storage_edit(key, n as bytes)
    }
    return 0
}

function external ircode get_count() -> u64 {
    var v = storage_load("cb_count")
    if v is nil {
        return 0
    }
    return v as u64
}
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    fn try_compile(src: &str, label: &str) {
        match crate::testing::compile_fitsh_contract(src) {
            Ok(_) => println!("  [OK] {}", label),
            Err(e) => println!("  [FAIL] {}: {:?}", label, e),
        }
    }
    fn assert_compiles(src: &str, label: &str) {
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "{}",
            label
        );
    }
    #[test]
    fn all_compile() {
        try_compile(&cb1_contract(), "Cb1");
        try_compile(&cb2_contract(), "Cb2");
        try_compile(&cb3_contract(), "Cb3");
        try_compile(&cb4_helper(), "Cb4Helper");
        try_compile(&cb5_contract(), "Cb5");
        try_compile(&cb6_contract(), "Cb6");
        try_compile(&cb7_contract(), "Cb7");
        try_compile(&cb8_contract(), "Cb8");
        try_compile(&cb9_contract(), "Cb9");
        try_compile(&cb10_contract(), "Cb10");

        assert_compiles(&cb1_contract(), "Cb1");
        assert_compiles(&cb2_contract(), "Cb2");
        assert_compiles(&cb3_contract(), "Cb3");
        assert_compiles(&cb4_helper(), "Cb4Helper");
        assert_compiles(&cb5_contract(), "Cb5");
        assert_compiles(&cb6_contract(), "Cb6");
        assert_compiles(&cb7_contract(), "Cb7");
        assert_compiles(&cb8_contract(), "Cb8");
        assert_compiles(&cb9_contract(), "Cb9");
        assert_compiles(&cb10_contract(), "Cb10");
    }
}

fn deploy_mint_drain(cname: &str, _code: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: "D".into(),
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

fn call_transfer(cname: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 64,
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

fn mint_verify() -> Vec<TestStep> {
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

fn mint_drain() -> TestStep {
    TestStep::MintBlockDrain {
        description: "Dr".into(),
    }
}

fn sandbox_call(cname: &str, func: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("call {}", func),
        contract_key: cname.into(),
        function: func.into(),
        params: "".into(),
    }
}

fn verify_eq(expected: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals {
            expected: expected.into(),
        },
    }
}

fn verify_contains(sub: &str) -> TestStep {
    TestStep::Verify {
        description: "contains".into(),
        assertion: Assertion::ReturnContains {
            substring: sub.into(),
        },
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.1",
            "PayableHAC triggered",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C1", &cb1_contract())],
        steps: {
            let mut s = deploy_mint_drain("C1", &cb1_contract());
            s.push(call_transfer(
                "C1",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.extend(mint_verify());
            s.push(sandbox_call("C1", "check_hac_flag"));
            s.push(verify_contains("yes"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.2",
            "PayableSAT triggered",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C2", &cb2_contract())],
        steps: {
            let mut s = deploy_mint_drain("C2", &cb2_contract());
            s.push(call_transfer(
                "C2",
                "var adr = address_ptr(1)\ntransfer_sat_to(adr, 1000 as u64)",
            ));
            s.extend(mint_verify());
            s.push(sandbox_call("C2", "check_sat_flag"));
            s.push(verify_contains("sat_yes"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FN.CB.3","PayableAsset triggered","",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("C3", &cb3_contract())],
        steps: {
            let mut s = deploy_mint_drain("C3", &cb3_contract());
            s.push(TestStep::CallContractFitsh {
                description: "asset to contract".into(), password: "123457".into(), fee: "1:248".into(), gas_max: 64,
                lib_bindings: vec![("C".to_string(), "C3".to_string())],
                fit_body: "var gen = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K\ntransfer_asset_from_to(gen, {{C3}}, pack_asset(1001 as u64, 5 as u64))\nreturn 0".to_string(),
            });
            s.extend(mint_verify());
            s.push(sandbox_call("C3", "check_asset_flag"));
            s.push(verify_contains("asset_yes"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.4",
            "PayableHAC CALL blocked",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Cb4Helper", &cb4_helper()),
            make_contract_source("Cb4Caller", &cb4_caller()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "Cb4Helper".into(),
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
                    contract_name: "Cb4Caller".into(),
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
            s.push(call_transfer(
                "Cb4Caller",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.push(expect_reject(
                "CALL out of PayableHAC abst context",
                "ActCallError(604): CallInAbst(455)",
            ));

            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.5",
            "PayableHAC transfer blocked",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C5", &cb5_contract())],
        steps: {
            let mut s = deploy_mint_drain("C5", &cb5_contract());
            s.push(call_transfer(
                "C5",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.push(expect_reject(
                "EXTACTION in PayableHAC abst context",
                "ActDisabled(363): action not supported in current call context",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.6",
            "PayableHAC throw rollback",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C6", &cb6_contract())],
        steps: {
            let mut s = deploy_mint_drain("C6", &cb6_contract());
            s.push(call_transfer(
                "C6",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.push(expect_reject(
                "throw inside PayableHAC aborts the tx",
                "ThrowAbort(652): VM return failed: 99u8",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.7",
            "PayableHAC write persisted",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C7", &cb7_contract())],
        steps: {
            let mut s = deploy_mint_drain("C7", &cb7_contract());
            s.push(call_transfer(
                "C7",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.extend(mint_verify());
            s.push(sandbox_call("C7", "check_marker"));
            s.push(verify_contains("persisted"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.8",
            "PermitHAC authorizes",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C8", &cb8_contract())],
        steps: {
            let mut s = deploy_mint_drain("C8", &cb8_contract());

            s.push(call_transfer(
                "C8",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))",
            ));
            s.extend(mint_verify());
            s.push(mint_drain());

            s.push(call_transfer(
                "C8",
                "var adr = address_ptr(1)\ntransfer_hac_from(adr, zhu_to_hac(10))",
            ));
            s.extend(mint_verify());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.9",
            "PermitHAC reject non-matching",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C9", &cb9_contract())],
        steps: {
            let mut s = deploy_mint_drain("C9", &cb9_contract());
            s.push(call_transfer(
                "C9",
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(200))",
            ));
            s.extend(mint_verify());
            s.push(mint_drain());

            s.push(call_transfer(
                "C9",
                "var adr = address_ptr(1)\ntransfer_hac_from(adr, zhu_to_hac(60))",
            ));
            s.push(expect_reject(
                "PermitHAC rejection rolls the tx back",
                "PermitHAC return error code 1",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CB.10",
            "Multi-PayableHAC ordering",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("C10", &cb10_contract())],
        steps: {
            let mut s = deploy_mint_drain("C10", &cb10_contract());

            s.push(call_transfer(
                "C10",
                "var adr = address_ptr(1)\n\
                 transfer_hac_to(adr, zhu_to_hac(10))\n\
                 transfer_hac_to(adr, zhu_to_hac(10))\n\
                 transfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.extend(mint_verify());
            s.push(sandbox_call("C10", "get_count"));
            s.push(verify_eq("3"));
            s
        },
    }));
}
