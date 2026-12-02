use crate::testing::*;

fn empty_contract() -> String {
    simple_contract("Empty", "")
}

fn lib_ref_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract LibRef {{ library [L: {{{{NOT_DEPLOYED}}}}]
function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}

fn inherit_ref_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract InheritRef {{ inherit [Base: {{{{NOT_DEPLOYED}}}}]
function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}

fn ping_contract() -> String {
    simple_contract(
        "Ping",
        r#"
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    fn try_compile(src: &str, label: &str) {
        match crate::testing::compile_fitsh_contract(src) {
            Ok(_) => println!("  [OK] {}", label),
            Err(e) => println!("  [SKIP] {} (placeholder): {:?}", label, e),
        }
    }
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&empty_contract()).is_ok(),
            "Empty"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&ping_contract()).is_ok(),
            "Ping"
        );
        try_compile(&lib_ref_contract(), "LibRef");
        try_compile(&inherit_ref_contract(), "InheritRef");
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEPL.1",
            "Empty contract deploy",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Empty", &empty_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Empty".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "deploy ok".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEPL.2",
            "Duplicate nonce deploy",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Ping1", &ping_contract()),
            make_contract_source("Ping2", &ping_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Ping1".into(),
                description: "D1".into(),
                gas_max: None,
            },
            TestStep::DeployContract {
                contract_name: "Ping2".into(),
                description: "D2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "both ok".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEPL.3",
            "Library undeployed addr",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("LibRef", &lib_ref_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LibRef".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Undeployed lib placeholder rejected".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("not found in context".into()),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEPL.4",
            "Inherit undeployed parent",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("InheritRef", &inherit_ref_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "InheritRef".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Undeployed parent placeholder rejected".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("not found in context".into()),
                },
            },
        ],
    }));
}
