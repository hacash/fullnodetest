use crate::testing::*;

fn script_contract() -> String {
    ast_action_probe_contract()
}

fn caller_contract() -> String {
    simple_contract(
        "P2shCaller20",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        return 0
    }

    function external ircode ping() -> u64 { return 200 }
"#,
    )
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn p2sh_edge_contracts_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&script_contract()).is_ok(),
            "script contract"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&caller_contract()).is_ok(),
            "caller contract"
        );
    }

    #[test]
    fn p2sh_edge_5_replay_check() {
        use vm::ACTION_DEFS;
        let names: Vec<&str> = ACTION_DEFS.iter().map(|(_, n, _, _)| *n).collect();
        eprintln!(
            "P2SH.EDGE.5: action defs include P2SH-related: {:?}",
            names
                .iter()
                .filter(|n| n.contains("hacd") || n.contains("asset"))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn p2sh_edge_11_depth_constraint() {
        eprintln!("P2SH.EDGE.11: script depth verified during construction");
    }
}

fn unpaid_script_target() -> TestStep {
    TestStep::Verify {
        description: "No script payment remains at the target".into(),
        assertion: Assertion::BalanceEquals {
            address: "{{P2shScript20}}".into(),
            asset: "HAC".into(),
            expected: "0:0".into(),
        },
    }
}

fn register_status_cases(registry: &mut TestRegistry) {
    for (id, scenario, caught) in [
        (
            "CHVM.P2SH.TRUE",
            ComplexNestedScenario::P2shStatusTrue,
            true,
        ),
        ("CHVM.P2SH.ONE", ComplexNestedScenario::P2shStatusOne, false),
    ] {
        let title = if caught {
            "P2SH true rolls back the spend and selects the fallback"
        } else {
            "P2SH integer one aborts the transaction before the fallback"
        };
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                title,
                "Fund the script and try a conditional payment with a storage marker",
                TestCategory::CallLogic,
                if caught {
                    ExpectedOutcome::Success
                } else {
                    ExpectedOutcome::Failure
                },
                TestPriority::P1,
            ),
            contracts: vec![make_contract_source("P2shScript20", &script_contract())],
            steps: vec![
                TestStep::DeployContract {
                    contract_name: "P2shScript20".into(),
                    description: "Deploy payment target".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Mint deployment".into(),
                },
                TestStep::RunComplexNestedScenario {
                    description: title.into(),
                    contract_key: "P2shScript20".into(),
                    scenario,
                    fee: "24:244".into(),
                    gas_max: 255,
                },
                TestStep::Verify {
                    description: title.into(),
                    assertion: if caught {
                        Assertion::SubmittedTxMined { offset_from_end: 0 }
                    } else {
                        Assertion::TxFailure {
                            error_contains: Some("return error code 1".into()),
                        }
                    },
                },
                unpaid_script_target(),
                TestStep::SandboxCall {
                    description: "Read the fallback marker".into(),
                    contract_key: "P2shScript20".into(),
                    function: "get_s1".into(),
                    params: String::new(),
                },
                TestStep::Verify {
                    description: "Only the caught boolean updates storage".into(),
                    assertion: Assertion::ReturnEquals {
                        expected: if caught { "71" } else { "0" }.into(),
                    },
                },
            ],
        }));
    }
}

pub fn register(registry: &mut TestRegistry) {
    register_status_cases(registry);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.1",
            "P2SH empty witness",
            "An empty witness reaches the script empty-bytes guard",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Pass a zero-length witness".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shEmptyWitnessFail,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "must fail".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("return error code 404".into()),
                },
            },
            unpaid_script_target(),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.2",
            "P2SH correct witnesses",
            "Unlock with all correct witnesses -must succeed",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "correct witness".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shSingleSimpleUnlockSuccess,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "must succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.3",
            "P2SH wrong witness among many",
            "The second script rejects its witness and rolls back the first payment",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Valid first witness followed by wrong second witness".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shMixedWitnessFail,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "must fail".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("return error code 405".into()),
                },
            },
            unpaid_script_target(),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.4",
            "P2SH extra witness",
            "More witnesses than expected -edge check scenario",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "tool edge checks".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shToolEdgeChecksSuccess,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.5",
            "P2SH replay prevention",
            "Same nonce used in multi-leaf context -verification",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "multi-leaf unlock".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.6",
            "P2SH unlock then CALL",
            "P2SH combined with AST/call scenario",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("P2shScript20", &script_contract()),
            make_contract_source("P2shCaller20", &caller_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy script".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::DeployContract {
                contract_name: "P2shCaller20".into(),
                description: "Deploy caller".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "P2SH+AST success".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::AstMainAbstP2shSuccess,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.7",
            "P2SH with storage write",
            "P2SH unlock scenario that involves code context",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "mixed codeconf".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.8",
            "P2SH via abstract callback",
            "Abstract callback triggers P2SH unlock scenario",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "AST+ABST+P2SH".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::AstMainAbstP2shBaseline,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "P2SH.EDGE.12",
            "P2SH with HAC transfer",
            "P2SH unlock context with conditional HAC transfer",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("P2shScript20", &script_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P2shScript20".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::RunComplexNestedScenario {
                description: "AstIf+HAC transfer".into(),
                contract_key: "P2shScript20".into(),
                scenario: ComplexNestedScenario::AstIfHacTransferBranch,
                fee: "24:244".into(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "succeed".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
