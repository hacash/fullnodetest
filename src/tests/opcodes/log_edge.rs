use crate::testing::*;

const CONTRACT: &str = "LogEdgeTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &log_edge_contract())]
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: format!("Deploy {}", CONTRACT),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
    ]
}

fn returns_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
    expected: &str,
) {
    let mut steps = deploy_steps();
    steps.push(TestStep::SandboxCall {
        description: format!("Call {}({})", function, params),
        contract_key: CONTRACT.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("Verify {} returned {}", function, expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contract(),
        steps,
    }));
}

fn reverts_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
    error_contains: &str,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: contract(),
        steps: vec![
            TestStep::DeployContract {
                contract_name: CONTRACT.to_string(),
                description: format!("Deploy {}", CONTRACT),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: format!("Call {}({})", function, params),
                contract_key: CONTRACT.to_string(),
                function: function.to_string(),
                params: params.to_string(),
            },
            TestStep::Verify {
                description: format!("Verify {} reverts with the pinned fault", function),
                assertion: Assertion::TxFailure {
                    error_contains: Some(error_contains.to_string()),
                },
            },
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    returns_case(
        registry,
        "1.20.1",
        "LogEdge: 9600-byte cap hit exactly",
        "7 x 1281 + 633 log bytes land exactly on the context budget",
        "log_cap_exact",
        "",
        "0",
    );
    reverts_case(
        registry,
        "1.20.2",
        "LogEdge: log cap exceeded",
        "The 8th 1281-byte log pushes the total past 9600 bytes",
        "log_cap_over",
        "",
        "log bytes limit exceeded",
    );
    reverts_case(
        registry,
        "1.20.3",
        "LogEdge: non-scalar LOG1 item faults",
        "LOG1 items must be scalars (raw bytecode with a list operand)",
        "op_log_nonscalar",
        "0:u64",
        "CastBeValueFail",
    );
}
