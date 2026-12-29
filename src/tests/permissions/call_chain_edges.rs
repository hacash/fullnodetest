use crate::testing::*;

const EDGES: &str = "PermCallEdges";
const SPLICE_LIB: &str = "PermSpliceLib";
const SPLICE_HOST: &str = "PermSpliceHost";
const UPPER_GRAND: &str = "PermUpperGrand";
const UPPER_PARENT: &str = "PermUpperParent";
const UPPER_CHILD: &str = "PermUpperChild";
const PASS: &str = "123457";

fn edges_sources() -> Vec<ContractSource> {
    vec![make_contract_source(EDGES, &perm_call_edges_contract())]
}

fn splice_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(SPLICE_LIB, &perm_splice_lib_contract()),
        make_contract_source(SPLICE_HOST, &perm_splice_host_contract()),
    ]
}

fn upper_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source(UPPER_GRAND, &perm_upper_grand_contract()),
        make_contract_source(UPPER_PARENT, &perm_upper_parent_contract()),
        make_contract_source(UPPER_CHILD, &perm_upper_child_contract()),
    ]
}

fn deploy_one(name: &str, _source: String, description: &str) -> Vec<TestStep> {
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

fn main_call(body: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,

        lib_bindings: vec![("Edges".to_string(), EDGES.to_string())],
        fit_body: body.to_string(),
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the call-chain outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "var v = Edges:hidden_value()\nassert v == 4242\nreturn 0",
        "CALLEXTVIEW into the private function",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the CALLEXTVIEW private call".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.1",
            "CALLEXTVIEW does not require external visibility",
            "A View-Ext call resolves a private function: only CALLEXT enforces External",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "Edges.hidden_value()\nreturn 0",
        "CALLEXT into the private function",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the CALLEXT private call".to_string(),
    });
    steps.push(verify(Some("CallNotExternal(461)")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.2",
            "CALLEXT requires external visibility at runtime",
            "The Edit-Ext form refuses the same private function CALLEXTVIEW reaches",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "call edit use(1).ext_value()\nreturn 0",
        "Generic edit use-call from the main entry",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the Main-entry use-call".to_string(),
    });
    steps.push(verify(Some("CallOtherInMain(456)")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.3",
            "Main@depth0 non-context-switch Edit call refused",
            "A generic edit use() call from the outer main entry hits CallOtherInMain(456)",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "var d = Edges.recurse(31 as u64)\nassert d == 31\nreturn 0",
        "Recurse to exactly the depth cap",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the exact-depth recursion".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.4",
            "call depth 32 frames exactly succeeds",
            "main entry + 31 nested frames stay under the 32 cap",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "Edges.recurse(32 as u64)\nreturn 0",
        "Overflow the depth cap by one frame",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the depth overflow".to_string(),
    });
    steps.push(verify(Some("OutOfCallDepth")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.5",
            "one frame past the depth cap refused",
            "The call after a full-depth chain hits OutOfCallDepth",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "var r = Edges.ext_value()\nassert r == 8484\nvar f = Edges.fifteen(1 as u64, 2 as u64, 3 as u64, 4 as u64, 5 as u64, 6 as u64, 7 as u64, 8 as u64, 9 as u64, 10 as u64, 11 as u64, 12 as u64, 13 as u64, 14 as u64, 15 as u64)\nassert f == 15\nreturn 0",
        "Call the 15-argument boundary function",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the 15-argument call".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.6",
            "15-argument call stays legal",
            "The func-boundary argv cap rejects only strictly more than 15",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: edges_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        SPLICE_LIB,
        perm_splice_lib_contract(),
        "Deploy the splice lib",
    );
    steps.extend(deploy_one(
        SPLICE_HOST,
        perm_splice_host_contract(),
        "Deploy the splice host",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Seed a host slot then read it through the splice".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Host".to_string(), SPLICE_HOST.to_string())],
        fit_body: "var seeded = Host.seed_slot(\"ctx_probe\", 42 as u64)\nassert seeded == 0\nvar v = Host.splice_read(\"ctx_probe\")\nassert v == 42\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the splice read".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.8",
            "spliced reads resolve the caller's storage",
            "CODE_CALL keeps the frame's context, so storage reads land on the host",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: splice_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        SPLICE_LIB,
        perm_splice_lib_contract(),
        "Deploy the splice lib",
    );
    steps.extend(deploy_one(
        SPLICE_HOST,
        perm_splice_host_contract(),
        "Deploy the splice host",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Write a host slot through the splice".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Host".to_string(), SPLICE_HOST.to_string())],
        fit_body: "var w = Host.splice_write(\"ctx_write\", 7 as u64)\nassert w == 0\nvar v = Host.read_own(\"ctx_write\")\nassert v == 7\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the splice write".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read the slot back after commit".to_string(),
        contract_key: SPLICE_HOST.to_string(),
        function: "read_own".to_string(),
        params: "6374785f7772697465:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the spliced write persisted on the host".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "7".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.9",
            "spliced writes persist on the caller",
            "A CODE_CALL write lands in the host's storage and survives the transaction",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: splice_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        SPLICE_LIB,
        perm_splice_lib_contract(),
        "Deploy the splice lib",
    );
    steps.extend(deploy_one(
        SPLICE_HOST,
        perm_splice_host_contract(),
        "Deploy the splice host",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Check both anchors inside the splice".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Host".to_string(), SPLICE_HOST.to_string())],
        fit_body: "var host_addr = {{PermSpliceHost}}\nvar ctx_ok = Host.splice_ctx(host_addr)\nassert ctx_ok == 1\nvar self_ok = Host.splice_self_is_lib()\nassert self_ok == 1\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the anchor probe".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.10",
            "splice keeps context=callee-side but self=code owner",
            "context_address() inside the splice names the host; self still resolves the lib",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: splice_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        UPPER_GRAND,
        perm_upper_grand_contract(),
        "Deploy the grandparent",
    );
    steps.extend(deploy_one(
        UPPER_PARENT,
        perm_upper_parent_contract(),
        "Deploy the parent",
    ));
    steps.extend(deploy_one(
        UPPER_CHILD,
        perm_upper_child_contract(),
        "Deploy the child",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Run the parent's upper-local lookup from the child".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Child".to_string(), UPPER_CHILD.to_string())],
        fit_body: "Child.run_upper_local()\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the upper-local lookup".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.11",
            "three-generation upper prefers the parent",
            "grand -> parent(spliced by child): upper resolves parent's override (800)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: upper_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        UPPER_GRAND,
        perm_upper_grand_contract(),
        "Deploy the grandparent",
    );
    steps.extend(deploy_one(
        UPPER_PARENT,
        perm_upper_parent_contract(),
        "Deploy the parent",
    ));
    steps.extend(deploy_one(
        UPPER_CHILD,
        perm_upper_child_contract(),
        "Deploy the child",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Run the parent's upper-fallback lookup from the child".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Child".to_string(), UPPER_CHILD.to_string())],
        fit_body: "Child.run_upper_fallback()\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the upper-fallback lookup".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.12",
            "three-generation upper falls back to the grandparent",
            "upper skips the child frame and finds gp_only (701) on the grandparent",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: upper_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        UPPER_GRAND,
        perm_upper_grand_contract(),
        "Deploy the grandparent",
    );
    steps.extend(deploy_one(
        UPPER_PARENT,
        perm_upper_parent_contract(),
        "Deploy the parent",
    ));
    steps.extend(deploy_one(
        UPPER_CHILD,
        perm_upper_child_contract(),
        "Deploy the child",
    ));
    steps.push(TestStep::CallContractFitsh {
        description: "Run the parent's super lookup from the child".to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 255,
        lib_bindings: vec![("Child".to_string(), UPPER_CHILD.to_string())],
        fit_body: "Child.run_super()\nreturn 0".to_string(),
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the super lookup".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.13",
            "super reaches past the parent's override",
            "super resolves the grandparent's 700 even though the parent overrides it",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: upper_sources(),
        steps,
    }));

    let mut steps = deploy_one(
        EDGES,
        perm_call_edges_contract(),
        "Deploy the call edge probe",
    );
    steps.push(main_call(
        "Edges.deep_fail(10 as u64)\nreturn 0",
        "Fail at the base of a ten-frame chain",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the deep failure".to_string(),
    });
    steps.push(verify(Some("VM return failed")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CCE.14",
            "deep chain failure reports the deepest frame",
            "The innermost assert propagates verbatim through ten frames",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: edges_sources(),
        steps,
    }));
}
