use crate::testing::*;

const DEEP_A: &str = "PermDeferDeepA";
const PEER_B: &str = "PermDeferPeerB";
const PASS: &str = "123457";

fn sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(DEEP_A, &perm_defer_deep_a_contract()),
        make_contract_source(PEER_B, &perm_defer_peer_b_contract()),
    ]
}

fn deploy_pair() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: DEEP_A.to_string(),
            description: "Deploy the defer-deep authorize side".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the deep-A deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the deep-A deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: PEER_B.to_string(),
            description: "Deploy the defer-deep receive side".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the peer-B deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the peer-B deployment".to_string(),
        },
    ]
}

fn call(body: &str, gas: u8, libs: Vec<(String, String)>) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Drive the defer-deep scenario".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: gas,
        lib_bindings: libs,
        fit_body: body.to_string(),
    }
}

fn sandbox(fn_name: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Read {} back", fn_name),
        contract_key: PEER_B.to_string(),
        function: fn_name.to_string(),
        params: "".to_string(),
    }
}

fn sandbox_on(key: &str, fn_name: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Read {} on {}", fn_name, key),
        contract_key: key.to_string(),
        function: fn_name.to_string(),
        params: "".to_string(),
    }
}

fn verify_failure(expected: &str) -> TestStep {
    TestStep::Verify {
        description: "Verify the tx was rejected".to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.to_string()),
        },
    }
}

fn verify_ok() -> TestStep {
    TestStep::Verify {
        description: "Verify the tx was applied".to_string(),
        assertion: Assertion::TxSuccess,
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
        let mut steps = deploy_pair();
        steps.push(call(
            "var b = {{PermDeferPeerB}}\nvar t = B.arm_throw(1 as u64)\nassert t == 0\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\nreturn 0",
            255,
            vec![("B".to_string(), PEER_B.to_string())],
        ));
        steps.push(verify_failure("ThrowAbort(652)"));
        steps.push(sandbox("hits_b"));
        steps.push(equals("0"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.1",
                "deferred-hook failure rolls the whole tx back",
                "Deferred bumps its counter then throws; the failed drain must leave zero trace",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(call(
            "var b = {{PermDeferPeerB}}\nvar t = B.arm_hook_throw(1 as u64)\nassert t == 0\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\nreturn 0",
            255,
            vec![("B".to_string(), PEER_B.to_string())],
        ));
        steps.push(verify_failure("ThrowAbort(652)"));
        steps.push(sandbox("hits_b"));
        steps.push(equals("0"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.2",
                "hook failure after registration leaves no trace",
                "PayableHAC defers then throws; the registered defer dies with the failed tx",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(call(
            "var a = {{PermDeferDeepA}}\ntransfer_hac_to(a, zhu_to_hac(5 as u64))\nreturn 0",
            64,
            vec![("A".to_string(), DEEP_A.to_string())],
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the deep-A funding".to_string(),
        });
        steps.push(verify_ok());
        steps.push(call(
            "var a = {{PermDeferDeepA}}\nvar b = {{PermDeferPeerB}}\nvar pa = A.arm_permit(1 as u64)\nassert pa == 0\nvar oa = A.arm_ord(1 as u64)\nassert oa == 0\nvar pb = B.arm_pay(1 as u64)\nassert pb == 0\nvar ob = B.arm_ord(1 as u64)\nassert ob == 0\nvar iv = B.arm_iv(1 as u64)\nassert iv == 0\ntransfer_hac_from(a, zhu_to_hac(1 as u64))\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\nreturn 0",
            255,
            vec![
                ("A".to_string(), DEEP_A.to_string()),
                ("B".to_string(), PEER_B.to_string()),
            ],
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the double-hook tx".to_string(),
        });
        steps.push(verify_ok());
        steps.push(sandbox_on(DEEP_A, "ord"));
        steps.push(equals("13"));
        steps.push(sandbox("ord"));
        steps.push(equals("221"));
        steps.push(sandbox_on(DEEP_A, "hits_a"));
        steps.push(equals("2"));
        steps.push(sandbox("hits_b"));
        steps.push(equals("3"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.3",
                "defer drain order is LIFO (bound vs unbound defer probe)",
                "Peer register: hook(2) then unbound-drained-first(2) then bound(1) => 221 under LIFO",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(call(
            "var b = {{PermDeferPeerB}}\ntransfer_hac_to(b, zhu_to_hac(3 as u64))\nreturn 0",
            64,
            vec![("B".to_string(), PEER_B.to_string())],
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the peer-B funding".to_string(),
        });
        steps.push(verify_ok());
        steps.push(sandbox_on(DEEP_A, "zhu_self"));
        steps.push(equals("0"));
        steps.push(call(
            "var b = {{PermDeferPeerB}}\nvar a = {{PermDeferDeepA}}\nvar act = B.arm_act(a)\nassert act == 0\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac(2 as u64))\nreturn 0",
            255,
            vec![
                ("A".to_string(), DEEP_A.to_string()),
                ("B".to_string(), PEER_B.to_string()),
            ],
        ));
        steps.push(verify_failure(
            "ActDisabled(363): action not supported in current call context",
        ));
        steps.push(sandbox("hits_b"));
        steps.push(equals("0"));
        steps.push(sandbox_on(DEEP_A, "zhu_self"));
        steps.push(equals("0"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.4",
                "ACTION inside the deferred frame refused (TopOnly gate)",
                "Drain frames run outside the action window: ActDisabled(363), tx aborts clean",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        for (round, zhu) in [(1, 1), (2, 2)] {
            steps.push(call(
                &format!(
                    "var b = {{{{PermDeferPeerB}}}}\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac({zhu} as u64))\nreturn 0"
                ),
                255,
                vec![("B".to_string(), PEER_B.to_string())],
            ));
            steps.push(TestStep::MintBlock {
                description: format!("Mint the round-{} transfer", round),
            });
            steps.push(verify_ok());
        }
        steps.push(sandbox("hits_b"));
        steps.push(equals("4"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.5",
                "defer dedup scope is one transaction",
                "Two txs each drain once (+2 per tx: hook entry and drain both bump); a persisted seen-set would have rejected tx 2",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(call(
            "var b = {{PermDeferPeerB}}\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\nreturn 0",
            255,
            vec![("B".to_string(), PEER_B.to_string())],
        ));
        steps.push(verify_failure(
            "IntentAlreadyOpen(704): intent kind already open for this contract",
        ));
        steps.push(sandbox("hits_b"));
        steps.push(equals("0"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DEF.6",
                "same-kind intent re-creation across in-tx hook runs rejected",
                "A second transfer's hook hits IntentAlreadyOpen(704): intent kind already open; tx aborts clean",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: sources(),
            steps,
        }));
    }
}
