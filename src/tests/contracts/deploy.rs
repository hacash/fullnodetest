use crate::testing::*;

const LIB_MAGIC: u64 = 7391;

fn deploy_lib_link_library() -> String {
    r#"
use pragma 0.1.0

contract DeployLibLinkLib {
    function external ircode lib_magic() -> u64 {
        return 7391
    }
}
"#
    .to_string()
}

fn deploy_lib_link_host() -> String {
    r#"
use pragma 0.1.0

contract DeployLibLinkHost {
    library [
        Helper: {{DeployLibLinkLib}}
    ]

    function external ircode ask_lib() -> u64 {
        return Helper::lib_magic()
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.1.1",
            "Contract normal deployment",
            "Test normal contract deployment and verify address is correct",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "SimpleContract",
            &simple_contract(
                "SimpleContract",
                r#"function external ircode test() -> u64 { return 42 }"#,
            ),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "SimpleContract".to_string(),
                description: "Deploy simple contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call test() at the deployed address".to_string(),
                contract_key: "SimpleContract".to_string(),
                function: "test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the deployed code answers 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.1.2",
            "Duplicate deployment to same address failure",
            "Test duplicate deployment to same address should fail",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "SimpleContract",
            &simple_contract(
                "SimpleContract",
                r#"function external ircode test() -> u64 { return 42 }"#,
            ),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "SimpleContract".to_string(),
                description: "First deployment".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint first deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "SimpleContract".to_string(),
                description: "Duplicate deployment to same address".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint duplicate deployment".to_string(),
            },
            TestStep::Verify {
                description: "Verify duplicate deployment failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("already exists".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.1.4",
            "Deployment with constructor",
            "Test contract deployment with Construct abstract function",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "ConstructorTest",
            &constructor_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ConstructorTest".to_string(),
                description: "Deploy contract with constructor".to_string(),
                gas_max: Some(64),
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify constructor execution".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call is_initialized() on the deployed contract".to_string(),
                contract_key: "ConstructorTest".to_string(),
                function: "is_initialized".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify Construct stored the initialization marker".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "true".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.1.6",
            "Deployment with inheritance",
            "Test contract deployment with inheritance relationship",
            TestCategory::Contract,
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
                description: "Mint base deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify base deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::DeployContract {
                contract_name: "ChildContract".to_string(),
                description: "Deploy inheriting child contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify inheritance deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call child.call_base() on the deployed child".to_string(),
                contract_key: "ChildContract".to_string(),
                function: "call_base".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the child reaches the inherited parent function (100)"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.1.7",
            "Deployment with library linking",
            "Test contract deployment with library linking",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("DeployLibLinkLib", &deploy_lib_link_library()),
            make_contract_source("DeployLibLinkHost", &deploy_lib_link_host()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DeployLibLinkLib".to_string(),
                description: "Deploy the linked library contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint library deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify library deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::DeployContract {
                contract_name: "DeployLibLinkHost".to_string(),
                description: "Deploy the host contract that links the library".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint host deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify library-linking deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call host.ask_lib() through the linked library".to_string(),
                contract_key: "DeployLibLinkHost".to_string(),
                function: "ask_lib".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the linked library answered its own value".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: LIB_MAGIC.to_string(),
                },
            },
        ],
    }));
}
