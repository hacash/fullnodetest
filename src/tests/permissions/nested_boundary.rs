use crate::testing::*;

fn nested_boundary_probe_contract() -> String {
    r#"
use pragma 0.1.0

contract NestedBoundary {
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var to = memory_get("reentry_to")
        if to is not nil {
            transfer_hac_to(to, zhu_to_hac(1))
        }
        return 0
    }

    function external ircode probe_view() -> u64 {
        return 7
    }

    function external ircode mark_main() -> u64 {
        var __sv_4_k = "main_marker"
        var __sv_4_v = "ok"
        var __sv_4_old = storage_load(__sv_4_k)
        if __sv_4_old is nil {
            storage_new(__sv_4_k, __sv_4_v, 100)
        } else {
            storage_edit(__sv_4_k, __sv_4_v)
        }
        return 0
    }

    function external ircode main_marker() -> bytes {
        var v = storage_load("main_marker")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode ext_body() -> u64 {
        transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(1))
        return 0
    }

    function ext_body_cc() {
        transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(1))
        end
    }

    function external ircode set_reentry_target(to: address) -> u64 {
        memory_put("reentry_to", to)
        return 0
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NEST.1",
            "AST+Main+P2SH+Abst nested success path",
            "AstIf/AstSelect nested flow with maincall, p2shcall and abstcall in one tx",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_probe_contract(),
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
                description: "Run AST/main/p2sh/abst nested success scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::AstMainAbstP2shSuccess,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::SandboxCall {
                description: "Read the slot the AST-wrapped main call marked".to_string(),
                contract_key: "NestedBoundary".to_string(),
                function: "main_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify mark_main committed its slot through the nested flow"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "ok".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify the P2SH leaf delivered its 2 HAC into the contract"
                    .to_string(),

                assertion: Assertion::BalanceEquals {
                    address: "{{NestedBoundary}}".to_string(),
                    asset: "hacash".to_string(),
                    expected: "2:248".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify nested success path".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NEST.2",
            "Contract call EXTACTION blocked",
            "Current VM core rejects EXTACTION inside a contract-call path.",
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
            TestStep::RunComplexNestedScenario {
                description: "Run contract-call EXTACTION failure scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::AstNestedExtActionFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify contract-call EXTACTION is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "action not supported in current call context".to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NEST.3",
            "Callcode EXTACTION blocked",
            "Current VM core rejects EXTACTION inside usecode context.",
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
            TestStep::RunComplexNestedScenario {
                description: "Run usecode EXTACTION failure scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::AstCallcodeExtActionFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify usecode EXTACTION is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "action not supported in current call context".to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NEST.4",
            "Reentry EXTACTION should fail",
            "Maincall EXTACTION enters contract and re-entry EXTACTION in PayableHAC must fail",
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
            TestStep::RunComplexNestedScenario {
                description: "Run re-entry EXTACTION failure scenario".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::AstReentryExtActionFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify re-entry EXTACTION is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "ActDisabled(363): action not supported in current call context"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NEST.5",
            "AstSelect guard + P2SH unlock combined tx",
            "AstSelect(min=0) wraps a failing maincall, then P2SH unlock+transfer executes at top level; both AST isolation and P2SH flow work in one tx",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "AstProbe".to_string(),
                description: "Deploy AST probe contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool to ensure deploy included".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Run AstSelect guard + P2SH unlock scenario".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::AstP2shFailGuardedBySelect,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify P2SH+AST combined tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
