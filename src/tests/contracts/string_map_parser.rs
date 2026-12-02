use crate::testing::*;

const SINGLE_DOC: &str = "{1:idkey123}";
const MULTI_DOC: &str = "{1:idkey123,user_2:abc_123,Z9:k_0}";
const EMPTY_DOC: &str = "{}";
const INVALID_SPACE_DOC: &str = "{1:id key123}";
const INVALID_QUOTE_DOC: &str = "{1:\"idkey123\"}";

fn doc_param(doc: &str) -> String {
    format!("0x{}:bytes", hex::encode(doc.as_bytes()))
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "StringMapParser".to_string(),
            description: "Deploy string map parser contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint parser deployment transaction".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain parser deployment pool".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StringMapParserHarness".to_string(),
            description: "Deploy string map parser harness".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint harness deployment transaction".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain harness deployment pool".to_string(),
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    let contracts = vec![
        make_contract_source("StringMapParser", &string_map_parser_contract()),
        make_contract_source(
            "StringMapParserHarness",
            &string_map_parser_harness_contract(),
        ),
    ];

    let mut steps_546 = deploy_steps();
    steps_546.push(TestStep::SandboxCall {
        description: "Parse one compact key/value pair".to_string(),
        contract_key: "StringMapParserHarness".to_string(),
        function: "parse_single_ok".to_string(),
        params: doc_param(SINGLE_DOC),
    });
    steps_546.push(TestStep::Verify {
        description: "Verify single pair parsing".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "0".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.6",
            "Parse compact single key/value map",
            "Parse {1:idkey123} and verify the returned map contains the expected key/value pair",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_546,
    }));

    let mut steps_547 = deploy_steps();
    steps_547.push(TestStep::SandboxCall {
        description: "Parse multiple key/value pairs with underscores".to_string(),
        contract_key: "StringMapParserHarness".to_string(),
        function: "parse_multi_ok".to_string(),
        params: doc_param(MULTI_DOC),
    });
    steps_547.push(TestStep::Verify {
        description: "Verify multi-pair parsing".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "0".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.7",
            "Parse compact multi key/value map",
            "Parse multiple key/value pairs and verify letters, digits, and underscores all round-trip into the returned map",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_547,
    }));

    let mut steps_548 = deploy_steps();
    steps_548.push(TestStep::SandboxCall {
        description: "Parse empty compact map".to_string(),
        contract_key: "StringMapParserHarness".to_string(),
        function: "parse_empty_ok".to_string(),
        params: doc_param(EMPTY_DOC),
    });
    steps_548.push(TestStep::Verify {
        description: "Verify empty map parsing".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "0".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.8",
            "Parse empty compact map",
            "Accept {} and return an empty map",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: contracts.clone(),
        steps: steps_548,
    }));

    let mut steps_549 = deploy_steps();
    steps_549.push(TestStep::SandboxCall {
        description: "Return errno for spaces inside token".to_string(),
        contract_key: "StringMapParserHarness".to_string(),
        function: "parse_errno".to_string(),
        params: doc_param(INVALID_SPACE_DOC),
    });
    steps_549.push(TestStep::Verify {
        description: "Verify invalid space returns errno=1".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.9",
            "Return errno for invalid characters in compact map",
            "Return errno=1 when the parser encounters any character outside letters, digits, and underscore",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_549,
    }));

    let mut steps_550 = deploy_steps();
    steps_550.push(TestStep::SandboxCall {
        description: "Return errno for quoted value".to_string(),
        contract_key: "StringMapParserHarness".to_string(),
        function: "parse_errno".to_string(),
        params: doc_param(INVALID_QUOTE_DOC),
    });
    steps_550.push(TestStep::Verify {
        description: "Verify quoted value returns errno=1".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.10",
            "Return errno for quoted compact map values",
            "Return errno=1 when the simplified parser sees quote characters instead of bare identifier tokens",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts,
        steps: steps_550,
    }));
}
