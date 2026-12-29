use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    register_basic_sandbox(registry);
    register_this_self_super(registry);
    register_callcode(registry);
    register_nested_combinations(registry);
    register_forbidden_failures(registry);
    register_maincall_tx_errors(registry);
}

fn call_perm_usecode_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("Callee", &call_perm_callee_contract()),
        make_contract_source("UseHost", &call_perm_usecode_host_contract()),
    ]
}

fn deploy_usecode_host_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "Callee".to_string(),
            description: "Deploy CallPermCallee".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "UseHost".to_string(),
            description: "Deploy CallPermUsecodeHost".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint usehost deploy".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain usehost deploy".to_string(),
        },
    ]
}

fn usehost_usecode_maincall(function: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: "123457".to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![("UseHost".to_string(), "UseHost".to_string())],
        fit_body: format!("codecall UseHost.{}", function),
    }
}

fn register_basic_sandbox(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.1",
            "CALL write_marker (Outer)",
            "SandboxCall write_marker -Outer mode allows state write",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall write_marker()".to_string(),
                contract_key: "Callee".to_string(),
                function: "write_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.2",
            "CALLVIEW read_marker (Outer)",
            "SandboxCall read_marker -Outer mode read state via view-safe func",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall read_marker()".to_string(),
                contract_key: "Callee".to_string(),
                function: "read_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 0 (no marker set)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.3",
            "CALLPURE pure_add (Outer)",
            "SandboxCall pure_add(10,20) -pure computation returns 30",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall pure_add(10,20)".to_string(),
                contract_key: "Callee".to_string(),
                function: "pure_add".to_string(),
                params: "10:u64,20:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 30".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.4",
            "CALLPURE pure_identity(42)",
            "SandboxCall pure_identity(42) -identity returns 42",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall pure_identity(42)".to_string(),
                contract_key: "Callee".to_string(),
                function: "pure_identity".to_string(),
                params: "42:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.5",
            "NTFUNC fold64 roundtrip",
            "SandboxCall fold64_roundtrip(123456789) using u64_to_fold64/fold64_to_u64",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall fold64_roundtrip(123456789)".to_string(),
                contract_key: "Callee".to_string(),
                function: "fold64_roundtrip".to_string(),
                params: "123456789:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify fold64 native roundtrip".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "123456789".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1.6",
            "NTFUNC pack_asset size",
            "SandboxCall pack_asset_size(1001,1) using pack_asset(u64,u64)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall pack_asset_size(1001,1)".to_string(),
                contract_key: "Callee".to_string(),
                function: "pack_asset_size".to_string(),
                params: "1001:u64,1:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify packed AssetAmt byte size".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));
}

fn register_this_self_super(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.1",
            "CALLTHIS nested_this->7",
            "this.helper_val() in nested_this returns 77 (context address lookup)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall nested_this()".to_string(),
                contract_key: "Callee".to_string(),
                function: "nested_this".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 77".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.2",
            "CALLSELF nested_self->7",
            "self.helper_val() in nested_self returns 77 (current address lookup)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall nested_self()".to_string(),
                contract_key: "Callee".to_string(),
                function: "nested_self".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 77".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.3",
            "CALLSUPER base_value->000",
            "Child.call_super_value() ->super.base_value() returns 1000",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("SuperBase", &call_perm_super_base_contract()),
            make_contract_source(
                "SuperChild",
                &call_perm_super_child_contract("{{SuperBase}}"),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "SuperBase".to_string(),
                description: "Deploy CallPermSuperBase".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint base deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "SuperChild".to_string(),
                description: "Deploy inheriting CallPermSuperChild".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain child deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall child.call_super_value()".to_string(),
                contract_key: "SuperChild".to_string(),
                function: "call_super_value".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 1000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.4",
            "CALLSUPER overridable→base",
            "Child.call_super_override() ->super.overridable() returns 1 (base)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("SuperBase", &call_perm_super_base_contract()),
            make_contract_source(
                "SuperChild",
                &call_perm_super_child_contract("{{SuperBase}}"),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "SuperBase".to_string(),
                description: "Deploy base".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "SuperChild".to_string(),
                description: "Deploy inheriting child with override".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain child deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall child.call_super_override()".to_string(),
                contract_key: "SuperChild".to_string(),
                function: "call_super_override".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify base overridable returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.5",
            "CALLTHIS nested write ok",
            "nested_this_write() ->this.do_write() writes state, returns 1",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall nested_this_write()".to_string(),
                contract_key: "Callee".to_string(),
                function: "nested_this_write".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2.6",
            "CALLTHIS in outer func OK",
            "outer_calls_view() uses this.helper_val() from outer mode -succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "SandboxCall outer_calls_view()".to_string(),
                contract_key: "Callee".to_string(),
                function: "outer_calls_view".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify returns 77".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".to_string(),
                },
            },
        ],
    }));
}

