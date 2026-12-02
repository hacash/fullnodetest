use crate::testing::*;

fn deploy_probe_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {} deployment block", contract_name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain txpool after {} deployment", contract_name),
        },
    ]
}

fn sandbox_get_step(contract_key: &str, function: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("SandboxCall {}.{}()", contract_key, function),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: "".to_string(),
    }
}

fn verify_eq(expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify return == {}", expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.1",
            "AstIf single-layer success branch",
            "AstIf condition succeeds, if-branch commits and else-branch is skipped",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf single-layer success scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfSingleIfSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("101"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("202"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.2",
            "AstIf single-layer cond-fail else branch",
            "AstIf condition failure rolls back cond effects and commits else branch",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf single-layer cond-fail scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfSingleElseOnCondFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("333"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.3",
            "AstIf nested inner-else semantics",
            "Outer if succeeds, inner cond fails -> inner else branch commits with cond rollback",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf nested scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfNestedInnerElse,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("33"));
            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("44"));
            steps.push(sandbox_get_step("AstProbe", "get_s5"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.4",
            "AstSelect min=0 all-fail path",
            "AstSelect(min=0) succeeds when all children fail and no failed-child state leaks",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect min=0 all-fail scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectMin0AllFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.5",
            "AstSelect one-success among failures",
            "AstSelect(min=1,max=3) commits exactly successful child side effects",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect one-success scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectOneSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("20"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.6",
            "AstSelect multi-success with failed-child rollback",
            "AstSelect(min=2,max=3) keeps successful child commits and rolls back failed child changes",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect multi-success scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectMultiSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("11"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("33"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.7",
            "AstSelect all-success + asset state check",
            "AstSelect(create_list) all children succeed and post-state includes expected Asset#1001 balance",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect all-success scenario with asset transfer".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectAllSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("101"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("202"));
            steps.push(TestStep::Verify {
                description: "Verify contract Asset#1001 balance is 5".to_string(),
                assertion: Assertion::BalanceEquals {
                    address: "{{AstProbe}}".to_string(),
                    asset: "asset:1001".to_string(),
                    expected: "5".to_string(),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.8",
            "AstIf + AstSelect mixed nested rollback",
            "Nested AstIf inside AstSelect fails in branch and is isolated by outer AstSelect snapshot/recover",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf+AstSelect mixed nested snapshot scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfSelectMixedSnapshotRecover,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("10"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("40"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.9",
            "Maincall+Abst+P2SH snapshot/restore",
            "Failing maincall child with memory/global/ext-action is rolled back before successful p2sh+abst path",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run rollback-heavy maincall+abst+p2sh scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstMainAbstP2shRollbackHeavy,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s6"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "cb_count"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "cb_mem_nil"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "cb_glb_nil"));
            steps.push(verify_eq("1"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.10",
            "AST rollback gas monotonicity",
            "Rollback-heavy nested scenario consumes more gas than baseline and still preserves snapshot semantics",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().gas().edge()),
        contracts: vec![
            make_contract_source("AstProbeBase", &ast_action_probe_contract()),
            make_contract_source("AstProbeHeavy", &ast_action_probe_contract()),
        ],
        steps: {
            let mut steps = deploy_probe_steps("AstProbeBase");
            steps.extend(deploy_probe_steps("AstProbeHeavy"));

            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run baseline maincall+abst+p2sh scenario".to_string(),
                contract_key: "AstProbeBase".to_string(),
                scenario: ComplexNestedScenario::AstMainAbstP2shBaseline,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::StoreLastVmGas {
                description: "Remember baseline vm gas".to_string(),
                variable: "ast_baseline_gas".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Baseline gas should be positive".to_string(),
                assertion: Assertion::GasUsedAtLeast { min: 1 },
            });

            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run rollback-heavy scenario for gas comparison".to_string(),
                contract_key: "AstProbeHeavy".to_string(),
                scenario: ComplexNestedScenario::AstMainAbstP2shRollbackHeavy,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify rollback-heavy gas > baseline gas".to_string(),
                assertion: Assertion::GasUsedGreaterThanVar {
                    variable: "ast_baseline_gas".to_string(),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.11",
            "AstSelect max=0 skips all children",
            "AstSelect(min=0,max=0) executes no children yet parent succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect max=0 scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectMaxZeroSkipsAll,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.12",
            "AstIf cond=nop takes if-branch",
            "AstIf with nop (empty AstSelect) cond always succeeds and if-branch commits",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf nop-cond scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfCondNopTakesIfBranch,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("111"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.13",
            "AstSelect stops after max=2 successes, skips 3rd child",
            "AstSelect(min=2,max=2) with 3 children executes only first 2 and skips 3rd",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect min=2 max=2 with 3 children".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectMinNStopsAtMax,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("2"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.14",
            "AstSelect multi-success ordering",
            "AstSelect(min=1,max=3) with 3 successful children commits all state writes in order",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "AstProbe",
            &ast_action_probe_contract(),
        )],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect 3-success scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectOrderMultiSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("2"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("3"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.15",
            "AstIf chain depth=3 all succeed",
            "Deep AstIf chain with 3 levels: all conditions succeed and deepest branch commits storage",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf depth=3 chain".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfDeepChainDepth4AllSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("10"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("20"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("30"));
            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("40"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.16",
            "AstIf inner failure isolated by outer AstSelect",
            "AstSelect(min=2) wraps AstIf where cond succeeds but if-branch fails; inner rollback isolates, outer select still meets min=2 via other children",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf fail isolation by AstSelect".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfDeepInnerFailIsolatedBySelect,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("11"));

            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));

            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("0"));

            steps.push(sandbox_get_step("AstProbe", "get_s5"));
            steps.push(verify_eq("55"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.17",
            "AstSelect(min=0) failing children rollback state writes",
            "AstSelect(min=0) children write storage then fail; all state is rolled back and parent succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect state-write rollback scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectStateWriteRollback,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.18",
            "AstIf with HAC transfer in if-branch",
            "AstIf cond succeeds, if-branch transfers HAC to the contract via maincall and marks storage; else-branch skipped",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstIf HAC transfer scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstIfHacTransferBranch,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("202"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "cb_count"));
            steps.push(verify_eq("1"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.19",
            "AstSelect(min=3) one fail then three successes",
            "AstSelect(min=3,max=4) with 4 children: first fails, 2nd-4th succeed; fails state rolls back",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run AstSelect 1-fail-3-success scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstSelectOneFailThreeSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("0"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("20"));
            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("30"));
            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("40"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AST.20",
            "AstSelect+AstIf layered gas profile with HAC callback",
            "AstSelect(min=2,max=3) with AstIf inner containing HAC callback + 2 simple children; all commit and report gas",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().gas().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_probe_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Run mixed depth AST gas profile".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstMixedDeepGasProfile,
                fee: "24:244".to_string(),
                gas_max: 255,
            });
            steps.push(TestStep::Verify {
                description: "Verify tx success".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(sandbox_get_step("AstProbe", "get_s1"));
            steps.push(verify_eq("1"));
            steps.push(sandbox_get_step("AstProbe", "get_s2"));
            steps.push(verify_eq("22"));

            steps.push(sandbox_get_step("AstProbe", "get_s3"));
            steps.push(verify_eq("0"));

            steps.push(sandbox_get_step("AstProbe", "get_s4"));
            steps.push(verify_eq("44"));
            steps.push(sandbox_get_step("AstProbe", "get_s5"));
            steps.push(verify_eq("55"));
            steps.push(sandbox_get_step("AstProbe", "cb_count"));
            steps.push(verify_eq("1"));
            steps.push(TestStep::Verify {
                description: "Mixed profile gas should be positive".to_string(),
                assertion: Assertion::GasUsedAtLeast { min: 1 },
            });
            steps
        },
    }));
}
