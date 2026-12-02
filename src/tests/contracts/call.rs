use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.3.1",
            "Contract normal call",
            "Test ContractMainCall normally calls contract function",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify call succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "Submit a main call to CallTest.call_this_test() and assert 42"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("CallTest".to_string(), "CallTest".to_string())],
                fit_body: r#"var r = CallTest.call_this_test()
assert r == 42
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the main call transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify the main call was accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call call_this_test() on the deployed contract".to_string(),
                contract_key: "CallTest".to_string(),
                function: "call_this_test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the called function returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.3.3",
            "Call non-existent function failure",
            "Test calling non-existent function should fail",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call a function absent from the deployed contract".to_string(),
                contract_key: "CallTest".to_string(),
                function: "no_such_function".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify call non-existent function failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallNotExist".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.3.1",
            "this.method() call",
            "Test CALLTHIS calls current contract method",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call call_this_test()".to_string(),
                contract_key: "CallTest".to_string(),
                function: "call_this_test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify this.method() returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.3.2",
            "self.method() call",
            "Test CALLSELF calls self contract method",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call call_self_test()".to_string(),
                contract_key: "CallTest".to_string(),
                function: "call_self_test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify self.method() returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.3.3",
            "super.method() call",
            "Test CALLSUPER calls parent contract method",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("BaseContract", &base_contract()),
            make_contract_source("ChildContract", &child_contract("{{BaseContract}}")),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BaseContract".to_string(),
                description: "Deploy base class contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "ChildContract".to_string(),
                description: "Deploy inheriting child contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call child.call_base()".to_string(),
                contract_key: "ChildContract".to_string(),
                function: "call_base".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify super.method() returns 100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
        ],
    }));
}