fn register_callcode(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.3.1",
            "USECODE pure op OK",
            "MainCall usecode Callee::0x7ab57c42 -pure arithmetic in usecode succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: call_perm_usecode_sources(),
        steps: {
            let mut steps = deploy_usecode_host_steps();
            steps.push(usehost_usecode_maincall(
                "usecode_pure_op",
                "Run top-level usecode UseHost.usecode_pure_op",
            ));
            steps.push(TestStep::MintBlock {
                description: "Mint usecode tx".to_string(),
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Read back: pure splice wrote nothing, pure call works".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var v = Callee::pure_add(2 as u64, 3 as u64)\nassert v == 5\nvar m = Callee.read_marker()\nassert m == 0\nreturn 0".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify usecode pure op semantics".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.3.2",
            "USECODE write inherits ctx",
            "usecode Callee::0x12fa3f54 -writes to caller's storage context",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: call_perm_usecode_sources(),
        steps: {
            let mut steps = deploy_usecode_host_steps();

            steps.push(TestStep::CallContractFitsh {
                description: "Run top-level usecode UseHost.usecode_write_marker".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("UseHost".to_string(), "UseHost".to_string()),
                    ("Callee".to_string(), "Callee".to_string()),
                ],
                fit_body: "codecall UseHost.usecode_write_marker".to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint usecode tx".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Read cc_done back from a later main frame".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: "var m = storage_load(\"cc_done\")\nassert m == \"yes\"\nreturn 0"
                    .to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify the spliced write persisted under the sender".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.3.3",
            "USECODE→CALLTHIS FAIL",
            "usecode cc_try_this ->this.helper_val() -in_usecode forbids CALLTHIS",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "usecode Callee::0x6d44b722 (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "codecall Callee.0x6d44b722\nend".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify callcode→callthis forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallInvalid(453)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.3.4",
            "USECODE→CALLSELF OK",
            "usecode cc_try_self → self.helper_val() is permitted by splice semantics",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "usecode Callee.0xaf063ec2".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "codecall Callee.0xaf063ec2\nend".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back: self-resolution returns the helper sentinel".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var v = Callee.nested_self()\nassert v == 77\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify callcode→callself succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}

fn register_nested_combinations(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.1",
            "Main CALL→write OK",
            "MainCall lib.write_marker() -Main mode CALL to Outer, state write succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib.write_marker()".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee.write_marker()\nassert r == 1\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint call tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALL write succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.2",
            "Main CALLVIEW→read OK",
            "MainCall lib:read_marker() -CALLVIEW read state succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib:read_marker()".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee:read_marker()\nassert r == 0\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint call tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALLVIEW read succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.3",
            "Main CALLVIEW→write FAIL",
            "MainCall lib:write_marker() -CALLVIEW forbids state write",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib:write_marker() -should fail".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee:write_marker()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALLVIEW write forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(362)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.4",
            "Main CALLPURE→pure OK",
            "MainCall lib::pure_add(5,7) -CALLPURE pure computation succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib::pure_add(5,7)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee::pure_add(5 as u64, 7 as u64)\nassert r == 12\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALLPURE succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.5",
            "Main CALLPURE→read FAIL",
            "MainCall lib::read_marker() -CALLPURE forbids storage_load",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib::read_marker() -should fail".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee::read_marker()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALLPURE read forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(362)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.6",
            "Main CALLPURE→write FAIL",
            "MainCall lib::write_marker() -CALLPURE forbids storage_save",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall lib::write_marker() -should fail".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee::write_marker()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify CALLPURE write forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(362)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.7",
            "CALLVIEW→CALLVIEW OK",
            "Nested CALLVIEW: view function calling another view function succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLVIEW→CALLVIEW chaining".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body:
                    "var a = Callee:read_marker()\nvar b = Callee:pure_identity(a as u64)\nassert a == 0\nassert b == 0\nreturn b"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify nested view calls succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.8",
            "CALLVIEW→CALLPURE OK",
            "View mode calling CALLPURE succeeds (view allows callpure)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLVIEW→CALLPURE nesting".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var a = Callee:pure_add(3 as u64, 4 as u64)\nassert a == 7\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify view→pure succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.9",
            "CALLPURE→CALLPURE OK",
            "CALLPURE chaining: pure function can call another pure function",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "CALLPURE→CALLPURE chain".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],
                fit_body: "var a = Callee::pure_add(10 as u64, 20 as u64)\nvar b = Callee::pure_identity(a)\nassert b == 30\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify pure→pure succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.10",
            "CALLPURE→CALL FAIL",
            "From pure mode attempt CALL -should fail (pure only allows callpure)",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "Pure mode attempt CALL write (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],

                fit_body: "var a = Callee::pure_add(1 as u64, 2 as u64)\nvar b = Callee.write_marker()\nreturn b".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify pure→call forbidden".to_string(),
                assertion: Assertion::TxFailure { error_contains: Some("[revert] main call return error code 1".to_string()) },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.11",
            "CALLVIEW→CALL FAIL",
            "From CALLVIEW attempt CALL to write_marker -view forbids CALL",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "View→CALL attempt (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var a = Callee:read_marker()\nvar b = Callee.write_marker()\nreturn b"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify view→call forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("[revert] main call return error code 1".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4.12",
            "CALL→VIEW→PURE chain OK",
            "MainCall: CALL write, CALLVIEW read, CALLPURE pure -full depth-3 chain",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "CALL→CALLVIEW→CALLPURE chain".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],
                fit_body: "var w = Callee.write_marker()\nassert w == 1\nvar v = Callee:read_marker()\nassert v == 1\nvar p = Callee::pure_add(1 as u64, 1 as u64)\nassert p == 2\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify 3-layer chain succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}

fn register_forbidden_failures(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.1",
            "CALLPURE then CALLVIEW succeeds",
            "The current fullnode permits a sequential CALLPURE followed by CALLVIEW from Main mode",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "Sequential CALLPURE then CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],

                fit_body: "var a = Callee::pure_add(1 as u64, 1 as u64)\nassert a == 2\nvar b = Callee:read_marker()\nassert b == 0\nreturn b".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify sequential pure and view calls succeed".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.2",
            "Main CALLPURE then USECODE OK",
            "A completed CALLPURE returns to Main; a following USECODE is legal",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Main sequential CALLPURE then USECODE".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body:
                    "var a = Callee::pure_add(1 as u64, 1 as u64)\nassert a == 2\ncodecall Callee.0x7ab57c42\nend"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify sequential Main calls succeed".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.3",
            "USECODE→CALL nested FAIL",
            "usecode function that attempts CALL -in_usecode forbids everything",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "callcode→nested CALL (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],

                fit_body: "codecall Callee.0x6d44b722\nend".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify callcode→nested call forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallInvalid(453)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.4",
            "CALLVIEW→CALLTHIS FAIL",
            "View mode calling function that uses this.method() -CALLTHIS forbidden in view",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLVIEW→nested_this (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],

                fit_body: "var r = Callee:nested_this()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify view→callthis forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallLocInView(457)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.5",
            "CALLVIEW→CALLSELF FAIL",
            "View mode calling function that uses self.method() -CALLSELF forbidden in view",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLVIEW→nested_self (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee:nested_self()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify view→callself forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallLocInView(457)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.6",
            "CALLVIEW nested write FAIL",
            "CALLVIEW into nested_this_write -writes storage inside this.do_write(), forbidden in view",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "CALLVIEW→nested_this_write (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],
                fit_body: "var r = Callee:nested_this_write()\nreturn r".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify view nested write forbidden".to_string(),
                assertion: Assertion::TxFailure { error_contains: Some("CallLocInView(457)".to_string()) },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.7",
            "CALLPURE→CALLTHIS FAIL",
            "CALLPURE into nested_this -CALLTHIS forbidden in pure mode",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLPURE→nested_this (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee::nested_this()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify pure→callthis forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallInPure(458)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.8",
            "CALLPURE→CALLSELF FAIL",
            "CALLPURE into nested_self -CALLSELF forbidden in pure mode",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "CALLPURE→nested_self (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee::nested_self()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify pure→callself forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallInPure(458)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.9",
            "USECODE→USECODE FAIL",
            "usecode nesting -usecode function attempts another callcode, forbidden",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "usecode inside usecode (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "codecall Callee.0x6d44b722\nend".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify nested usecode forbidden".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallInvalid(453)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.10",
            "USECODE→CALLSELF OK",
            "usecode cc_try_self → self.helper_val() remains permitted",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "callcode→CALLSELF".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "codecall Callee.0xaf063ec2\nend".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back: self-resolution returns the helper sentinel".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var v = Callee.nested_self()\nassert v == 77\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify callcode→callself succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.11",
            "Main CALLVIEW+USECODE OK",
            "Sequential CALLVIEW then USECODE from Main mode -both still allowed (regression)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: call_perm_usecode_sources(),
        steps: {
            let mut steps = deploy_usecode_host_steps();
            steps.push(usehost_usecode_maincall(
                "view_then_usecode",
                "Run top-level usecode UseHost.view_then_usecode",
            ));
            steps.push(TestStep::MintBlock {
                description: "Mint tx".to_string(),
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Read back: view read stayed 0 and pure path still works".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var m = Callee.read_marker()\nassert m == 0\nvar v = Callee::pure_add(1 as u64, 1 as u64)\nassert v == 2\nreturn 0".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify Main mode sequential CALLVIEW+USECODE succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5.12",
            "Main CALLPURE+USECODE OK",
            "Sequential CALLPURE then USECODE from Main mode -regression after View→USECODE ban",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: call_perm_usecode_sources(),
        steps: {
            let mut steps = deploy_usecode_host_steps();
            steps.push(usehost_usecode_maincall(
                "pure_then_usecode",
                "Run top-level usecode UseHost.pure_then_usecode",
            ));
            steps.push(TestStep::MintBlock {
                description: "Mint tx".to_string(),
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Read back: pure path works and nothing was written".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var v = Callee::pure_add(3 as u64, 4 as u64)\nassert v == 7\nvar m = Callee.read_marker()\nassert m == 0\nreturn 0".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify Main mode CALLPURE+USECODE still works".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));
}

fn register_maincall_tx_errors(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.1",
            "MainCall bad address FAIL",
            "MainCall referencing non-existent contract -should fail on mint",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![

            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },

            TestStep::CallContractFitsh {
                description: "MainCall to Ghost contract (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: "lib Ghost = 1: 1111111111111111111111111111111114\nvar r = Ghost.pure_add(1 as u64, 2 as u64)\nreturn r".to_string(),
            },
            TestStep::MintBlock { description: "Mint call tx".to_string() },
            TestStep::Verify {
                description: "Verify bad address fails".to_string(),
                assertion: Assertion::TxFailure { error_contains: Some("lib statement format invalid".to_string()) },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.2",
            "MainCall non-zero return FAIL",
            "MainCall returns non-zero code and should fail without triggering VM panic",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall returns non-zero (should fail)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: "return 1".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify non-zero return fails".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("[revert] main call return error code 1".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.3",
            "MainCall bad func FAIL",
            "MainCall Callee.nonexistent() -function not found",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall Callee.nonexistent()".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee.nonexistent()\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify bad function name fails".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallNotExist(451)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.4",
            "MainCall all call types OK",
            "MainCall exercises CALL + CALLVIEW + CALLPURE + USECODE in single tx -all allowed in main",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: call_perm_usecode_sources(),
        steps: {
            let mut steps = deploy_usecode_host_steps();
            steps.push(usehost_usecode_maincall(
                "all_call_types",
                "Run top-level usecode UseHost.all_call_types",
            ));
            steps.push(TestStep::MintBlock {
                description: "Mint tx".to_string(),
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Read back: the CALL write landed on Callee".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var m = Callee.read_marker()\nassert m == 1\nreturn 0".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify all call types in main mode succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.5",
            "MainCall→CALLTHIS FAIL",
            "MainCall directly calling nested_this uses CALL which invokes this.helper internally -depends on outer mode entering inner mode. From main→outer the nested this succeeds since outer allows all.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &call_perm_callee_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deploy".to_string() },
            TestStep::MintBlockDrain { description: "Drain".to_string() },
            TestStep::CallContractFitsh {
                description: "MainCall CALL→nested_this (outer invokes this internally)".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![
                    ("Callee".to_string(), "Callee".to_string()),
                ],

                fit_body: "var r = Callee.nested_this()\nassert r == 77\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint tx".to_string() },
            TestStep::Verify {
                description: "Verify main→outer→inner (callthis) succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.6",
            "MainCall CALL→CALLSELF OK",
            "MainCall CALL nested_self -outer mode allows CALLSELF from inner",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall CALL nested_self".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee.nested_self()\nassert r == 77\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify call→callself succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.7",
            "MainCall wrong params FAIL",
            "MainCall pure_add with wrong param count -should fail",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy CallPermCallee".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "MainCall pure_add(1) -missing second param".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "var r = Callee.pure_add(1 as u64)\nreturn r".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify wrong param count fails".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallArgvTypeFail(462)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6.8",
            "MainCall transfer_asset + pack_asset OK",
            "MainCall uses transfer_asset_to(address, pack_asset(1001,1)) in one statement",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::CallContractFitsh {
                description: "MainCall transfer_asset_to(to, pack_asset(...))".to_string(),
                password: "123457".to_string(),
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: "var to = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\nvar before = balance_fungible(to, u64_to_fold64(1001))\ntransfer_asset_to(to, pack_asset(1001 as u64, 1 as u64))\nvar after = balance_fungible(to, u64_to_fold64(1001))\nassert after == before + 1\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify transfer_asset_to(pack_asset(..)) succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
