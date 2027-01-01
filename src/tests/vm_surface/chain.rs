//! Signed VM surface probes. API compatibility runs also check the sandbox.
use super::*;

fn call(contract: &str, description: &str, body: impl Into<String>) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.into(),
        password: "123457".into(),
        fee: FEE.into(),
        gas_max: 255,
        lib_bindings: vec![("Probe".into(), contract.into())],
        fit_body: body.into(),
    }
}

pub(super) fn verify_mined(steps: &mut Vec<TestStep>) {
    steps.push(TestStep::Verify {
        description: "Check the submitted transaction's mined location".into(),
        assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
    });
    steps.push(TestStep::Verify {
        description: "Find that exact ID in the canonical block".into(),
        assertion: Assertion::RecentTxsInBlockOrder {
            count: 1,
            block_height: None,
        },
    });
}

pub(super) fn mint_call(
    steps: &mut Vec<TestStep>,
    contract: &str,
    label: &str,
    body: impl Into<String>,
) {
    steps.push(call(contract, label, body));
    steps.push(TestStep::MintBlock {
        description: format!("Mint {label}"),
    });
    verify_mined(steps);
}

fn add_methods(contract: &mut ContractSource, methods: &str) {
    let close = contract.fitsh_code.rfind('}').expect("fixture contract");
    contract.fitsh_code.insert_str(close, methods);
}

const INTENT_CHECK: &str = r#"
    function external check_fresh_scope() -> u64 {
        assert intent_bound() == false
        assert length(item_get(intent_open_page(nil, 8), 1)) == 0
        return 1
    }
"#;

pub(super) fn success(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    mut source: ContractSource,
    function: &str,
) {
    let contract = source.name.clone();
    let mut steps = deploy_steps(&contract, &format!("Deploy {contract}"));
    verify_mined(&mut steps);
    if keep_sandbox() {
        steps.extend(assert_returns_one(&contract, function, description));
    }
    mint_call(
        &mut steps,
        &contract,
        function,
        format!(
            "var r = Probe.{function}()\nassert type_id(r) == 5\nassert r == (1 as u64)\nreturn 0"
        ),
    );
    if contract == "VmIntentOps" || function == "intent_edits" {
        add_methods(&mut source, INTENT_CHECK);
        mint_call(
            &mut steps,
            &contract,
            "Check intent isolation in a later transaction",
            "assert Probe.check_fresh_scope() == 1\nreturn 0",
        );
    }
    register_success(registry, id, name, description, vec![source], steps);
}

const ROLLBACK_CHECK: &str = r#"
    function external write_probe() -> u64 {
        assert storage_load("attempt") is nil
        storage_new("attempt", "written", 100)
        assert storage_load("attempt") == "written"
        return 1
    }
"#;

pub(super) fn rejection(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    mut source: ContractSource,
    function: &str,
    expected: &str,
) {
    let contract = source.name.clone();
    let mut steps = deploy_steps(&contract, &format!("Deploy {contract}"));
    verify_mined(&mut steps);
    add_methods(&mut source, ROLLBACK_CHECK);
    steps.push(call(
        &contract,
        function,
        format!("assert Probe.write_probe() == 1\nProbe.{function}()\nreturn 0"),
    ));
    steps.push(rejection_check(id, &format!(r#""err":"{expected}"#)));
    // A failed submission has no submitted ID. Prove rollback with an independent
    // successful transaction that repeats the same create-only write.
    let mut post = String::new();
    if contract == "VmIntentOps" {
        add_methods(&mut source, INTENT_CHECK);
        post.push_str("assert Probe.check_fresh_scope() == 1\n");
    }
    post.push_str("assert Probe.write_probe() == 1\nreturn 0");
    mint_call(&mut steps, &contract, "Recreate the rolled-back key", post);
    steps.push(TestStep::Verify {
        description: "Confirm the successful control write persisted".into(),
        assertion: Assertion::StorageEquals {
            contract: format!("{{{{{contract}}}}}"),
            key: "0x617474656d7074:bytes".into(),
            expected: "written".into(),
        },
    });
    if keep_sandbox() {
        steps.push(sandbox_step(&contract, function, description));
        steps.push(rejection_check(id, expected));
    }
    register_failure(registry, id, name, description, vec![source], steps);
}

pub(super) fn reject_call(
    steps: &mut Vec<TestStep>,
    contract: &str,
    label: &str,
    body: impl Into<String>,
    expected: &str,
) {
    steps.push(TestStep::ExpectStepFailure {
        description: format!("Reject signed {label} with its specific VM error"),
        // Match the node's rejection field, excluding local build and transport errors.
        error_contains: Some(format!(r#""err":"{expected}"#)),
        step: Box::new(call(contract, label, body)),
    });
}
