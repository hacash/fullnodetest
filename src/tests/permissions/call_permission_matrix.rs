use crate::testing::*;

const PASS: &str = "123457";

fn sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("CallMatrixC", &call_matrix_c_contract()),
        make_contract_source("CallMatrixB", &call_matrix_b_contract()),
        make_contract_source("CallMatrixA", &call_matrix_a_contract()),
        make_contract_source("CallMatrixD", &call_matrix_d_contract()),
    ]
}

fn deploy() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "CallMatrixC".to_string(),
            description: "Deploy terminal C".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint C".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain C".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "CallMatrixB".to_string(),
            description: "Deploy relay B".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint B".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain B".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "CallMatrixA".to_string(),
            description: "Deploy router A".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint A".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain A".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "CallMatrixD".to_string(),
            description: "Deploy callback D".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint D".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain D".to_string(),
        },
    ]
}

fn main_call(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Execute Main → A call".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("A".to_string(), "CallMatrixA".to_string())],
        fit_body: body.to_string(),
    }
}

fn read_c() -> TestStep {
    TestStep::SandboxCall {
        description: "Read C marker after nested call".to_string(),
        contract_key: "CallMatrixC".to_string(),
        function: "read_c".to_string(),
        params: "".to_string(),
    }
}

fn read_a() -> TestStep {
    TestStep::SandboxCall {
        description: "Read A marker after callback".to_string(),
        contract_key: "CallMatrixA".to_string(),
        function: "read_a".to_string(),
        params: "".to_string(),
    }
}

fn verify_return(expected: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn verify_failure(expected: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.to_string()),
        },
    }
}

fn verify_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = deploy();
    steps.push(main_call("var r = A.entry_call()\nassert r == 1\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint A→B→C CALL".to_string(),
    });
    steps.push(verify_success("A→B→C CALL write succeeds"));
    steps.push(read_c());
    steps.push(verify_return(
        "1",
        "C storage changed only after successful CALL chain",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.1",
            "A→B→C CALL write allowed",
            "Real three-address CALL chain",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call("var r = A.entry_view()\nassert r == 0\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint A→B→C VIEW".to_string(),
    });
    steps.push(verify_success("A→B→C VIEW read succeeds"));
    steps.push(read_c());
    steps.push(verify_return("0", "VIEW chain did not mutate C"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.2",
            "A→B→C VIEW read allowed",
            "Real nested CALLVIEW→CALLVIEW chain",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call(
        "var r = A.entry_pure()\nassert r == 42\nreturn 0",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint A→B→C PURE".to_string(),
    });
    steps.push(verify_success("A→B→C PURE chain succeeds"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.3",
            "A→B→C PURE allowed",
            "Real nested CALLPURE→CALLPURE chain",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call(
        "var r = A.entry_view_pure()\nassert r == 42\nreturn 0",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint A→B→C VIEW→PURE".to_string(),
    });
    steps.push(verify_success("Nested VIEW→VIEW→PURE succeeds"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.3a",
            "A→B VIEW→C PURE allowed",
            "Actual View context enters a distinct Pure callee",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call("A.entry_pure_view()\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint forbidden PURE→VIEW".to_string(),
    });
    steps.push(verify_failure(
        "CallInPure(458)",
        "Nested PURE→VIEW is rejected",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.3b",
            "A→B PURE→C VIEW denied",
            "Actual Pure context cannot enter a View callee",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call("A.entry_view_write()\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint forbidden VIEW→write".to_string(),
    });
    steps.push(verify_failure(
        "InstDisabled(362)",
        "VIEW context rejects C write",
    ));
    steps.push(read_c());
    steps.push(verify_return("0", "Denied nested write left C unchanged"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.4",
            "A→B VIEW→C write denied",
            "Three-address VIEW write denial and rollback",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call("A.entry_pure_write()\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint forbidden PURE→write".to_string(),
    });
    steps.push(verify_failure(
        "InstDisabled(362)",
        "PURE context rejects C write",
    ));
    steps.push(read_c());
    steps.push(verify_return("0", "Denied pure write left C unchanged"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.5",
            "A→B PURE→C write denied",
            "Three-address PURE write denial and rollback",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(TestStep::CallContractFitsh {
        description: "Execute D→A callback".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("D".to_string(), "CallMatrixD".to_string())],
        fit_body: "var r = D.callback_call()\nassert r == 1\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint D→A callback".to_string(),
    });
    steps.push(verify_success("CALL callback D→A succeeds"));
    steps.push(read_a());
    steps.push(verify_return("1", "CALL re-entry changed A"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.6",
            "D→A callback allowed",
            "Real cross-contract CALL callback",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(TestStep::CallContractFitsh {
        description: "Execute forbidden VIEW callback D→A".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("D".to_string(), "CallMatrixD".to_string())],
        fit_body: "D:callback_view_write()\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint forbidden VIEW callback".to_string(),
    });
    steps.push(verify_failure(
        "CallLocInView(457)",
        "VIEW callback C→A write is rejected",
    ));
    steps.push(read_a());
    steps.push(verify_return("0", "Denied callback left A unchanged"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.7",
            "D VIEW→A write denied",
            "Real cross-contract callback denial",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call("A.entry_call_fail()\nreturn 0"));
    steps.push(TestStep::MintBlock {
        description: "Mint nested failure rollback".to_string(),
    });
    steps.push(verify_failure(
        "VM return failed: nil",
        "C failure rejects whole A→B→C transaction",
    ));
    steps.push(read_c());
    steps.push(verify_return("0", "Nested failure rolled back C write"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.8",
            "A→B→C failure rollback",
            "Write then fail must atomically roll back",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call(
        "A.entry_code()\nvar m = A.read_code(\"code9\")\nassert m == 1\nreturn 0",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint cross-contract USECODE".to_string(),
    });
    steps.push(verify_success("A codecall B succeeds"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.9",
            "A→B USECODE allowed",
            "Cross-contract codecall from deployed A",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call(
        "A.entry_code_nested()\nvar m = A.read_code(\"code10\")\nassert m == 1\nreturn 0",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint USECODE nested CALL".to_string(),
    });
    steps.push(verify_success(
        "USECODE retains Edit effect and permits B→C CALL",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.10",
            "A USECODE→B→C CALL allowed",
            "Splice preserves Edit effect; foreign call remains legal",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));

    let mut steps = deploy();
    steps.push(main_call(
        "A.entry_code_this()\nvar m = A.read_code(\"code11\")\nassert m == 1\nreturn 0",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint USECODE CALLTHIS".to_string(),
    });
    steps.push(verify_success(
        "Spliced code preserves Main/Edit permissions for CALLTHIS",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CPM.11",
            "A USECODE→B CALLTHIS allowed",
            "Splice preserves Main/Edit permissions for state-context calls",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: sources(),
        steps,
    }));
}
