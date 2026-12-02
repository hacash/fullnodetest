use crate::testing::*;

fn gas_test_contract() -> String {
    simple_contract(
        "GasTest",
        r#"
function external ircode ping() -> u64 { return 42 }
function external ircode add(a: u64, b: u64) -> u64 { return a + b }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&gas_test_contract()).is_ok(),
            "GasTest"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.GAS.1",
            // Node semantics: type-3 gas_max is wire-legal at any value and
            // deployment executes no user code, so gas_max=0 does not fail.
            "gas_max=0 deploy is admitted",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("GasTest", &gas_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "GasTest".into(),
                description: "gas=0".into(),
                gas_max: Some(0),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "deploy admitted".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.GAS.2",
            // Same as FN.GAS.1: minimal gas_max does not gate deployment.
            "gas_max=1 deploy is admitted",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("GasTest", &gas_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "GasTest".into(),
                description: "gas=1".into(),
                gas_max: Some(1),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "deploy admitted".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.GAS.3",
            "gas_max=32 deploy ok",
            "",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("GasTest3", &gas_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "GasTest3".into(),
                description: "gas=32".into(),
                gas_max: Some(32),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "deploy ok".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "ping".into(),
                contract_key: "GasTest3".into(),
                function: "ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "ping=42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
        ],
    }));
}
