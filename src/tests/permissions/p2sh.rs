use crate::testing::*;

fn p2sh_delivered_hac(unlocked_leaves: u64) -> String {
    format!("{}:248", 2 * unlocked_leaves)
}

fn verify_p2sh_delivery(description: &str, unlocked_leaves: u64) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::BalanceEquals {
            address: "{{NestedBoundary}}".to_string(),
            asset: "hacash".to_string(),
            expected: p2sh_delivered_hac(unlocked_leaves),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.1",
            "P2SH single simple unlock",
            "Build one-leaf scriptmh address from lockbox script and unlock successfully",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run P2SH single simple script scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shSingleSimpleUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify the unlocked script paid its 2 HAC into the contract",
                1,
            ),
            TestStep::Verify {
                description: "Verify single simple P2SH unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.2",
            "P2SH single complex unlock",
            "Build one-leaf scriptmh address with libs and run complex lockbox logic successfully",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run P2SH single complex script scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shSingleComplexUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify the complex-lockbox unlock paid its 2 HAC into the contract",
                1,
            ),
            TestStep::Verify {
                description: "Verify single complex P2SH unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.3",
            "P2SH multi-leaf tree unlock",
            "Build multi-script canonical tree, verify order-independent address, unlock selected leaf",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run P2SH multi-leaf canonical tree scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify the selected leaf's unlock paid its 2 HAC into the contract",
                1,
            ),
            TestStep::Verify {
                description: "Verify multi-leaf P2SH unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.4",
            "P2SH wrong witness should fail",
            "UnlockScriptProve uses wrong witness bytes, lockbox must reject execution",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run wrong witness failure scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shWrongWitnessFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify wrong P2SH witness is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("p2sh transfer authorize".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.5",
            "P2SH tool edge checks",
            "Validate duplicate leaf rejection/index overflow/oversized witness checks then run valid unlock",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run P2SH tool edge-check scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shToolEdgeChecksSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify the edge-checked leaf still delivered its 2 HAC",
                1,
            ),
            TestStep::Verify {
                description: "Verify edge checks pass and valid unlock succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.6",
            "P2SH odd leaf tree multi unlock",
            "Build a 3-leaf canonical tree and prove each leaf can unlock the same scriptmh address",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run odd-count multi-leaf P2SH scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify all three odd-tree leaves delivered their 2 HAC each",
                3,
            ),
            TestStep::Verify {
                description: "Verify all odd-tree leaves can unlock successfully".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.7",
            "P2SH even leaf tree multi unlock",
            "Build a 4-leaf canonical tree and prove each leaf can unlock the same scriptmh address",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run even-count multi-leaf P2SH scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify all four even-tree leaves delivered their 2 HAC each",
                4,
            ),
            TestStep::Verify {
                description: "Verify all even-tree leaves can unlock successfully".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.8",
            "P2SH mixed adrlibs and codeconf unlock",
            "Use mixed adrlibs plus Bytecode/IRNode lockboxes in one tree and verify all leaves unlock successfully",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run mixed adrlibs+codeconf/codetype P2SH scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            verify_p2sh_delivery(
                "Verify all four adrlibs/codeconf leaves delivered their 2 HAC each",
                4,
            ),
            TestStep::Verify {
                description: "Verify mixed adrlibs and codeconf leaves unlock successfully".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
