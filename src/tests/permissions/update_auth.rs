use crate::testing::*;

const GATE: &str = "PermUpdateGate";
const SPARE: &str = "PermUpdateSpare";
const LOCKED: &str = "PermUpdateLocked";
const PASS: &str = "123457";

fn gate_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(SPARE, &perm_update_spare_contract()),
        make_contract_source(GATE, &perm_update_gate_contract()),
    ]
}

fn deploy_gate() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: SPARE.to_string(),
            description: "Deploy the spare library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the spare library".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the spare deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: GATE.to_string(),
            description: "Deploy the update gate".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the update gate".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the update gate".to_string(),
        },
    ]
}

fn deploy_one_small(name: &str, _source: String, description: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: name.to_string(),
            description: description.to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {}", name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain {}", name),
        },
    ]
}

fn deploy_locked() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: LOCKED.to_string(),
            description: "Deploy the update-locked contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the locked contract".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the locked contract".to_string(),
        },
    ]
}

fn arm_deny_tx() -> TestStep {
    TestStep::CallContractFitsh {
        description: "Arm the deny flag in storage".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("Upd".to_string(), GATE.to_string())],
        fit_body: "var armed = Upd.arm_deny()\nassert armed == 0\nreturn 0".to_string(),
    }
}

fn plain_update_tx(description: &str, address: &str, edit: serde_json::Value) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "1:248".to_string(),
        gas_max: 64,
        actions: vec![ActionData::new(
            41,
            "ContractUpdate",
            serde_json::json!({
                "address": format!("{{{{{}}}}}", address),
                "edit": edit,
            }),
        )],
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the update outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = deploy_locked();
    steps.extend(deploy_gate());
    steps.push(plain_update_tx(
        "Append the locked marker as a library onto the gate",
        GATE,
        serde_json::json!({
            "new_revision": 1,
            "library_add": [ format!("{{{{{}}}}}", LOCKED) ],
        }),
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the append update".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.1",
            "Append-class update passes an inert hook",
            "library_add runs the Append hook, which returns 0 when unarmed",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source(LOCKED, &perm_update_locked_contract()),
            make_contract_source(SPARE, &perm_update_spare_contract()),
            make_contract_source(GATE, &perm_update_gate_contract()),
        ],
        steps,
    }));

    let mut steps = deploy_locked();
    steps.extend(deploy_gate());
    steps.push(arm_deny_tx());
    steps.push(TestStep::MintBlock {
        description: "Mint the arming transaction".to_string(),
    });
    steps.push(verify(None));
    steps.push(plain_update_tx(
        "Append the locked marker while the deny flag is armed",
        GATE,
        serde_json::json!({
            "new_revision": 1,
            "library_add": [ format!("{{{{{}}}}}", LOCKED) ],
        }),
    ));
    steps.push(verify(Some(".Append return error code 1")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.2",
            "armed Append hook blocks the update",
            "A nonzero Append return refuses the whole update transaction",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source(LOCKED, &perm_update_locked_contract()),
            make_contract_source(SPARE, &perm_update_spare_contract()),
            make_contract_source(GATE, &perm_update_gate_contract()),
        ],
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(arm_deny_tx());
    steps.push(TestStep::MintBlock {
        description: "Mint the arming transaction".to_string(),
    });
    steps.push(verify(None));
    steps.push(plain_update_tx(
        "Replace library 0 while the deny flag is armed",
        GATE,
        serde_json::json!({
            "new_revision": 1,
            "library_replace_at": [
                { "idx": 0, "address": format!("{{{{{}}}}}", SPARE) },
            ],
        }),
    ));
    steps.push(verify(Some(".Change return error code 1")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.3",
            "armed Change hook blocks the update",
            "A nonzero Change return refuses the structural edit",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: gate_sources(),
        steps,
    }));

    let mut steps = deploy_one_small(
        SPARE,
        perm_update_spare_contract(),
        "Deploy the spare library",
    );
    steps.extend(deploy_locked());
    steps.push(plain_update_tx(
        "Append a library onto the hook-less locked contract",
        LOCKED,
        serde_json::json!({
            "new_revision": 1,
            "library_add": [ format!("{{{{{}}}}}", SPARE) ],
        }),
    ));
    steps.push(verify(Some("abst call Append not found in")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.4",
            "hook-less contract is update-locked",
            "Without an Append hook the update fails the abst lookup itself",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source(SPARE, &perm_update_spare_contract()),
            make_contract_source(LOCKED, &perm_update_locked_contract()),
        ],
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(plain_update_tx(
        "Replace library index 5 on a one-library contract",
        GATE,
        serde_json::json!({
            "new_revision": 1,
            "library_replace_at": [
                { "idx": 5, "address": format!("{{{{{}}}}}", SPARE) },
            ],
        }),
    ));
    steps.push(verify(Some("library replace index overflow")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.5",
            "library_replace_at index overflow refused",
            "An out-of-range replace index fails apply_edit before any hook runs",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: gate_sources(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(plain_update_tx(
        "Attempt an inherit_add edit",
        GATE,
        serde_json::json!({
            "new_revision": 1,
            "inherit_add": [ format!("{{{{{}}}}}", SPARE) ],
        }),
    ));
    steps.push(verify(Some(
        "contract inherit cannot be changed after deployment",
    )));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.6",
            "inherit edits refused after deployment",
            "v0 inheritance is fixed: both inherit_add and inherit_replace_at are wire-only",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: gate_sources(),
        steps,
    }));

    let mut steps = deploy_gate();
    steps.push(plain_update_tx(
        "Submit an update with revision 7",
        GATE,
        serde_json::json!({
            "new_revision": 7,
            "library_add": [ format!("{{{{{}}}}}", SPARE) ],
        }),
    ));
    steps.push(verify(Some("contract revision mismatch")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPD.7",
            "revision mismatch refused",
            "new_revision must be exactly the stored revision plus one",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: gate_sources(),
        steps,
    }));
}
