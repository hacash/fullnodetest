use crate::testing::*;

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "LanguageFeaturesTest".to_string(),
            description: "Deploy language features test contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
    ]
}

fn call_step(function: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Call {}()", function),
        contract_key: "LanguageFeaturesTest".to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn returns(expected: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.1",
            "list {} keyword form",
            "Test list { 1 2 3 } space-separated syntax",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify list{} syntax compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_list_keyword", ""));
            steps.push(returns("1", "Verify length(list { 1 2 3 }) is 3"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.2",
            "Block expression contract compile",
            "Current fullnodedev accepts block expressions in contract deployment.",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageBlockExprTest",
            &language_block_expr_contract(),
        )],
        steps: vec![TestStep::DeployContract {
            contract_name: "LanguageBlockExprTest".to_string(),
            description: "Deploy block-expression contract".to_string(),
            gas_max: None,
        }],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.3",
            "bind macro",
            "Test bind prefix = \"key_\" macro binding",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify bind macro compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_bind", ""));
            steps.push(returns(
                "1",
                "Verify the bind expansion \"key_\" ++ \"1\" equals \"key_1\"",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.4",
            "Compound assignment *=",
            "Test x *= 2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify compound *= compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_mul_assign", "21:u64"));
            steps.push(returns("42", "Verify 21 *= 2 is 42"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.5",
            "Compound assignment /=",
            "Test x /= 2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify compound /= compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_div_assign", "85:u64"));
            steps.push(returns("42", "Verify 85 /= 2 is 42"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.6",
            "Boolean literal true",
            "Test if true { return 1 }",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify boolean true compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_bool_true", ""));
            steps.push(returns("1", "Verify `if true` took the true branch"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.13.7",
            "Boolean literal false",
            "Test if false { return 1 } else { return 0 }",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LanguageFeaturesTest",
            &language_features_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify boolean false compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(call_step("test_bool_false", ""));
            steps.push(returns("0", "Verify `if false` skipped the true branch"));
            steps
        },
    }));
}
