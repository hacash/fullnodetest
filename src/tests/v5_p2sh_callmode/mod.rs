use crate::testing::*;

const PASSWORD: &str = "123457";
const CALL_FEE: &str = "";
const P2SH_FEE: &str = "24:244";
const CALL_GAS: u8 = 64;
const P2SH_GAS: u8 = 255;

pub fn register(registry: &mut TestRegistry) {
    register_p2sh(registry);
    register_callmode(registry);
}

fn register_p2sh(registry: &mut TestRegistry) {
    register_p2sh_scenario(
        registry,
        "V5.P2SH.SINGLE.SIMPLE.1",
        "P2SH single simple unlock",
        "One-leaf scriptmh address unlocks with the correct witness.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shSingleSimpleUnlockSuccess,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.WITNESS.WRONG.1",
        "P2SH wrong witness rejected",
        "Correct scriptmh address with wrong witness bytes must fail.",
        ExpectedOutcome::Failure,
        ComplexNestedScenario::P2shWrongWitnessFail,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.WITNESS.OVERSIZE.1",
        "P2SH oversize witness guard",
        "Tool edge scenario rejects oversized witness before executing a valid unlock.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shToolEdgeChecksSuccess,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.LEAF.DUP.1",
        "P2SH duplicate leaf guard",
        "Canonical tree builder rejects duplicate leaf hashes before valid unlock.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shToolEdgeChecksSuccess,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.LEAF.ORDER.1",
        "P2SH leaf order canonicalization",
        "Same leaves in different order derive the same canonical scriptmh address.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.LEAF.INDEX.1",
        "P2SH leaf index overflow guard",
        "Out-of-range leaf index is rejected before a valid unlock is executed.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shToolEdgeChecksSuccess,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.P2SH.ODD_EVEN.1",
            "P2SH odd/even leaf trees",
            "3-leaf and 4-leaf canonical trees unlock each legal leaf.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: nested_boundary_sources(),
        steps: {
            let mut steps = deploy_nested_boundary_steps();
            steps.push(p2sh_step(
                "Run 3-leaf P2SH odd tree multi-unlock",
                ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess,
            ));
            steps.push(verify_success("Odd leaf tree unlocks succeeded"));
            steps.push(p2sh_step(
                "Run 4-leaf P2SH even tree multi-unlock",
                ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess,
            ));
            steps.push(verify_success("Even leaf tree unlocks succeeded"));
            steps
        },
    }));

    register_p2sh_scenario(
        registry,
        "V5.P2SH.CODECONF.MIXED.1",
        "P2SH mixed Bytecode/IRNode leaves",
        "One canonical tree mixes Bytecode and IRNode leaves without permission drift.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess,
    );

    register_p2sh_scenario(
        registry,
        "V5.P2SH.ADRLIBS.1",
        "P2SH mixed adrlibs leaves",
        "Mixed empty/single adrlibs leaves derive and unlock the same canonical address.",
        ExpectedOutcome::Success,
        ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.P2SH.USECODE.1",
            "P2SH leaf USECODE storage context",
            "A P2SH leaf executes USECODE against an adrlib contract; the library write must land in the scriptmh context and not in the library contract.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("V5UsecodeLib", &usecode_lib_contract())],
        steps: {
            let mut steps = deploy_steps("V5UsecodeLib");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "P2SH leaf executes USECODE write".to_string(),
                contract_key: "V5UsecodeLib".to_string(),
                scenario: ComplexNestedScenario::P2shUsecodeStorageContext,
                fee: P2SH_FEE.to_string(),
                gas_max: P2SH_GAS,
            });
            steps.push(verify_success("P2SH USECODE tx succeeded"));

            steps.push(storage_equals(
                "V5UsecodeLib",
                "0x63635f646f6e65:bytes",
                "null",
                "USECODE did not mutate library contract storage",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.P2SH.REPLAY.1",
            "P2SH raw unlock replay is rejected",
            "A successful P2SH unlock raw transaction is replayed byte-for-byte; the replay must be rejected and not mined again.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: nested_boundary_sources(),
        steps: {
            let mut steps = deploy_nested_boundary_steps();
            steps.push(p2sh_step(
                "Run P2SH unlock whose raw transaction will be replayed",
                ComplexNestedScenario::P2shSingleSimpleUnlockSuccess,
            ));
            steps.push(verify_success("Initial P2SH unlock scenario succeeded"));
            steps.push(TestStep::Verify {
                description: "Initial P2SH raw tx mined".to_string(),
                assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
            });
            steps.push(expect_step_failure(
                "Replay identical P2SH raw tx must fail",
                TestStep::SubmitLastRawTransaction {
                    description: "Replay identical P2SH unlock raw transaction".to_string(),
                    only_insert_txpool: false,
                },
            ));
            steps.push(TestStep::Verify {
                description: "Original P2SH tx remains the only mined copy".to_string(),
                assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.P2SH.ABST.CALLBACK.1",
            "P2SH unlock triggers ABST callback safely",
            "A P2SH unlock transfers HAC into a contract and triggers PayableHAC; callback state is observable and no extra callback context leaks in.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("AstProbe", &ast_action_probe_contract())],
        steps: {
            let mut steps = deploy_steps("AstProbe");
            steps.push(TestStep::RunComplexNestedScenario {
                description: "P2SH transfer into AstProbe triggers PayableHAC".to_string(),
                contract_key: "AstProbe".to_string(),
                scenario: ComplexNestedScenario::P2shAbstCallbackSuccess,
                fee: P2SH_FEE.to_string(),
                gas_max: P2SH_GAS,
            });
            steps.push(verify_success("P2SH callback tx succeeded"));
            steps.push(sandbox("AstProbe", "cb_count", ""));
            steps.push(verify_return("1"));
            steps.push(sandbox("AstProbe", "cb_mem_nil", ""));
            steps.push(verify_return("1"));
            steps.push(sandbox("AstProbe", "cb_glb_nil", ""));
            steps.push(verify_return("1"));
            steps
        },
    }));
}

fn register_callmode(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.VIEW_WRITE.1",
            "CALLVIEW write rejected",
            "CALLVIEW into write_marker must fail instead of mutating storage.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "V5ModeCallee",
            &mode_callee_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("V5ModeCallee");
            steps.push(expect_step_failure(
                "CALLVIEW write_marker fails",
                call_fitsh(
                    "CALLVIEW write_marker should fail",
                    &[("C", "V5ModeCallee")],
                    "var r = C:write_marker()\nreturn r",
                ),
            ));
            steps.push(sandbox("V5ModeCallee", "read_marker", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.PURE_READ.1",
            "CALLPURE read rejected",
            "CALLPURE into read_marker must fail on storage_load.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "V5ModeCallee",
            &mode_callee_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("V5ModeCallee");
            steps.push(expect_step_failure(
                "CALLPURE read_marker fails",
                call_fitsh(
                    "CALLPURE read_marker should fail",
                    &[("C", "V5ModeCallee")],
                    "var r = C::read_marker()\nreturn r",
                ),
            ));
            steps.push(sandbox("V5ModeCallee", "read_marker", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.PURE_CALL.1",
            "CALLPURE cannot call non-pure",
            "Pure continuation attempts CALL and must fail.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "V5ModeCallee",
            &mode_callee_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("V5ModeCallee");
            steps.push(expect_step_failure(
                "CALLPURE followed by CALL write fails",
                call_fitsh(
                    "CALLPURE followed by CALL write should fail",
                    &[("C", "V5ModeCallee")],
                    "var a = C::pure_add(1 as u64, 2 as u64)\nvar b = C.write_marker()\nreturn b",
                ),
            ));
            steps.push(sandbox("V5ModeCallee", "read_marker", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.VIEW_CALL.1",
            "CALLVIEW cannot call state-changing CALL",
            "View continuation attempts CALL write and must fail.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "V5ModeCallee",
            &mode_callee_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("V5ModeCallee");
            steps.push(expect_step_failure(
                "CALLVIEW followed by CALL write fails",
                call_fitsh(
                    "CALLVIEW followed by CALL write should fail",
                    &[("C", "V5ModeCallee")],
                    "var a = C:read_marker()\nvar b = C.write_marker()\nreturn b",
                ),
            ));
            steps.push(sandbox("V5ModeCallee", "read_marker", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.CALL_CHAIN.1",
            "CALL to CALLVIEW to CALLPURE chain",
            "Main CALL enters a contract that CALLVIEWs another contract which CALLPUREs a leaf.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("V5CallPure", &call_chain_pure_contract()),
            make_contract_source("V5CallView", &call_chain_view_contract()),
            make_contract_source("V5CallEntry", &call_chain_entry_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("V5CallPure");
            steps.extend(deploy_steps("V5CallView"));
            steps.extend(deploy_steps("V5CallEntry"));
            steps.push(call_fitsh(
                "Run CALL -> CALLVIEW -> CALLPURE chain",
                &[("E", "V5CallEntry")],
                "var r = E.chain_entry()\nassert r == (9 as u64)\nreturn 0",
            ));
            steps.push(mint("Mint call-chain tx"));
            steps.push(verify_success("CALL chain tx succeeded"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.USECODE.STORAGE.1",
            "USECODE storage owner follows current runtime",
            "Host CALL executes library code with USECODE and writes the host storage context.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: usecode_sources(),
        steps: {
            let mut steps = deploy_steps("V5UsecodeLib");
            steps.extend(deploy_steps("V5UsecodeHost"));
            steps.push(call_fitsh(
                "Host runs USECODE write",
                &[("H", "V5UsecodeHost")],
                "H.run_usecode_write()\nreturn 0",
            ));
            steps.push(mint("Mint usecode storage tx"));
            steps.push(verify_success("USECODE write tx succeeded"));
            steps.push(sandbox("V5UsecodeHost", "read_done", ""));
            steps.push(verify_return("1"));
            steps.push(sandbox("V5UsecodeLib", "read_done", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.USECODE.NESTED_CALL.1",
            "USECODE nested call rejected",
            "USECODE body attempts CALLTHIS and must fail/rollback.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: usecode_sources(),
        steps: {
            let mut steps = deploy_steps("V5UsecodeLib");
            steps.extend(deploy_steps("V5UsecodeHost"));
            steps.push(expect_step_failure(
                "USECODE body attempting CALLTHIS fails",
                call_fitsh(
                    "Host runs USECODE body that attempts CALLTHIS",
                    &[("H", "V5UsecodeHost")],
                    "var r = H.run_usecode_nested_this()\nreturn r",
                ),
            ));
            steps.push(sandbox("V5UsecodeHost", "read_done", ""));
            steps.push(verify_return("0"));
            steps.push(sandbox("V5UsecodeLib", "read_done", ""));
            steps.push(verify_return("0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.CALLTHIS.MAIN.1",
            "Main to outer CALLTHIS boundary",
            "Main CALL enters outer function; CALLTHIS is only performed inside callee context.",
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "V5ModeCallee",
            &mode_callee_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("V5ModeCallee");
            steps.push(call_fitsh(
                "Main CALL into function that uses CALLTHIS internally",
                &[("C", "V5ModeCallee")],
                "var r = C.nested_this()\nassert r == (77 as u64)\nreturn 0",
            ));
            steps.push(mint("Mint CALLTHIS boundary tx"));
            steps.push(verify_success("Main-to-outer CALLTHIS boundary succeeded"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.CALLSUPER.OVERRIDE.1",
            "CALLSUPER override dispatch",
            "Child override must not contaminate super.overridable dispatch.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("V5SuperBase", &super_base_contract()),
            make_contract_source("V5SuperChild", &super_child_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("V5SuperBase");
            steps.extend(deploy_steps("V5SuperChild"));
            steps.push(sandbox("V5SuperChild", "call_super_override", ""));
            steps.push(verify_return("1"));
            steps.push(sandbox("V5SuperChild", "call_self_override", ""));
            steps.push(verify_return("2"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.CONTEXT.ADDRESS.1",
            "context_address across CALL and USECODE",
            "CALL context stays on callee; USECODE context is recorded in the host storage context.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: {
            let mut contracts = usecode_sources();
            contracts.extend(context_chain_sources());
            contracts
        },
        steps: {
            let mut steps = deploy_steps("V5UsecodeLib");
            steps.extend(deploy_steps("V5UsecodeHost"));
            steps.extend(deploy_context_chain_steps());
            steps.push(call_fitsh(
                "USECODE stores host context address",
                &[("H", "V5UsecodeHost")],
                "H.run_usecode_context_store()\nreturn 0",
            ));
            steps.push(mint("Mint USECODE context tx"));
            steps.push(verify_success("USECODE context check succeeded"));
            steps.push(sandbox("V5UsecodeHost", "ctx_is_host", ""));
            steps.push(verify_return("1"));
            steps.push(sandbox("V5UsecodeLib", "ctx_is_self", ""));
            steps.push(verify_return("0"));
            steps.push(call_fitsh(
                "Nested CALL context address separation",
                &[("A", "V5ContextA")],
                "var r = A.check_chain()\nassert r == (1 as u64)\nreturn 0",
            ));
            steps.push(mint("Mint CALL context tx"));
            steps.push(verify_success("CALL context check succeeded"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.CALLMODE.MAIN_ADDR.1",
            "tx_main_addr stable across nested calls",
            "A calls B calls C; tx_main_addr remains the tx signer while context changes.",
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: context_chain_sources(),
        steps: {
            let mut steps = deploy_context_chain_steps();
            steps.push(call_fitsh(
                "Nested A -> B -> C main/context distinction",
                &[("A", "V5ContextA")],
                "var r = A.check_chain()\nassert r == (1 as u64)\nreturn 0",
            ));
            steps.push(mint("Mint main-addr chain tx"));
            steps.push(verify_success("tx_main_addr stayed stable"));
            steps
        },
    }));
}

fn register_p2sh_scenario(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    expected: ExpectedOutcome,
    scenario: ComplexNestedScenario,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(id, name, description, expected, TestPriority::P0),
        contracts: nested_boundary_sources(),
        steps: {
            let mut steps = deploy_nested_boundary_steps();
            steps.push(p2sh_step(name, scenario));
            if expected == ExpectedOutcome::Success {
                steps.push(verify_success("P2SH scenario succeeded"));
            } else {
                steps.push(TestStep::Verify {
                    description: format!("Verify rejection: {name}"),
                    assertion: Assertion::TxFailure {
                        error_contains: Some("return error code 403".to_string()),
                    },
                });
            }
            steps
        },
    }));
}

fn metadata(
    id: &str,
    name: &str,
    description: &str,
    expected: ExpectedOutcome,
    priority: TestPriority,
) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::CallLogic,
        expected,
        priority,
    )
    .with_tags(TestTags::new().security().edge())
}

fn nested_boundary_sources() -> Vec<ContractSource> {
    vec![make_contract_source(
        "V5NestedBoundary",
        &nested_boundary_contract(),
    )]
}

fn deploy_nested_boundary_steps() -> Vec<TestStep> {
    deploy_steps("V5NestedBoundary")
}

fn deploy_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        mint(&format!("Mint {} deploy", contract_name)),
        TestStep::MintBlockDrain {
            description: format!("Drain {} deploy", contract_name),
        },
    ]
}

fn deploy_context_chain_steps() -> Vec<TestStep> {
    let mut steps = deploy_steps("V5ContextC");
    steps.extend(deploy_steps("V5ContextB"));
    steps.extend(deploy_steps("V5ContextA"));
    steps
}

fn p2sh_step(description: &str, scenario: ComplexNestedScenario) -> TestStep {
    TestStep::RunComplexNestedScenario {
        description: description.to_string(),
        contract_key: "V5NestedBoundary".to_string(),
        scenario,
        fee: P2SH_FEE.to_string(),
        gas_max: P2SH_GAS,
    }
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn call_fitsh(description: &str, bindings: &[(&str, &str)], fit_body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASSWORD.to_string(),
        fee: CALL_FEE.to_string(),
        gas_max: CALL_GAS,
        lib_bindings: bindings
            .iter()
            .map(|(lib, contract)| ((*lib).to_string(), (*contract).to_string()))
            .collect(),
        fit_body: fit_body.to_string(),
    }
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn sandbox(contract_key: &str, function: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Sandbox {}.{}", contract_key, function),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn storage_equals(contract: &str, key: &str, expected: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::StorageEquals {
            contract: format!("{{{{{}}}}}", contract),
            key: key.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn verify_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn verify_return(expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Return equals {}", expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn mode_callee_contract() -> String {
    simple_contract(
        "V5ModeCallee",
        r#"
    function external ircode pure_add(a: u64, b: u64) -> u64 {
        return a + b
    }

    function external ircode read_marker() -> u64 {
        var v = storage_load("marker")
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode write_marker() -> u64 {
        var __sv_1_k = "marker"
        var __sv_1_v = "set"
        var __sv_1_old = storage_load(__sv_1_k)
        if __sv_1_old is nil {
            storage_new(__sv_1_k, __sv_1_v, 100)
        } else {
            storage_edit(__sv_1_k, __sv_1_v)
        }
        return 1
    }

    function external ircode nested_this() -> u64 {
        return this.helper_val()
    }

    function external ircode nested_self() -> u64 {
        return self.helper_val()
    }

    function helper_val() -> u64 {
        return 77
    }

    function external ircode nested_this_write() -> u64 {
        this.do_write()
        return 1
    }

    function do_write() -> u64 {
        var __sv_2_k = "nested_write"
        var __sv_2_v = "set"
        var __sv_2_old = storage_load(__sv_2_k)
        if __sv_2_old is nil {
            storage_new(__sv_2_k, __sv_2_v, 100)
        } else {
            storage_edit(__sv_2_k, __sv_2_v)
        }
        return 0
    }
"#,
    )
}

fn call_chain_pure_contract() -> String {
    simple_contract(
        "V5CallPure",
        r#"
    function external ircode pure_val() -> u64 {
        return 4
    }
"#,
    )
}

fn call_chain_view_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5CallView {
    library [
        P: {{V5CallPure}}
    ]

    function external ircode view_entry() -> u64 {
        var p = P::pure_val()
        return p + 3
    }
}
"#
    .to_string()
}

fn call_chain_entry_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5CallEntry {
    library [
        V: {{V5CallView}}
    ]

    function external ircode chain_entry() -> u64 {
        var v = V:view_entry()
        return v + 2
    }
}
"#
    .to_string()
}

fn usecode_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("V5UsecodeLib", &usecode_lib_contract()),
        make_contract_source("V5UsecodeHost", &usecode_host_contract()),
    ]
}

fn usecode_lib_contract() -> String {
    simple_contract(
        "V5UsecodeLib",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        return 0
    }

    function external ircode cc_write_marker() -> u64 {
        var __sv_1_k = "cc_done"
        var __sv_1_v = "yes"
        var __sv_1_old = storage_load(__sv_1_k)
        if __sv_1_old is nil {
            storage_new(__sv_1_k, __sv_1_v, 100)
        } else {
            storage_edit(__sv_1_k, __sv_1_v)
        }
        return 0
    }

    function external ircode cc_store_context() -> u64 {
        var __sv_2_k = "ctx"
        var __sv_2_v = context_address() as bytes
        var __sv_2_old = storage_load(__sv_2_k)
        if __sv_2_old is nil {
            storage_new(__sv_2_k, __sv_2_v, 100)
        } else {
            storage_edit(__sv_2_k, __sv_2_v)
        }
        return 0
    }

    function external ircode cc_try_this() -> u64 {
        this.helper_val()
        return 0
    }

    function helper_val() -> u64 {
        return 77
    }

    function external ircode read_done() -> u64 {
        var v = storage_load("cc_done")
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode ctx_is_self() -> u64 {
        var stored = storage_load("ctx")
        if stored is nil {
            return 0
        }
        if stored == (context_address() as bytes) {
            return 1
        }
        return 2
    }
"#,
    )
}

fn usecode_host_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5UsecodeHost {
    library [
        L: {{V5UsecodeLib}}
    ]

    function external ircode run_usecode_write() {
        codecall L.cc_write_marker()
    }

    function external ircode run_usecode_context_store() {
        codecall L.cc_store_context()
    }

    function external ircode ctx_is_host() -> u64 {
        var stored = storage_load("ctx")
        if stored is nil {
            return 0
        }
        if stored == (context_address() as bytes) {
            return 1
        }
        return 2
    }

    function external ircode run_usecode_nested_this() -> u64 {
        codecall L.cc_try_this()
    }

    function external ircode read_done() -> u64 {
        var v = storage_load("cc_done")
        if v is nil {
            return 0
        }
        return 1
    }
}
"#
    .to_string()
}

fn super_base_contract() -> String {
    simple_contract(
        "V5SuperBase",
        r#"
    function external ircode overridable() -> u64 {
        return 1
    }
"#,
    )
}

fn super_child_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5SuperChild {
    inherit [
        Base: {{V5SuperBase}}
    ]

    function external ircode overridable() -> u64 {
        return 2
    }

    function external ircode call_super_override() -> u64 {
        return super.overridable()
    }

    function external ircode call_self_override() -> u64 {
        return self.overridable()
    }
}
"#
    .to_string()
}

fn context_chain_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("V5ContextC", &context_c_contract()),
        make_contract_source("V5ContextB", &context_b_contract()),
        make_contract_source("V5ContextA", &context_a_contract()),
    ]
}

fn context_c_contract() -> String {
    simple_contract(
        "V5ContextC",
        r#"
    function external ircode get_main() -> address {
        return tx_main_addr()
    }

    function external ircode get_ctx() -> address {
        return context_address()
    }
"#,
    )
}

fn context_b_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5ContextB {
    library [
        C: {{V5ContextC}}
    ]

    function external ircode get_main() -> address {
        return tx_main_addr()
    }

    function external ircode get_ctx() -> address {
        return context_address()
    }

    function external ircode check_c() -> u64 {
        var c_main = C.get_main()
        assert c_main == tx_main_addr()
        var c_ctx = C.get_ctx()
        assert c_ctx != context_address()
        assert c_ctx != tx_main_addr()
        return 1
    }
}
"#
    .to_string()
}

fn context_a_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5ContextA {
    library [
        B: {{V5ContextB}}
    ]

    function external ircode check_chain() -> u64 {
        assert context_address() != tx_main_addr()
        var b_main = B.get_main()
        assert b_main == tx_main_addr()
        var b_ctx = B.get_ctx()
        assert b_ctx != context_address()
        assert b_ctx != tx_main_addr()
        var ok = B.check_c()
        assert ok == (1 as u64)
        return 1
    }
}
"#
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use field::{Address, Uint4};
    use sys::Account;

    fn dummy_contract_addr() -> String {
        let acc = Account::create_by_password(PASSWORD).expect("dummy account");
        let addr = Address::from(*acc.address());
        vm::ContractAddress::calculate(
            &addr,
            &Uint4::from(777u32),
            &mainnet::params::address_policy(),
        )
        .unwrap()
        .to_readable()
    }

    #[test]
    fn v5_registers_expected_executable_cases() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        let expected_ids = [
            "V5.P2SH.SINGLE.SIMPLE.1",
            "V5.P2SH.WITNESS.WRONG.1",
            "V5.P2SH.WITNESS.OVERSIZE.1",
            "V5.P2SH.LEAF.DUP.1",
            "V5.P2SH.LEAF.ORDER.1",
            "V5.P2SH.LEAF.INDEX.1",
            "V5.P2SH.ODD_EVEN.1",
            "V5.P2SH.CODECONF.MIXED.1",
            "V5.P2SH.ADRLIBS.1",
            "V5.P2SH.USECODE.1",
            "V5.P2SH.REPLAY.1",
            "V5.P2SH.ABST.CALLBACK.1",
            "V5.CALLMODE.VIEW_WRITE.1",
            "V5.CALLMODE.PURE_READ.1",
            "V5.CALLMODE.PURE_CALL.1",
            "V5.CALLMODE.VIEW_CALL.1",
            "V5.CALLMODE.CALL_CHAIN.1",
            "V5.CALLMODE.USECODE.STORAGE.1",
            "V5.CALLMODE.USECODE.NESTED_CALL.1",
            "V5.CALLMODE.CALLTHIS.MAIN.1",
            "V5.CALLMODE.CALLSUPER.OVERRIDE.1",
            "V5.CALLMODE.CONTEXT.ADDRESS.1",
            "V5.CALLMODE.MAIN_ADDR.1",
        ];

        assert_eq!(registry.count(), expected_ids.len());
        for id in expected_ids {
            assert!(registry.get(id).is_some(), "missing registered case {id}");
        }
    }

    #[test]
    fn v5_custom_contracts_compile_after_placeholder_resolution() {
        let dummy_addr = dummy_contract_addr();
        for (name, source) in [
            ("V5ModeCallee", mode_callee_contract()),
            ("V5CallPure", call_chain_pure_contract()),
            (
                "V5CallView",
                call_chain_view_contract().replace("{{V5CallPure}}", &dummy_addr),
            ),
            (
                "V5CallEntry",
                call_chain_entry_contract().replace("{{V5CallView}}", &dummy_addr),
            ),
            ("V5UsecodeLib", usecode_lib_contract()),
            (
                "V5UsecodeHost",
                usecode_host_contract().replace("{{V5UsecodeLib}}", &dummy_addr),
            ),
            ("V5SuperBase", super_base_contract()),
            (
                "V5SuperChild",
                super_child_contract().replace("{{V5SuperBase}}", &dummy_addr),
            ),
            ("V5ContextC", context_c_contract()),
            (
                "V5ContextB",
                context_b_contract().replace("{{V5ContextC}}", &dummy_addr),
            ),
            (
                "V5ContextA",
                context_a_contract().replace("{{V5ContextB}}", &dummy_addr),
            ),
        ] {
            crate::testing::compile_fitsh_snippet(&source)
                .unwrap_or_else(|e| panic!("{}: {:?}", name, e));
        }
    }
}
