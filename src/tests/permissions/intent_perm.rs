use crate::testing::*;

const GATE: &str = "PermIntentGate";
const OWNER: &str = "PermIntentOwner";
const FOREIGN: &str = "PermIntentForeign";
const PASS: &str = "123457";

fn gate_contract() -> Vec<ContractSource> {
    vec![make_contract_source(GATE, &perm_intent_gates_contract())]
}

fn foreign_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(FOREIGN, &perm_intent_foreign_contract()),
        make_contract_source(OWNER, &perm_intent_owner_contract()),
    ]
}

fn owner_call(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Drive the owner-side scenario".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Owner".to_string(), OWNER.to_string())],
        fit_body: body.to_string(),
    }
}

fn register_edit_success(registry: &mut TestRegistry, id: &str, name: &str, function: &str) {
    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the intent gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the gate probe".to_string(),
        },
    ];
    steps.push(TestStep::SandboxCall {
        description: format!("Run {} through the sandbox", function),
        contract_key: GATE.to_string(),
        function: function.to_string(),
        params: "".to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("Verify {} returned 1", function),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "Edit-mode lifecycle value pins for the intent surface",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));
}

fn register_edit_reject(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    function: &str,
    err: &str,
) {
    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the intent gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the gate probe".to_string(),
        },
    ];
    steps.push(TestStep::SandboxCall {
        description: format!("Run {} through the sandbox", function),
        contract_key: GATE.to_string(),
        function: function.to_string(),
        params: "".to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("Verify {} is rejected", function),
        assertion: Assertion::TxFailure {
            error_contains: Some(err.to_string()),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "Edit-mode intent rejection with its exact diagnostic",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: gate_contract(),
        steps,
    }));
}

fn register_view_probe(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    body: &str,
    expected: Option<&str>,
) {
    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the intent gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the gate probe".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the gate deployment".to_string(),
        },
        TestStep::CallContractFitsh {
            description: format!("Drive {} through a View call", name),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
            fit_body: body.to_string(),
        },
    ];
    steps.push(match expected {
        Some(err) => TestStep::Verify {
            description: format!("Verify {} is rejected", name),
            assertion: Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
        },
        None => TestStep::MintBlock {
            description: "Mint the View call".to_string(),
        },
    });
    if expected.is_none() {
        steps.push(TestStep::Verify {
            description: format!("Verify {} succeeded", name),
            assertion: Assertion::TxSuccess,
        });
    }
    let outcome = if expected.is_some() {
        ExpectedOutcome::Failure
    } else {
        ExpectedOutcome::Success
    };
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "View-frame intent gate: writes refused, reads allowed",
            TestCategory::Permission,
            outcome,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));
}

