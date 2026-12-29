use crate::testing::contracts::{ast_action_probe_contract, nested_boundary_contract};
use crate::testing::*;

fn deploy_probe(cname: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: "D".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn sb(cname: &str, func: &str) -> TestStep {
    TestStep::SandboxCall {
        description: func.into(),
        contract_key: cname.into(),
        function: func.into(),
        params: "".into(),
    }
}

fn v_eq(expected: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals {
            expected: expected.into(),
        },
    }
}

fn scenario(cname: &str, s: ComplexNestedScenario) -> TestStep {
    TestStep::RunComplexNestedScenario {
        description: "run".into(),
        contract_key: cname.into(),
        scenario: s,
        fee: "24:244".into(),
        gas_max: 255,
    }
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
            "FN.AST.1",
            "AstIf if-branch success",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario("P", ComplexNestedScenario::AstIfSingleIfSuccess));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(sb("P", "get_s1"));
            s.push(v_eq("101"));
            s.push(sb("P", "get_s2"));
            s.push(v_eq("202"));
            s.push(sb("P", "get_s3"));
            s.push(v_eq("0"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.2",
            "AstIf else-branch",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario(
                "P",
                ComplexNestedScenario::AstIfSingleElseOnCondFail,
            ));
            s.push(sb("P", "get_s1"));
            s.push(v_eq("0"));
            s.push(sb("P", "get_s2"));
            s.push(v_eq("0"));
            s.push(sb("P", "get_s3"));
            s.push(v_eq("333"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.3",
            "AstSelect min=0 all fail",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario("P", ComplexNestedScenario::AstSelectMin0AllFail));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.4",
            "AstSelect min=2 multi success",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario("P", ComplexNestedScenario::AstSelectMultiSuccess));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.5",
            "AstSelect min=2 max=2",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario(
                "P",
                ComplexNestedScenario::AstSelectMinNStopsAtMax,
            ));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.6",
            "AstIf+AstSelect nested",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario(
                "P",
                ComplexNestedScenario::AstIfSelectMixedSnapshotRecover,
            ));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(sb("P", "get_s1"));
            s.push(v_eq("10"));
            s.push(sb("P", "get_s2"));
            s.push(v_eq("0"));
            s.push(sb("P", "get_s3"));
            s.push(v_eq("0"));
            s.push(sb("P", "get_s4"));
            s.push(v_eq("40"));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.7",
            "Nested EXTACTION fail",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("NB", &nested_boundary_contract())],
        steps: {
            let mut s = deploy_probe("NB");
            s.push(scenario(
                "NB",
                ComplexNestedScenario::AstNestedExtActionFail,
            ));
            s.push(expect_reject(
                "nested EXTACTION refused",
                "ActDisabled(363): action not supported in current call context",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AST.8",
            "AstIf HAC transfer",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("P", &ast_action_probe_contract())],
        steps: {
            let mut s = deploy_probe("P");
            s.push(scenario("P", ComplexNestedScenario::AstIfHacTransferBranch));
            s.push(TestStep::Verify {
                description: "tx ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(sb("P", "get_s1"));
            s.push(v_eq("1"));
            s.push(sb("P", "get_s2"));
            s.push(v_eq("202"));
            s.push(sb("P", "get_s3"));
            s.push(v_eq("0"));
            s.push(sb("P", "cb_count"));
            s.push(v_eq("1"));
            s
        },
    }));
}
