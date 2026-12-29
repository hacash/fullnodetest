use crate::testing::*;

const PASS: &str = "123457";

fn sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("LookupBase", &call_lookup_base_contract()),
        make_contract_source("LookupOwner", &call_lookup_owner_contract()),
        make_contract_source("LookupHost", &call_lookup_host_contract()),
    ]
}

fn deploy() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "LookupBase".to_string(),
            description: "Deploy lookup parent".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint parent deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain parent deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "LookupOwner".to_string(),
            description: "Deploy inherited code owner".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint owner deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain owner deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "LookupHost".to_string(),
            description: "Deploy distinct state-context host".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint host deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain host deployment".to_string(),
        },
    ]
}

fn call(body: impl Into<String>, description: impl Into<String>) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.into(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![
            ("Host".to_string(), "LookupHost".to_string()),
            ("Owner".to_string(), "LookupOwner".to_string()),
        ],
        fit_body: body.into(),
    }
}

fn verify_success(description: impl Into<String>) -> TestStep {
    TestStep::Verify {
        description: description.into(),
        assertion: Assertion::TxSuccess,
    }
}

fn verify_failure(description: impl Into<String>, error: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: description.into(),
        assertion: Assertion::TxFailure {
            error_contains: error.map(str::to_string),
        },
    }
}

fn register_splice_lookup(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    host_function: &str,
) {
    let mut steps = deploy();
    steps.push(call(
        format!("Host.{}()\nreturn 0", host_function),
        format!("Run Host.{} through codecall", host_function),
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint lookup transaction".to_string(),
    });
    steps.push(verify_success("Verify selected anchor and effect succeed"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));
}

fn register_owner_success(registry: &mut TestRegistry, id: &str, name: &str, body: &str) {
    let mut steps = deploy();
    steps.push(call(body, format!("Execute {}", name)));
    steps.push(TestStep::MintBlock {
        description: "Mint exact-effect transaction".to_string(),
    });
    steps.push(verify_success("Verify exact effect is allowed"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "The nested lookup is entered under its declared View or Pure effect",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));
}

fn register_effect_denial(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    body: &str,
    expected: &str,
) {
    let mut steps = deploy();
    steps.push(call(body, format!("Execute forbidden {}", name)));
    steps.push(TestStep::MintBlock {
        description: "Attempt mint of forbidden transaction".to_string(),
    });
    steps.push(verify_failure(
        "Verify effect escalation is rejected",
        Some(expected),
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "A View/Pure frame must reject a nested Edit local lookup",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));
}

