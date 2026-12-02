use crate::testing::*;

fn sec_contract() -> String {
    simple_contract(
        "SecTest",
        r#"
function external ircode use_nonce(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is not nil { throw 201 }
    storage_new(key, "used", 100)
    return 1
}
function external ircode overdraft() -> u64 {
    transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(999999999))
    return 0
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
            crate::testing::compile_fitsh_contract(&sec_contract()).is_ok(),
            "SecTest"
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

fn ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}
fn fail() -> TestStep {
    TestStep::Verify {
        description: "must fail".into(),
        assertion: Assertion::TxFailure {
            error_contains: None,
        },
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
fn tx(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.SEC.NONCE.1",
            "Nonce replay rejected",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("ST", &sec_contract())],
        steps: vec![
            d("ST"),
            m(),
            dr(),
            tx("ST", "C.use_nonce(\"n1\")"),
            m(),
            ok(),
            dr(),
            tx("ST", "C.use_nonce(\"n1\")"),
            TestStep::Verify {
                description: "replayed nonce rejected by contract (ThrowAbort 201)".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort".into()),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.SEC.CALL.1",
            "Call undeployed contract",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::CallContractFitsh {
                description: "call non-existent".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("X".to_string(), "NonExistent".to_string())],
                fit_body: "X.ping()\nreturn 0".to_string(),
            },
            expect_reject(
                "lib binding to an undeployed contract",
                "Contract NonExistent not found in context",
            ),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.SEC.BAL.1",
            "Balance overdraft",
            "",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "overdraft".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    7,
                    "DiaToTrs",
                    serde_json::json!({
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "diamonds": "AAAAAA"
                    }),
                )],
            },
            m(),
            fail(),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.SEC.DEPL.1",
            "Invalid bytecode deploy",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Empty", &simple_contract("Empty", ""))],
        steps: vec![
            d("Empty"),
            m(),
            dr(),
            TestStep::CallContractFitsh {
                description: "call missing fn".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("E".to_string(), "Empty".to_string())],
                fit_body: "E.nonexistent()\nreturn 0".to_string(),
            },
            m(),
            fail(),
        ],
    }));
}
