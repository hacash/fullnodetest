use crate::testing::*;

const MATRIX: &str = "PermEffectMatrix";
const PASS: &str = "123457";

fn matrix_contract() -> Vec<ContractSource> {
    vec![make_contract_source(MATRIX, &perm_effect_matrix_contract())]
}

fn deploy_matrix() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: MATRIX.to_string(),
            description: "Deploy the effect matrix probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the effect matrix probe".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the effect matrix probe".to_string(),
        },
    ]
}

fn matrix_call(body: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("M".to_string(), MATRIX.to_string())],
        fit_body: body.to_string(),
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the effect-gate outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

fn register_effect_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    body: &str,
    expected: Option<&str>,
) {
    let mut steps = deploy_matrix();
    steps.push(matrix_call(body, name));
    if expected.is_none() {
        steps.push(TestStep::MintBlock {
            description: "Mint the allowed entry".to_string(),
        });
    }
    steps.push(verify(expected));
    let outcome = if expected.is_some() {
        ExpectedOutcome::Failure
    } else {
        ExpectedOutcome::Success
    };
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            "One cell of the ACTION/ACTVIEW/ACTENV effect matrix",
            TestCategory::Permission,
            outcome,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: matrix_contract(),
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_effect_case(
        registry,
        "EFF.1",
        "Edit depth-1 ACTION refused",
        "M.edit_transfer_hac()\nreturn 0",
        Some("ActDisabled(223): action not supported in current call context"),
    );

    for (id, name, body) in [
        (
            "EFF.2",
            "View transfer_hac_to refused",
            "M:view_transfer_hac()\nreturn 0",
        ),
        (
            "EFF.3",
            "View transfer_sat_to refused",
            "M:view_transfer_sat()\nreturn 0",
        ),
        (
            "EFF.4",
            "View transfer_hacd_to refused",
            "M:view_transfer_hacd()\nreturn 0",
        ),
        (
            "EFF.5",
            "View transfer_asset_to refused",
            "M:view_transfer_asset()\nreturn 0",
        ),
    ] {
        register_effect_case(
            registry,
            id,
            name,
            body,
            Some("ActDisabled(223): action not supported in current call context"),
        );
    }

    for (id, name, body) in [
        (
            "EFF.6",
            "Pure transfer_hac_to refused",
            "M::pure_transfer_hac({{PermEffectMatrix}})\nreturn 0",
        ),
        (
            "EFF.7",
            "Pure transfer_sat_to refused",
            "M::pure_transfer_sat({{PermEffectMatrix}})\nreturn 0",
        ),
        (
            "EFF.8",
            "Pure transfer_hacd_to refused",
            "M::pure_transfer_hacd({{PermEffectMatrix}})\nreturn 0",
        ),
        (
            "EFF.9",
            "Pure transfer_asset_to refused",
            "M::pure_transfer_asset({{PermEffectMatrix}})\nreturn 0",
        ),
    ] {
        register_effect_case(
            registry,
            id,
            name,
            body,
            Some("ActDisabled(223): ACTION not supported in pure call"),
        );
    }

    register_effect_case(
        registry,
        "EFF.10",
        "View ACTVIEW allowed",
        "var ok = M:view_balance_ok()\nassert ok == 1\nreturn 0",
        None,
    );
    register_effect_case(
        registry,
        "EFF.11",
        "View ACTENV allowed",
        "var ok = M:view_env_ok()\nassert ok == 1\nreturn 0",
        None,
    );
    register_effect_case(
        registry,
        "EFF.12",
        "View NTENV allowed (context switches to callee)",
        "var a = M:get_view_ctx()\nassert a == {{PermEffectMatrix}}\nreturn 0",
        None,
    );
    register_effect_case(
        registry,
        "EFF.13",
        "Pure ACTVIEW refused",
        "M::pure_balance({{PermEffectMatrix}})\nreturn 0",
        Some("ActDisabled(223): ACTVIEW not supported in pure call"),
    );
    register_effect_case(
        registry,
        "EFF.14",
        "Pure ACTENV refused",
        "M::pure_env()\nreturn 0",
        Some("ActDisabled(223): ACTENV not supported in pure call"),
    );

    let mut steps = deploy_matrix();
    steps.push(matrix_call(
        "var w = M.sb_write(\"sb_slot\", 1 as u64)\nassert w == 1\nreturn 0",
        "Commit sb_slot = 1 on the real chain",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the real write".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Overwrite sb_slot with 99 inside the sandbox".to_string(),
        contract_key: MATRIX.to_string(),
        function: "sb_write".to_string(),
        params: "73625f736c6f74:bytes,99:u64".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the sandbox reported the write".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "99".to_string(),
        },
    });
    steps.push(matrix_call(
        "var v = M.sb_read(\"sb_slot\")\nassert v == 1\nreturn 0",
        "Read sb_slot through a real transaction",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the real read-back".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "EFF.18",
            "sandbox writes never persist",
            "The forked sandbox context discards its writes; the real chain still sees 1",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: matrix_contract(),
        steps,
    }));

    let mut steps = deploy_matrix();
    steps.push(TestStep::CallContractFitsh {
        description: "Write global+memory then trigger the PayableHAC hook".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("M".to_string(), MATRIX.to_string())],
        fit_body: "var m = {{PermEffectMatrix}}\nglobal_put(\"vis_k\", 7 as u64)\nmemory_put(\"vis_k\", 8 as u64)\ntransfer_hac_to(m, zhu_to_hac(1 as u64))\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the visibility probe".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read the memory-hit flag".to_string(),
        contract_key: MATRIX.to_string(),
        function: "read_u64".to_string(),
        params: "7669735f6d656d5f686974:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify memory missed in the hook context".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "0".to_string(),
        },
    });
    steps.push(TestStep::SandboxCall {
        description: "Read the global-hit flag".to_string(),
        contract_key: MATRIX.to_string(),
        function: "read_u64".to_string(),
        params: "7669735f676c6f625f686974:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify global hit in the hook context".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    steps.push(TestStep::SandboxCall {
        description: "Read the global value the hook observed".to_string(),
        contract_key: MATRIX.to_string(),
        function: "read_u64".to_string(),
        params: "7669735f676c6f625f76616c:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the hook read the exact global value 7".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "7".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "EFF.19",
            "global is tx-scoped, memory is context-scoped",
            "A synchronously re-entered Payable hook sees global_put values but not memory_put ones",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: matrix_contract(),
        steps,
    }));
}
