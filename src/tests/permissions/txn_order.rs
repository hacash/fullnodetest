use crate::testing::*;

const HOOK: &str = "PermHookBalance";
const PASS: &str = "123457";

fn hook_contract() -> Vec<ContractSource> {
    vec![make_contract_source(HOOK, &perm_hook_balance_contract())]
}

fn deploy_hook() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: HOOK.to_string(),
            description: "Deploy the hook-balance probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the probe deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the probe deployment".to_string(),
        },
    ]
}

fn sandbox(fn_name: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Read {} back", fn_name),
        contract_key: HOOK.to_string(),
        function: fn_name.to_string(),
        params: "".to_string(),
    }
}

fn equals(v: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify the read-back equals {}", v),
        assertion: Assertion::ReturnEquals {
            expected: v.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    {
        let mut steps = deploy_hook();
        steps.push(TestStep::CallContractFitshTxActions {
            description: "Read the balance in-tx while a HacToTrs credits the contract".to_string(),
            password: PASS.to_string(),
            extra_signers: vec![],
            fee: "".to_string(),
            gas_max: 255,
            lib_bindings: vec![("H".to_string(), HOOK.to_string())],
            fit_body:
                "var h = {{PermHookBalance}}\nvar pre = H:zhu_self()\nassert pre == 0\nreturn 0"
                    .to_string(),
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                serde_json::json!({ "to": format!("{{{{{}}}}}", HOOK), "zhu": 5 }),
            )],
        });
        steps.push(TestStep::MintBlock {
            description: "Mint the mixed tx".to_string(),
        });
        steps.push(TestStep::Verify {
            description: "Verify the in-tx read asserted the pre-action balance".to_string(),
            assertion: Assertion::TxSuccess,
        });
        steps.push(sandbox("zhu_self"));
        steps.push(equals("5"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "TXN.1",
                "main call observes pre-action state; actions apply after",
                "balance reads inside the VM call are not affected by same-tx transfer actions",
                TestCategory::EdgeCase,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: hook_contract(),
            steps,
        }));
    }

    {
        let mut steps = deploy_hook();
        steps.push(sandbox("read_gk"));
        steps.push(equals("0"));
        steps.push(TestStep::CallContractFitsh {
            description: "Plant a key then run out of gas in the same tx".to_string(),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 15,
            lib_bindings: vec![("H".to_string(), HOOK.to_string())],
            fit_body:
                "var h = {{PermHookBalance}}\nvar p = H.plant_key()\nvar b = H.burn(30 as u64)\nreturn 0"
                    .to_string(),
        });
        steps.push(TestStep::Verify {
            description: "Verify the OutOfGas rejection".to_string(),
            assertion: Assertion::TxFailure {
                error_contains: Some("OutOfGas(401)".to_string()),
            },
        });
        steps.push(sandbox("read_gk"));
        steps.push(equals("0"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "TXN.3",
                "OutOfGas rolls back prior writes in the same tx",
                "plant_key succeeds in-tx, burn(30) exhausts gas; the planted key must vanish",
                TestCategory::EdgeCase,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: hook_contract(),
            steps,
        }));
    }
}
