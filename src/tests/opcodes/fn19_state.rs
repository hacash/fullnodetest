use crate::testing::*;

fn state_contract() -> String {
    simple_contract(
        "StateTest",
        r#"
function external ircode write(key: bytes, value: bytes, period: u64) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, value, period) } else { storage_edit(key, value) }
    return 1
}
function external ircode write_p1(key: bytes, value: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, value, 1) } else { storage_edit(key, value) }
    return 1
}
function external ircode read(key: bytes) -> bytes {
    var v = storage_load(key); if v is nil { return "" }; return v
}
function external ircode stat_flag(key: bytes) -> u64 {
    var st = storage_stat(key); if st is nil { return 0 }; return 1
}
function external ircode recover_key(key: bytes, period: u64) -> u64 {
    storage_recv(key, period); return 1
}
function external ircode rent_key(key: bytes, period: u64) -> u64 {
    storage_rent(key, period); return 1
}
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&state_contract()).is_ok(),
            "StateTest"
        );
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
fn sb(c: &str, f: &str, p: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: p.into(),
    }
}
fn eq(e: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals { expected: e.into() },
    }
}
fn contains(e: &str) -> TestStep {
    TestStep::Verify {
        description: "contains".into(),
        assertion: Assertion::ReturnContains {
            substring: e.into(),
        },
    }
}
fn ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}
fn advance(blocks: u64) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: format!("adv {}", blocks),
        blocks,
        password: "123457".into(),
        fee: "1:248".into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    }
}
fn tx(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 64,
        lib_bindings: vec![("S".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.LIVE",
            "LIVE",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"orig\")"),
            m(),
            ok(),
            dr(),
            sb("ST", "read", "0x6b:bytes"),
            eq("orig"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.EDIT",
            "EDIT",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"orig\")"),
            m(),
            ok(),
            dr(),
            sb("ST", "read", "0x6b:bytes"),
            eq("orig"),
            tx("ST", "S.write(\"k\",\"edited\",100)"),
            m(),
            ok(),
            dr(),
            sb("ST", "read", "0x6b:bytes"),
            eq("edited"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.EXP_L",
            "EXP_L",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"val\")"),
            m(),
            ok(),
            dr(),
            advance(101),
            sb("ST", "read", "0x6b:bytes"),
            eq(""),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.EXP_S",
            "EXP_S: SSTAT nil",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"val\")"),
            m(),
            ok(),
            dr(),
            advance(101),
            sb("ST", "stat_flag", "0x6b:bytes"),
            eq("0"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.RECV",
            "RECV: recover window",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"saved\")"),
            m(),
            ok(),
            dr(),
            tx("ST", "S.recover_key(\"k\",100)"),
            m(),
            ok(),
            dr(),
            advance(101),
            tx("ST", "S.rent_key(\"k\",100)"),
            m(),
            ok(),
            dr(),
            sb("ST", "read", "0x6b:bytes"),
            contains("saved"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.EXP_F",
            "EXP_F",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"val\")"),
            m(),
            ok(),
            dr(),
            advance(500),
            sb("ST", "stat_flag", "0x6b:bytes"),
            eq("0"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STATE.NEW",
            "NEW",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("ST", &state_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "S.write_p1(\"k\",\"old\")"),
            m(),
            ok(),
            dr(),
            advance(500),
            tx("ST", "S.write(\"k\",\"newvalue\",100)"),
            m(),
            ok(),
            dr(),
            sb("ST", "read", "0x6b:bytes"),
            eq("newvalue"),
        ],
    }));
}
