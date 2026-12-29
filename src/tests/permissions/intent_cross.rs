use crate::testing::*;

const CROSS: &str = "PermIntentCross";
const PEER: &str = "PermIntentPeer";
const DEEP_A: &str = "PermDeferDeepA";
const PEER_B: &str = "PermDeferPeerB";
const SPARE: &str = "PermUpdateSpare";
const LOCKED: &str = "PermUpdateLocked";
const CTOR: &str = "PermIntentCtor";
const UPD_GATE: &str = "PermIntentUpdGate";
const PASS: &str = "123457";

fn cross_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(PEER, &perm_intent_peer_contract()),
        make_contract_source(CROSS, &perm_intent_cross_contract()),
    ]
}

fn deploy_pair() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: PEER.to_string(),
            description: "Deploy the intent peer".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the peer deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the peer deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: CROSS.to_string(),
            description: "Deploy the intent cross driver".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the cross deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the cross deployment".to_string(),
        },
    ]
}

fn sandbox_on(key: &str, fn_name: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Run {} on {}", fn_name, key),
        contract_key: key.to_string(),
        function: fn_name.to_string(),
        params: "".to_string(),
    }
}

fn verify_failure(expected: &str) -> TestStep {
    TestStep::Verify {
        description: "Verify the intent gate rejected the operation".to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.to_string()),
        },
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
        steps.push(sandbox_on(CROSS, "drive_bound"));
        steps.push(equals("1"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.1",
                "Edit-frame callee reports bound regardless of caller",
                "intent_bound() answers context-presence; isolation is proven by ITX.2/ITX.3",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: cross_sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(sandbox_on(CROSS, "drive_bound_unbound_caller"));
        steps.push(equals("1"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.1b",
                "intent_bound reports VM-context presence, not binding",
                "Control for ITX.1: an unbound caller's callee reports 1 too — the native's answer is context-presence",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: cross_sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(sandbox_on(CROSS, "drive_pop"));
        steps.push(verify_failure(
            "IntentEmptyStack(715): intent stack is empty",
        ));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.2",
                "callee intent_pop runs on its own empty stack",
                "The Edit-frame callee must not inherit the caller's intent stack",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: cross_sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(sandbox_on(CROSS, "drive_shadow"));
        steps.push(equals("1"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.3",
                "same-kind same-key intents coexist across contracts",
                "A shared id-space would let the callee clobber the caller's values",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: cross_sources(),
            steps,
        }));
    }

    {
        let steps = vec![
            TestStep::DeployContract {
                contract_name: DEEP_A.to_string(),
                description: "Deploy the deep-A probe".to_string(),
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
                description: "Deploy the peer-B probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the peer-B deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the peer-B deployment".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Arm the intent-visibility defer and transfer".to_string(),
                password: PASS.to_string(),
                fee: "".to_string(),
                gas_max: 255,
                lib_bindings: vec![("B".to_string(), PEER_B.to_string())],
                fit_body: "var b = {{PermDeferPeerB}}\nvar iv = B.arm_iv(1 as u64)\nassert iv == 0\nvar p = B.arm_pay(1 as u64)\nassert p == 0\ntransfer_hac_to(b, zhu_to_hac(1 as u64))\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the iv-carrying defer tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify the defer drained with its intent bound".to_string(),
                assertion: Assertion::TxSuccess,
            },
            sandbox_on(PEER_B, "iv_seen"),
            equals("5"),
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.4",
                "deferred drain re-binds the deferred intent",
                "defer(h) at drain time restores the hook's binding for the Deferred body",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: vec![
                make_contract_source(DEEP_A, &perm_defer_deep_a_contract()),
                make_contract_source(PEER_B, &perm_defer_peer_b_contract()),
            ],
            steps,
        }));
    }

    {
        let steps = vec![
            TestStep::DeployContract {
                contract_name: CTOR.to_string(),
                description: "Deploy the Construct-intent probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the ctor deployment".to_string(),
            },
            TestStep::Verify {
                description: "Verify the Construct intent ops were accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            sandbox_on(CTOR, "marker"),
            equals("1"),
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.5",
                "Construct hook may create intents",
                "Deployment succeeds with intent_new/use/put inside Construct",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().edge()),
            contracts: vec![make_contract_source(CTOR, &perm_intent_ctor_contract())],
            steps,
        }));
    }

    {
        let steps = vec![
            TestStep::DeployContract {
                contract_name: SPARE.to_string(),
                description: "Deploy the spare library".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the spare".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the spare".to_string(),
            },
            TestStep::DeployContract {
                contract_name: LOCKED.to_string(),
                description: "Deploy the appendable marker".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the marker".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the marker".to_string(),
            },
            TestStep::DeployContract {
                contract_name: UPD_GATE.to_string(),
                description: "Deploy the update gate with the intent-carrying Append".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the gate".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the gate".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Append the marker through the intent-using Append hook".to_string(),
                password: PASS.to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    41,
                    "ContractUpdate",
                    serde_json::json!({
                        "address": format!("{{{{{}}}}}", UPD_GATE),
                        "edit": {
                            "new_revision": 1,
                            "library_add": [ format!("{{{{{}}}}}", LOCKED) ],
                        },
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint the append update".to_string(),
            },
            TestStep::Verify {
                description: "Verify the Append hook's intent ops were accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            sandbox_on(UPD_GATE, "marker"),
            equals("5"),
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.6",
                "Append update hook may create intents",
                "library_add drives the Append hook with full Edit-frame intent capability",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().edge()),
            contracts: vec![
                make_contract_source(SPARE, &perm_update_spare_contract()),
                make_contract_source(LOCKED, &perm_update_locked_contract()),
                make_contract_source(UPD_GATE, &perm_intent_upd_contract()),
            ],
            steps,
        }));
    }

    {
        let mut steps = deploy_pair();
        steps.push(TestStep::CallContractFitsh {
            description: "Stash a live handle into storage".to_string(),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("C".to_string(), CROSS.to_string())],
            fit_body:
                "var c = {{PermIntentCross}}\nvar r = C.stash_handle()\nassert r == 0\nreturn 0"
                    .to_string(),
        });
        steps.push(verify_failure("CastBeValueFail(506)"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "ITX.7",
                "handles cannot enter contract storage at all",
                "storage_new with a handle value is refused at the value boundary (CastBeValueFail 76)",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: cross_sources(),
            steps,
        }));
    }
}
