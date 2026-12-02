use crate::testing::*;

fn deferred_gas_max() -> u8 {
    255
}

fn deploy_nested_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "NestedBoundary".to_string(),
            description: "Deploy NestedBoundary".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain txpool".to_string(),
        },
    ]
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
            "FN.P2SH.1",
            "Single leaf simple P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH single simple unlock".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shSingleSimpleUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Single simple P2SH unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.2",
            "Single leaf complex P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH single complex unlock".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shSingleComplexUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Single complex P2SH unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.3",
            "Multi-leaf canonical P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH multi-leaf canonical".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Multi-leaf canonical unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.4",
            "Wrong witness unlock failure",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH wrong witness".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shWrongWitnessFail,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(expect_reject(
                "wrong p2sh witness refused",
                "return error code 403",
            ));

            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.5",
            "P2SH tool edge checks",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH tool edge checks".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shToolEdgeChecksSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Edge checks pass, valid unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.6",
            "Odd leaf tree P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH odd leaf tree".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Odd-tree leaves unlock successfully".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.7",
            "Even leaf tree P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH even leaf tree".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Even-tree leaves unlock successfully".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.P2SH.8",
            "Mixed adrlibs/codeconf P2SH unlock",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: {
            let mut s = deploy_nested_steps();
            s.push(TestStep::RunComplexNestedScenario {
                description: "P2SH mixed adrlibs + codeconf".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: deferred_gas_max(),
            });
            s.push(TestStep::Verify {
                description: "Mixed adrlibs/codeconf unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));
}