fn register_compile_rejection(registry: &mut TestRegistry, id: &str, body: &str) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            "Unsupported local-call effect syntax rejected",
            "Fitsh rejects View/Pure syntax for this and super before a transaction is built",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::CallContractFitsh {
                description: "Compile unsupported local-call effect syntax".to_string(),
                password: PASS.to_string(),
                fee: "".to_string(),
                gas_max: 255,

                lib_bindings: vec![],
                fit_body: body.to_string(),
            },
            verify_failure(
                "Verify syntax rejection is explicit",
                Some("call expression after identifier format invalid"),
            ),
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    for (id, name, detail, function) in [
        (
            "LPM.1",
            "codecall this resolves state host",
            "this selects Host (101), not spliced Owner (201)",
            "run_this",
        ),
        (
            "LPM.2",
            "codecall self Edit resolves code owner",
            "self Edit selects Owner exactly",
            "run_self_edit",
        ),
        (
            "LPM.3",
            "codecall self View resolves code owner",
            "self View selects Owner exactly",
            "run_self_view",
        ),
        (
            "LPM.4",
            "codecall self Pure resolves code owner",
            "self Pure selects Owner exactly",
            "run_self_pure",
        ),
        (
            "LPM.5",
            "codecall upper Edit prefers code owner",
            "upper Edit selects Owner before its parent",
            "run_upper_edit_local",
        ),
        (
            "LPM.6",
            "codecall upper Edit falls back to parent",
            "upper Edit finds Base when Owner lacks selector",
            "run_upper_edit_parent",
        ),
        (
            "LPM.7",
            "codecall upper View resolves owner and parent",
            "upper View verifies both local preference and parent fallback",
            "run_upper_view_local",
        ),
        (
            "LPM.8",
            "codecall upper View parent fallback",
            "upper View finds Base when Owner lacks selector",
            "run_upper_view_parent",
        ),
        (
            "LPM.9",
            "codecall upper Pure resolves owner and parent",
            "upper Pure verifies local preference",
            "run_upper_pure_local",
        ),
        (
            "LPM.10",
            "codecall upper Pure parent fallback",
            "upper Pure finds Base when Owner lacks selector",
            "run_upper_pure_parent",
        ),
        (
            "LPM.11",
            "codecall super resolves parent only",
            "super selects Base (501), bypassing Owner's 601 override",
            "run_super",
        ),
    ] {
        register_splice_lookup(registry, id, name, detail, function);
    }

    register_owner_success(
        registry,
        "LPM.12",
        "self View allowed from View frame",
        "var r = Owner:self_view_ok()\nassert r == 202\nreturn 0",
    );
    register_owner_success(
        registry,
        "LPM.13",
        "self Pure allowed from Pure frame",
        "var r = Owner::self_pure_ok()\nassert r == 203\nreturn 0",
    );
    register_owner_success(
        registry,
        "LPM.14",
        "upper View allowed from View frame",
        "var r = Owner:upper_view_ok()\nassert r == 302\nreturn 0",
    );
    register_owner_success(
        registry,
        "LPM.15",
        "upper Pure allowed from Pure frame",
        "var r = Owner::upper_pure_ok()\nassert r == 303\nreturn 0",
    );

    for (id, name, body, expected) in [
        (
            "LPM.16",
            "View this Edit denied",
            "Owner:view_this_edit()\nreturn 0",
            "CallLocInView(457)",
        ),
        (
            "LPM.17",
            "View self Edit denied",
            "Owner:view_self_edit()\nreturn 0",
            "CallLocInView(457)",
        ),
        (
            "LPM.18",
            "View upper Edit denied",
            "Owner:view_upper_edit()\nreturn 0",
            "CallLocInView(457)",
        ),
        (
            "LPM.19",
            "View super Edit denied",
            "Owner:view_super_edit()\nreturn 0",
            "CallLocInView(457)",
        ),
        (
            "LPM.20",
            "Pure this Edit denied",
            "Owner::pure_this_edit()\nreturn 0",
            "CallInPure(458)",
        ),
        (
            "LPM.21",
            "Pure self Edit denied",
            "Owner::pure_self_edit()\nreturn 0",
            "CallInPure(458)",
        ),
        (
            "LPM.22",
            "Pure upper Edit denied",
            "Owner::pure_upper_edit()\nreturn 0",
            "CallInPure(458)",
        ),
        (
            "LPM.23",
            "Pure super Edit denied",
            "Owner::pure_super_edit()\nreturn 0",
            "CallInPure(458)",
        ),
    ] {
        register_effect_denial(registry, id, name, body, expected);
    }

    for (id, body) in [
        ("LPM.24", "this:missing()\nreturn 0"),
        ("LPM.25", "this::missing()\nreturn 0"),
        ("LPM.26", "super:missing()\nreturn 0"),
        ("LPM.27", "super::missing()\nreturn 0"),
    ] {
        register_compile_rejection(registry, id, body);
    }

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LPM.28",
            "super without parent rejected at deployment",
            "Deployment validation rejects a parent-only lookup with no inheritance chain",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LookupOrphan",
            &call_lookup_orphan_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LookupOrphan".to_string(),
                description: "Deploy contract with no inheritance parent".to_string(),
                gas_max: None,
            },
            // Current front-end diagnostic for a `super.` lookup without an
            // inherit chain (the old text named the unresolved call target).
            verify_failure(
                "Verify missing parent target is rejected at deployment",
                Some("super.missing_parent()"),
            ),
        ],
    }));
}