fn register_pure_probe(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    body: &str,
    expected: &str,
) {
    let steps = vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the intent gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the gate probe".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the gate deployment".to_string(),
        },
        TestStep::CallContractFitsh {
            description: format!("Drive {} through a Pure call", name),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
            fit_body: body.to_string(),
        },
        TestStep::Verify {
            description: format!("Verify {} is rejected", name),
            assertion: Assertion::TxFailure {
                error_contains: Some(expected.to_string()),
            },
        },
    ];
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "Pure-frame intent gate: every intent ctl row is refused",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_contract(),
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_edit_success(
        registry,
        "ITP.1",
        "intent lifecycle value pins",
        "lifecycle_pins",
    );
    register_edit_reject(
        registry,
        "ITP.2",
        "intent_pop on an empty stack rejected",
        "pop_empty_stack",
        "IntentEmptyStack(715): intent stack is empty",
    );
    register_edit_reject(
        registry,
        "ITP.3",
        "intent_put without a binding rejected",
        "unbound_put",
        "IntentUnbound(709): intent 'intent_put' requires bound intent",
    );
    register_edit_reject(
        registry,
        "ITP.4",
        "intent_get without a binding rejected",
        "unbound_get",
        "IntentUnbound(709): intent 'intent_get' requires bound intent",
    );
    register_edit_reject(
        registry,
        "ITP.5",
        "empty intent kind rejected",
        "empty_kind",
        "IntentEmptyKind(716): intent kind cannot be empty",
    );
    register_edit_reject(
        registry,
        "ITP.6",
        "second open intent of the same kind rejected",
        "dup_kind",
        "IntentAlreadyOpen(704): intent kind already open for this contract",
    );

    for (id, name, fn_name) in [
        ("ITP.7", "View intent_new refused", "gate_new"),
        ("ITP.8", "View intent_use refused", "gate_use"),
        ("ITP.9", "View intent_use_kind refused", "gate_use_kind"),
        ("ITP.10", "View intent_pop refused", "gate_pop"),
        ("ITP.11", "View intent_put refused", "gate_put"),
        ("ITP.12", "View intent_take refused", "gate_take"),
        ("ITP.13", "View intent_del refused", "gate_del"),
        ("ITP.14", "View intent_clear refused", "gate_clear"),
        ("ITP.15", "View intent_destroy refused", "gate_destroy"),
    ] {
        let gate = match fn_name {
            "gate_new" => "'intent_new'",
            "gate_use" => "'intent_use'",
            "gate_use_kind" => "'intent_use_kind'",
            "gate_pop" => "'intent_pop'",
            "gate_put" => "'intent_put'",
            "gate_take" => "'intent_take'",
            "gate_del" => "'intent_del'",
            "gate_clear" => "'intent_clear'",
            _ => "'intent_destroy'",
        };
        register_view_probe(
            registry,
            id,
            name,
            &format!("Gate:{}()\nreturn 0", fn_name),
            Some(&format!(
                "IntentNotEditable(701): native ctl {} not allowed in non-edit mode",
                gate
            )),
        );
    }

    register_view_probe(
        registry,
        "ITP.16",
        "View intent_bound allowed",
        "Gate:gate_bound()\nreturn 0",
        None,
    );
    register_view_probe(
        registry,
        "ITP.17",
        "View context_address observes the callee (Ext calls switch context)",
        "var a = Gate:get_view_ctx()\nassert a == {{PermIntentGate}}\nreturn 0",
        None,
    );

    for (id, name, fn_name, gate) in [
        (
            "ITP.18",
            "Pure intent_get refused",
            "gate_get",
            "'intent_get'",
        ),
        (
            "ITP.19",
            "Pure intent_has refused",
            "gate_has",
            "'intent_has'",
        ),
        (
            "ITP.20",
            "Pure intent_kind refused",
            "gate_kind",
            "'intent_kind'",
        ),
        (
            "ITP.21",
            "Pure intent_len refused",
            "gate_len",
            "'intent_len'",
        ),
        (
            "ITP.22",
            "Pure intent_bound refused",
            "gate_bound",
            "'intent_bound'",
        ),
    ] {
        register_pure_probe(
            registry,
            id,
            name,
            &format!("Gate::{}()\nreturn 0", fn_name),
            &format!(
                "IntentPureDenied(707): native ctl {} not allowed in pure mode",
                gate
            ),
        );
    }

    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the intent gate probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the gate probe".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the gate deployment".to_string(),
        },
    ];
    steps.push(TestStep::CallContractFitsh {
        description: "Pure frame computes sha2 / pack_asset".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("Gate".to_string(), GATE.to_string())],
        fit_body: "var ok = Gate::pure_native_probe()\nassert ok == 1\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the pure native probe".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify pure compute natives stay callable".to_string(),
        assertion: Assertion::TxSuccess,
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ITP.23",
            "Pure compute natives have no effect gate",
            "sha2 / pack_asset run in a Pure frame because NativeFunc rows carry no permission gate",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: gate_contract(),
        steps,
    }));

    register_pure_probe(
        registry,
        "ITP.24",
        "Pure context_address refused",
        "Gate::pure_ctx_address()\nreturn 0",
        "InstDisabled(222)",
    );

    register_edit_reject(
        registry,
        "ITP.25",
        "129th intent creation refused",
        "create_over_limit",
        "IntentCreationLimit(717): intent creation limit 128 exceeded",
    );
    register_edit_reject(
        registry,
        "ITP.26",
        "33rd key in one intent refused",
        "keys_over_limit",
        "IntentKeyLimit(718): intent key count 32 exceeds limit 32",
    );

    register_edit_success(
        registry,
        "ITP.27",
        "intent value exactly at the 1280 cap passes",
        "value_at_limit",
    );
    register_edit_reject(
        registry,
        "ITP.27.1",
        "operand-stack scalar cap shadows the intent value cap",
        "value_over_limit",
        "OutOfValueSize(409)",
    );
    register_edit_success(
        registry,
        "ITP.28",
        "intent kind exactly at the 1280 cap passes",
        "kind_at_limit",
    );

    register_edit_reject(
        registry,
        "ITP.29",
        "11th intent binding refused",
        "bind_depth_over",
        "IntentBindDepth(714): intent bind depth exceeded max 10",
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ITP.30",
            "handle function parameter refused at compile",
            "Fitsh has no handle parameter type, closing the cross-contract theft path at the source level",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: foreign_sources(),
        steps: vec![
            TestStep::DeployContract {
                contract_name: FOREIGN.to_string(),
                description: "Deploy the handle-parameter contract".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify the compiler refuses a handle parameter".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("unknown type".to_string()),
                },
            },
        ],
    }));

    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: OWNER.to_string(),
            description: "Deploy the intent owner".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the owner deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the owner deployment".to_string(),
        },
    ];
    steps.push(owner_call("Owner.own_handle_lifecycle()\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint the owner lifecycle probe".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the owner lifecycle assertions passed".to_string(),
        assertion: Assertion::TxSuccess,
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ITP.33",
            "owner handle lifecycle pins is_own_handle transitions",
            "is_own_handle answers true while the intent is open and false after destroy",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: foreign_sources(),
        steps,
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ITP.34",
            "1281-byte literal refused at compile",
            "PBUFL payloads past SpaceCap::value_size fail bytecode verification",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "PermLiteralOverflow",
            &perm_literal_overflow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PermLiteralOverflow".to_string(),
                description: "Deploy the oversized-literal contract".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify the compiler refuses the oversized literal".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("PBUFL size 1281 too large".to_string()),
                },
            },
        ],
    }));
}
