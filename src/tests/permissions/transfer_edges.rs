use crate::testing::*;
use field::Address;
use sys::Account;

const WITNESS: &str = "PermTransferWitness";
const PASS: &str = "123457";

const BLACKHOLE: &str = "1111111111111111111114oLvT2";

const ALT_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

fn main_addr() -> String {
    let acc = Account::create_by_password(PASS).unwrap();
    Address::from(*acc.address()).to_readable()
}

fn witness_contract() -> Vec<ContractSource> {
    vec![make_contract_source(
        WITNESS,
        &perm_transfer_witness_contract(),
    )]
}

fn deploy_witness() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: WITNESS.to_string(),
            description: "Deploy the transfer witness".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint the witness deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain the witness deployment".to_string(),
        },
    ]
}

fn call(body: String, description: &str) -> TestStep {
    call_gassed(body, description, 64)
}

fn call_gassed(body: String, description: &str, gas_max: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max,
        lib_bindings: vec![("W".to_string(), WITNESS.to_string())],
        fit_body: body,
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the transfer outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

fn raw_call(body: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: 64,
        lib_bindings: vec![],
        fit_body: body.to_string(),
    }
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = deploy_witness();
    steps.push(call(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_hac_to(w, zhu_to_hac(77 as u64))\nreturn 0"),
        "Send exactly 77 zhu to the witness",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the PayableHAC identity pin".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read back the recorded zhu value".to_string(),
        contract_key: WITNESS.to_string(),
        function: "read_u64".to_string(),
        params: "7061795f6861635f7a6875:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the recorded zhu value is 77".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "77".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.1",
            "PayableHAC identity pin",
            "The hook observes from == tx main and the exact 77-zhu amount",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_sat_to(w, 88 as u64)\nreturn 0"),
        "Send exactly 88 sat to the witness",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the PayableSAT identity pin".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read back the recorded satoshi value".to_string(),
        contract_key: WITNESS.to_string(),
        function: "read_u64".to_string(),
        params: "7061795f7361745f76616c:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the recorded satoshi value is 88".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "88".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.2",
            "PayableSAT identity pin",
            "The hook observes from == tx main and the exact 88-satoshi amount",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call_gassed(
        format!(
            "var w = {{{{{WITNESS}}}}}\nassert size(\"ZZZYBX\") == 6\ntransfer_hacd_to(w, 0x01 ++ \"ZZZYBX\")\nreturn 0"
        ),
        "Send the dedicated diamond to the witness",
        255,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the PayableHACD identity pin".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Check the recorded packed names match".to_string(),
        contract_key: WITNESS.to_string(),
        function: "hacd_names_recorded".to_string(),
        params: "".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the packed names equal 0x01 ++ ZZZYBX".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.3",
            "PayableHACD identity pin",
            "The hook observes dianum == 1 and the packed diamond name bytes",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call(
        "var w = {{PermTransferWitness}}\ntransfer_asset_to(w, pack_asset(1012 as u64, 200 as u64))\nreturn 0".to_string(),
        "Send 200 units of asset 1012 to the witness",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the PayableAsset identity pin".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read back the recorded asset amount".to_string(),
        contract_key: WITNESS.to_string(),
        function: "read_u64".to_string(),
        params: "7061795f61737365745f616d74:bytes".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Verify the recorded amount is 200".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "200".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.4",
            "PayableAsset identity pin",
            "The hook observes from == tx main, serial == 1012 and amount == 200",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call_gassed(
        format!(
            "var w = {{{{{WITNESS}}}}}\nvar allowed = W.set_allow({main})\nassert allowed == 0\ntransfer_hac_to(w, zhu_to_hac(300 as u64))\nreturn 0",
            main = main_addr()
        ),
        "Whitelist the main address and fund the witness",
        255,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the whitelist setup".to_string(),
    });
    steps.push(verify(None));
    steps.push(call(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_hac_from(w, zhu_to_hac(5 as u64))\nreturn 0"),
        "Withdraw to the whitelisted recipient",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the whitelisted withdrawal".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.5",
            "PermitHAC conditional allow",
            "A whitelisted recipient passes the authorize hook",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call_gassed(
        format!(
            "var w = {{{{{WITNESS}}}}}\nvar allowed = W.set_allow({alt})\nassert allowed == 0\ntransfer_hac_to(w, zhu_to_hac(300 as u64))\nreturn 0",
            alt = ALT_ADDR
        ),
        "Whitelist an unrelated address and fund the witness",
        255,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the whitelist setup".to_string(),
    });
    steps.push(verify(None));
    steps.push(call(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_hac_from(w, zhu_to_hac(5 as u64))\nreturn 0"),
        "Withdraw to the non-whitelisted tx main",
    ));
    steps.push(verify(Some("PermitHAC return error code 1")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.6",
            "PermitHAC conditional deny",
            "A recipient outside the whitelist gets the error-code rejection",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call_gassed(
        format!(
            "var w = {{{{{WITNESS}}}}}\nvar allowed = W.set_allow({alt})\nassert allowed == 0\nassert size(\"NMSANE\") == 6\ntransfer_hacd_to(w, 0x01 ++ \"NMSANE\")\nreturn 0",
            alt = ALT_ADDR
        ),
        "Whitelist an unrelated address and send the diamond",
        255,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the diamond deposit".to_string(),
    });
    steps.push(verify(None));
    steps.push(call_gassed(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_hacd_from(w, 0x01 ++ \"NMSANE\")\nreturn 0"),
        "Move the diamond out to the non-whitelisted main",
        255,
    ));
    steps.push(verify(Some("PermitHACD return error code 1")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.7",
            "PermitHACD conditional deny",
            "The diamond authorize hook refuses a non-whitelisted recipient",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: witness_contract(),
        steps,
    }));

    for (id, name, mode, expected) in [
        (
            "TRA.8",
            "PermitSAT error-code rejection",
            1,
            "PermitSAT return error code 1",
        ),
        ("TRA.9", "PermitSAT in-hook throw", 2, "VM return failed"),
    ] {
        let mut steps = deploy_witness();
        steps.push(call(
            format!("var w = {{{{{WITNESS}}}}}\ntransfer_sat_to(w, 500 as u64)\nreturn 0"),
            "Fund the witness with satoshi",
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the sat funding".to_string(),
        });
        steps.push(verify(None));
        steps.push(call(
            format!(
                "var w = {{{{{WITNESS}}}}}\nvar armed = W.arm_permit_sat({mode} as u64)\nassert armed == 0\ntransfer_sat_from(w, 1 as u64)\nreturn 0"
            ),
            name,
        ));
        steps.push(verify(Some(expected)));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                name,
                "The two rejection shapes stay distinguishable at the tx boundary",
                TestCategory::Transfer,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: witness_contract(),
            steps,
        }));
    }

    let mut steps = vec![TestStep::MintBlockDrain {
        description: "Drain the pool before the edge probes".to_string(),
    }];
    steps.push(raw_call(
        "transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(0 as u64))\nreturn 0",
        "Attempt a zero-zhu HAC transfer to a third party",
    ));
    steps.push(verify(Some("value is not positive")));
    steps.push(raw_call(
        "var me = tx_main_addr()\ntransfer_hac_to(me, zhu_to_hac(0 as u64))\nreturn 0",
        "Attempt a zero-zhu self transfer through the VM",
    ));
    steps.push(verify(Some("value is not positive")));
    steps.push(raw_call(
        "var me = tx_main_addr()\nvar before = balance_coin(me)\ntransfer_hac_to(me, zhu_to_hac(1 as u64))\nassert balance_coin(me) == before\nreturn 0",
        "One-zhu self transfer leaves the in-call balance unchanged",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the positive self transfer".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.10",
            "Zero HAC rejected for both destinations",
            "Check zero amounts through the VM, then verify a positive self transfer preserves the balance",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![],
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(TestStep::SubmitTransaction {
        description: "Burn 1 zhu into the blackhole".to_string(),
        password: PASS.to_string(),
        fee: "1:248".to_string(),
        gas_max: 0,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            serde_json::json!({ "to": BLACKHOLE, "zhu": 1 }),
        )],
    });
    steps.push(TestStep::MintBlock {
        description: "Mint the blackhole burn".to_string(),
    });
    steps.push(verify(None));
    steps.push(TestStep::SandboxCall {
        description: "Read the blackhole balance after the burn".to_string(),
        contract_key: WITNESS.to_string(),
        function: "zhu_balance_of".to_string(),
        params: format!("{}:address", BLACKHOLE),
    });
    steps.push(TestStep::Verify {
        description: "Verify the blackhole balance stays zero".to_string(),
        assertion: Assertion::ReturnEquals {
            expected: "0".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.11",
            "blackhole transfer burns the coins",
            "The transfer succeeds and the blackhole balance reads zero immediately",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = vec![TestStep::MintBlockDrain {
        description: "Drain the pool before the edge probes".to_string(),
    }];
    steps.push(raw_call(
        "var me = tx_main_addr()\nvar before = hac_to_zhu(buf_left_drop(12, balance_coin(me)))\ntransfer_hac_to(me, zhu_to_hac(1 as u64))\nvar after = hac_to_zhu(buf_left_drop(12, balance_coin(me)))\nassert after == before\nreturn 0",
        "Self-transfer 1 zhu on the main account",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the self transfer".to_string(),
    });
    steps.push(verify(None));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.12",
            "privkey self-transfer is a no-op",
            "A privkey address may transfer HAC to itself; the balance is unchanged",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![],
        steps,
    }));

    let mut steps = deploy_witness();
    steps.push(call(
        format!("var w = {{{{{WITNESS}}}}}\ntransfer_hac_to(w, zhu_to_hac(300 as u64))\nreturn 0"),
        "Fund the witness",
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint the funding".to_string(),
    });
    steps.push(verify(None));
    steps.push(call(
        format!(
            "var w = {{{{{WITNESS}}}}}\nvar armed = W.set_allow({main})\nassert armed == 0\ntransfer_hac_from_to(w, w, zhu_to_hac(1 as u64))\nreturn 0",
            main = main_addr()
        ),
        "Attempt a contract-to-itself HAC transfer",
    ));
    steps.push(verify(Some(
        "non-privkey address cannot transfer HAC to self",
    )));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.13",
            "contract self-transfer refused",
            "A non-privkey (contract) address cannot transfer HAC to itself",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: witness_contract(),
        steps,
    }));

    let mut steps = vec![TestStep::MintBlockDrain {
        description: "Drain the pool before the edge probes".to_string(),
    }];
    steps.push(raw_call(
        "var me = tx_main_addr()\ntransfer_sat_from_to(me, me, 1 as u64)\nreturn 0",
        "Attempt a SAT self transfer",
    ));
    steps.push(verify(Some("cannot transfer to self")));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TRA.14",
            "SAT self-transfer always refused",
            "Unlike HAC, satoshi self transfers have no privkey fast path",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![],
        steps,
    }));

    {
        const DIA_PAIR: &str = "PermDiaPairWitness";
        let steps = vec![
            TestStep::DeployContract {
                contract_name: DIA_PAIR.to_string(),
                description: "Deploy the dia-pair witness".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the dia-pair deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the dia-pair deployment".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Transfer two genesis diamonds in one action".to_string(),
                password: PASS.to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                actions: vec![ActionData::new(
                    7,
                    "DiaToTrs",
                    serde_json::json!({
                        "to": format!("{{{{{}}}}}", DIA_PAIR),
                        "diamonds": "AAAEKE,AAAEVI",
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint the two-diamond transfer".to_string(),
            },
            verify(None),
            TestStep::SandboxCall {
                description: "Read the pair witness flag back".to_string(),
                contract_key: DIA_PAIR.to_string(),
                function: "ok_flag".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the hook recorded the transfer".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read the observed diamond count".to_string(),
                contract_key: DIA_PAIR.to_string(),
                function: "dia_num".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the hook observed dianum == 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read the observed packed-names size".to_string(),
                contract_key: DIA_PAIR.to_string(),
                function: "dia_size".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the packed layout: two 6-byte names concatenated".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "12".to_string(),
                },
            },
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "TRA.15",
                "PayableHACD observes a two-diamond transfer",
                "dianum == 2 and packed names = the two 6-byte names concatenated (12 bytes)",
                TestCategory::Transfer,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: vec![make_contract_source(DIA_PAIR, &perm_dia_pair_contract())],
            steps,
        }));
    }

    {
        const HOOK_BAL: &str = "PermHookBalance";
        let steps = vec![
            TestStep::DeployContract {
                contract_name: HOOK_BAL.to_string(),
                description: "Deploy the hook-balance probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the probe deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain the probe deployment".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Credit the probe with 77 zhu".to_string(),
                password: PASS.to_string(),
                fee: "".to_string(),
                gas_max: 255,
                lib_bindings: vec![],
                fit_body: format!(
                    "var h = {{{{{HOOK_BAL}}}}}\ntransfer_hac_to(h, zhu_to_hac(77 as u64))\nreturn 0"
                ),
            },
            TestStep::MintBlock {
                description: "Mint the hook-time balance tx".to_string(),
            },
            verify(None),
            TestStep::SandboxCall {
                description: "Read the hook-time balance".to_string(),
                contract_key: HOOK_BAL.to_string(),
                function: "self_zhu_at_hook".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the hook saw the credited balance".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".to_string(),
                },
            },
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "TRA.16",
                "receive hook observes the post-credit balance",
                "balance_coin(self) inside PayableHAC already includes the incoming amount",
                TestCategory::Transfer,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: vec![make_contract_source(
                HOOK_BAL,
                &perm_hook_balance_contract(),
            )],
            steps,
        }));
    }
}
