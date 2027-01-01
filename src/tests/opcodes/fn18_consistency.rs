use crate::testing::*;

fn c1_v1() -> String {
    simple_contract(
        "C1V1",
        r#"
abstract Change() { return 0 }
function external ircode write_data() -> u64 {
    var old = storage_load("data")
    if old is nil { storage_new("data", "v1", 100) } else { storage_edit("data", "v1") }
    return 1
}
function external ircode read_data() -> bytes {
    var v = storage_load("data"); if v is nil { return "" }; return v
}
"#,
    )
}
fn c1_v2() -> String {
    simple_contract(
        "C1V2",
        r#"
function external ircode read_data() -> bytes {
    var v = storage_load("data"); if v is nil { return "" }; return v
}
function external ircode version() -> u64 { return 2 }
"#,
    )
}

fn c2_v1() -> String {
    simple_contract(
        "C2V1",
        r#"
abstract Change() { return 0 }
function external ircode f1() -> u64 { return 1 }
"#,
    )
}
fn c2_v2() -> String {
    simple_contract(
        "C2V2",
        r#"
function external ircode f1() -> u64 { return 1 }
function external ircode f2() -> u64 { return 2 }
"#,
    )
}

fn c3_v1() -> String {
    simple_contract(
        "C3V1",
        r#"
abstract Change() { return 0 }
function external ircode f1() -> u64 { return 10 }
"#,
    )
}
fn c3_v2() -> String {
    simple_contract(
        "C3V2",
        r#"
function external ircode other() -> u64 { return 20 }
"#,
    )
}

fn sync_v1() -> String {
    simple_contract(
        "SyncV1",
        r#"
abstract Change() { return 0 }
function external ircode val() -> u64 { return 1 }
"#,
    )
}
fn sync_v2() -> String {
    simple_contract(
        "SyncV2",
        r#"
function external ircode val() -> u64 { return 2 }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    fn a(s: &str, l: &str) {
        assert!(crate::testing::compile_fitsh_contract(s).is_ok(), "{}", l);
    }
    #[test]
    fn all_compile() {
        a(&c1_v1(), "C1V1");
        a(&c1_v2(), "C1V2");
        a(&c2_v1(), "C2V1");
        a(&c2_v2(), "C2V2");
        a(&c3_v1(), "C3V1");
        a(&c3_v2(), "C3V2");
        a(&sync_v1(), "SV1");
        a(&sync_v2(), "SV2");
    }
}

fn d(c: &str) -> TestStep {
    TestStep::DeployContract {
        contract_name: c.into(),
        description: "D".into(),
        gas_max: None,
    }
}
fn m() -> TestStep {
    TestStep::MintBlock {
        description: "M".into(),
    }
}
fn dr() -> TestStep {
    TestStep::MintBlockDrain {
        description: "Dr".into(),
    }
}
fn sb(c: &str, f: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: "".into(),
    }
}
fn eq(e: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals { expected: e.into() },
    }
}
fn ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}
fn upd(k: &str, n: &str) -> TestStep {
    TestStep::UpdateContract {
        description: "upd".into(),
        contract_key: k.into(),
        new_contract_name: n.into(),
        gas_max: None,
    }
}
fn tx(c: &str, f: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: f.into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("C.{}()\nreturn 0", f),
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

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.CONSIST.1",
            "Storage persists",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("C1V1", &c1_v1()),
            make_contract_source("C1V2", &c1_v2()),
        ],
        steps: vec![
            d("C1V1"),
            m(),
            dr(),
            tx("C1V1", "write_data"),
            m(),
            ok(),
            dr(),
            sb("C1V1", "read_data"),
            eq("v1"),
            upd("C1V1", "C1V2"),
            m(),
            dr(),
            sb("C1V1", "read_data"),
            eq("v1"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.CONSIST.2",
            "New function f2",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("C2V1", &c2_v1()),
            make_contract_source("C2V2", &c2_v2()),
        ],
        steps: vec![
            d("C2V1"),
            m(),
            dr(),
            sb("C2V1", "f1"),
            eq("1"),
            upd("C2V1", "C2V2"),
            m(),
            dr(),
            sb("C2V1", "f2"),
            eq("2"),
            sb("C2V1", "f1"),
            eq("1"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.CONSIST.3",
            "Rejected update preserves f1",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("C3V1", &c3_v1()),
            make_contract_source("C3V2", &c3_v2()),
        ],
        steps: vec![
            d("C3V1"),
            m(),
            dr(),
            sb("C3V1", "f1"),
            eq("10"),
            upd("C3V1", "C3V2"),
            expect_reject(
                "update whose hook is missing on the old code",
                "abst call Append not found in",
            ),
            TestStep::CallContractFitsh {
                description: "Old f1 still returns 10 after the rejected update".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("C".into(), "C3V1".into())],
                fit_body: "assert C.f1() == (10 as u64)\nreturn 0".into(),
            },
            m(),
            dr(),
            sb("C3V1", "f1"),
            eq("10"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.SYNC.1",
            "Update then call",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("SV1", &sync_v1()),
            make_contract_source("SV2", &sync_v2()),
        ],
        steps: vec![
            d("SV1"),
            m(),
            dr(),
            sb("SV1", "val"),
            eq("1"),
            upd("SV1", "SV2"),
            tx("SV1", "val"),
            m(),
            ok(),
            dr(),
            sb("SV1", "val"),
            eq("2"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.SYNC.2",
            "Call then update",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("SV1", &sync_v1()),
            make_contract_source("SV2", &sync_v2()),
        ],
        steps: vec![
            d("SV1"),
            m(),
            dr(),
            sb("SV1", "val"),
            eq("1"),
            tx("SV1", "val"),
            upd("SV1", "SV2"),
            m(),
            ok(),
            dr(),
            sb("SV1", "val"),
            eq("2"),
        ],
    }));
}
