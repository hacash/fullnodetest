use crate::testing::*;

fn env_contract() -> String {
    simple_contract(
        "EnvTest",
        r#"
function external ircode get_height() -> u64 { return block_height() }
function external ircode get_author() -> address { return block_author_addr() }
function external ircode get_main() -> address { return tx_main_addr() }
function external ircode get_ctx() -> address { return context_address() }
function external ircode ping() -> u64 { return 14 }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&env_contract()).is_ok(),
            "EnvTest"
        );
    }
}

fn ds(cname: &str) -> Vec<TestStep> {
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

fn sb(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: func.into(),
        contract_key: cname.into(),
        function: func.into(),
        params: params.into(),
    }
}

fn tx_call(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: func.into(),
        password: "123457".into(),
        fee: "".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
        fit_body: format!("C.{}({})\nreturn 0", func, params),
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ENV.1",
            "block_height increases",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("E", &env_contract())],
        steps: {
            let mut s = ds("E");
            s.push(sb("E", "get_height", ""));
            s.push(TestStep::Verify {
                description: "h1 ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::EnsureHeightAdvance {
                description: "advance 5".into(),
                blocks: 5,
                password: "123457".into(),
                fee: "".into(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
            });
            s.push(sb("E", "get_height", ""));
            s.push(TestStep::Verify {
                description: "h2 ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ENV.2",
            "block_author_addr",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("E", &env_contract())],
        steps: {
            let mut s = ds("E");
            s.push(sb("E", "get_author", ""));
            s.push(TestStep::Verify {
                description: "author ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ENV.3",
            "tx_main_addr",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("E", &env_contract())],
        steps: {
            let mut s = ds("E");
            s.push(tx_call("E", "get_main", ""));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "main ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ENV.4",
            "context_address",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("E", &env_contract())],
        steps: {
            let mut s = ds("E");

            s.push(sb("E", "get_ctx", ""));
            s.push(TestStep::Verify {
                description: "ctx addr".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));
}
