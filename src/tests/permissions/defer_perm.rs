use crate::testing::*;

const GATE: &str = "PermDeferGate";
const CTOR: &str = "PermDeferConstruct";
const PASS: &str = "123457";

fn gate_contract() -> Vec<ContractSource> {
    vec![make_contract_source(GATE, &perm_defer_gates_contract())]
}

fn deploy_gate() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the defer gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the defer gate deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the defer gate deployment".to_string(),
        },
    ]
}

fn main_call(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Drive the defer scenario".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
        fit_body: body.to_string(),
    }
}

fn sandbox(fn_name: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Run {} through the sandbox", fn_name),
        contract_key: GATE.to_string(),
        function: fn_name.to_string(),
        params: "".to_string(),
    }
}

fn verify_failure(expected: &str) -> TestStep {
    TestStep::Verify {
        description: "Verify the defer gate rejected the operation".to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.to_string()),
        },
    }
}

fn fund_steps(zhu: u64) -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitsh {
            description: "Fund the defer gate with HAC (hook inert)".to_string(),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
            fit_body: format!(
                "var gate = {{{{PermDeferGate}}}}\ntransfer_hac_to(gate, zhu_to_hac({zhu} as u64))\nreturn 0"
            ),
        },
        TestStep::MintBlock {
            description: "Mint the funding transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify funding succeeded without defers".to_string(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = deploy_gate();
    steps.push(TestStep::CallContractFitsh {
        description: "Arm mode 1 and send HAC in one transaction".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
        fit_body: format!(
            "var gate = {{{{PermDeferGate}}}}\nvar armed = Gate.arm_pay_mode(1 as u64)\nassert armed == 0\ntransfer_hac_to(gate, zhu_to_hac(77 as u64))\nreturn 0"
        ),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the PayableHAC defer transaction".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify both deferred hooks drained".to_string(),
        assertion: Assertion::TxSuccess,
    });
    steps.push(sandbox("defer_hits_count"));
    steps.push(TestStep::Verify {
        description: "Verify defer_hits == 2 (scoped + unscoped)".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "2".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.1",
            "PayableHAC registers and drains two defers",
            "defer(handle) + defer(nil) from the PayableHAC entry both drain at tx end",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.extend(fund_steps(500));
    steps.push(TestStep::CallContractFitsh {
        description: "Arm the permit gate and transfer HAC out".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
        fit_body: format!(
            "var gate = {{{{PermDeferGate}}}}\nvar armed = Gate.arm_permit_gate()\nassert armed == 0\ntransfer_hac_from(gate, zhu_to_hac(3 as u64))\nreturn 0"
        ),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the PermitHAC defer_current transaction".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the withdrawal drained its deferred hook".to_string(),
        assertion: Assertion::TxSuccess,
    });
    steps.push(sandbox("defer_hits_count"));
    steps.push(TestStep::Verify {
        description: "Verify defer_hits == 1".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.2",
            "PermitHAC registers defer_current",
            "defer_current on a freshly bound intent registers the settlement hook from the authorize side",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(TestStep::CallContractFitsh {
        description: "Arm mode 2 (duplicate defer) and send HAC".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
        fit_body: format!(
            "var gate = {{{{PermDeferGate}}}}\nvar armed = Gate.arm_pay_mode(2 as u64)\nassert armed == 0\ntransfer_hac_to(gate, zhu_to_hac(77 as u64))\nreturn 0"
        ),
    });
    steps.push(TestStep::Verify {
        description: "Verify duplicate defer registration is rejected".to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(
                "DeferredError(152): duplicate deferred cleanup hook registration".to_string(),
            ),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.3",
            "duplicate deferred registration rejected",
            "defer(handle) twice from the same PayableHAC entry hits the seen-set",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: gate_contract(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(sandbox("defer_from_plain_entry"));
    steps.push(verify_failure(
        "DeferredError(152): defer can only be registered from Permit*/Payable* abst entries (defer_auth mismatch)",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.4",
            "defer from a plain external entry refused",
            "Only Permit*/Payable* abst entries carry defer_auth",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(sandbox("defer_handle_from_plain_entry"));
    steps.push(verify_failure(
        "DeferredError(152): defer can only be registered from Permit*/Payable* abst entries (defer_auth mismatch)",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.5",
            "defer(handle) from a plain external entry refused",
            "The handle form carries the same defer_auth requirement",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));

    for (id, name, fn_name, expected) in [
        (
            "DFR.6",
            "defer_current without a binding refused",
            "defer_current_unbound",
            "DeferredError(152): defer_current requires bound intent",
        ),
        (
            "DFR.7",
            "defer_current with an explicit none binding refused",
            "defer_current_explicit_none",
            "DeferredError(152): defer_current requires bound intent",
        ),
    ] {
        let mut steps = deploy_gate();
        steps.push(sandbox(fn_name));
        steps.push(verify_failure(expected));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                name,
                "defer_current resolves the frame's current intent binding",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: gate_contract(),
            steps,
        }));
    }

    {
        let mut steps = deploy_gate();
        steps.push(sandbox("defer_bad_argv"));
        steps.push(verify_failure(
            "DeferredError(152): defer requires intent handle",
        ));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "DFR.8",
                "defer with a non-handle argument refused",
                "The runtime handle check refuses a uint argument",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: gate_contract(),
            steps,
        }));
    }

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.9",
            "defer_current with an argument refused at compile",
            "The compiler arity-checks native ctl calls",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "PermDeferBadArg",
            &perm_defer_badarg_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PermDeferBadArg".to_string(),
                description: "Deploy the defer_current-arity probe".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify the compiler refuses the extra argument".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "native ctl 'defer_current' requires 0 argument(s) but got 1".to_string(),
                    ),
                },
            },
        ],
    }));

    for (id, name, body, expected) in [
        (
            "DFR.10",
            "View-frame defer refused",
            "Gate:defer_in_view()\nreturn 0",
            "DeferredError(152): defer not allowed in non-edit mode",
        ),
        (
            "DFR.11",
            "View-frame defer_current refused",
            "Gate:defer_current_in_view()\nreturn 0",
            "DeferredError(152): native ctl 'defer_current' not allowed in non-edit mode",
        ),
    ] {
        let mut steps = deploy_gate();
        steps.push(main_call(body));
        steps.push(verify_failure(expected));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                name,
                "Registration is an Edit-only operation in both forms",
                TestCategory::Permission,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: gate_contract(),
            steps,
        }));
    }

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DFR.12",
            "Construct hook cannot register a defer",
            "Deploying a contract whose Construct defers is rejected at deploy time",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(CTOR, &perm_defer_construct_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: CTOR.to_string(),
                description: "Deploy the Construct-deferring contract".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify the Construct defer is refused".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "defer can only be registered from Permit*/Payable* abst entries (defer_auth mismatch)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));
}
