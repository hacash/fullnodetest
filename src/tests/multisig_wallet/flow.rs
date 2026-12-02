use crate::testing::*;

const MSIG_GAS_MAX: u8 = 160;

fn msig_owner_three_address() -> String {
    use field::Address;
    use sys::Account;
    let acc = Account::create_by_password("msig_owner_three").expect("owner 3 account");
    Address::from(*acc.address()).to_readable()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MSIG.1",
            "MultiSigWallet deployment and init",
            "Deploy wallet, init 2-of-2 owners, verify counts",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "MultiSigWallet",
            &multisig_wallet_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "MultiSigWallet".to_string(),
                description: "Deploy multisig".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init 2 owners, required 2".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: r#"
var owner1 = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
var owner2 = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
var owners = [owner1, owner2]
Ms.init(owners, 2)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint init tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after init".to_string(),
            },
            TestStep::Verify {
                description: "Init succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query owner count".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "get_owner_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "owner_count is 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query required confirmations".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "get_required".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "required is 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    fn msig_setup_steps(third_owner: Option<&str>) -> Vec<TestStep> {
        let init_body = match third_owner {
            Some(addr) => format!(
                r#"
var owner1 = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
var owner2 = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
var owner3 = {addr}
var owners = [owner1, owner2, owner3]
Ms.init(owners, 2)
return 0
"#
            ),
            None => r#"
var owner1 = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
var owner2 = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
var owners = [owner1, owner2]
Ms.init(owners, 2)
return 0
"#
            .to_string(),
        };
        let mut steps = vec![
            TestStep::DeployContract {
                contract_name: "MultiSigWallet".to_string(),
                description: "Deploy multisig".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init owners, required 2".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: init_body,
            },
            TestStep::MintBlock {
                description: "Mint init tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after init".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund the wallet with 1 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![],
                fit_body: r#"
var wallet = {{MultiSigWallet}}
transfer_hac_to(wallet, zhu_to_hac(100000000 as u64))
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint wallet funding".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after wallet funding".to_string(),
            },
        ];
        if let Some(addr) = third_owner {
            steps.push(TestStep::SubmitTransaction {
                description: "Fund the third owner for its confirm gas deposit".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                actions: vec![ActionData::new(
                    1,
                    "HacToTrs",
                    serde_json::json!({ "to": addr, "zhu": 1_000_000_000_000u64 }),
                )],
            });
            steps.push(TestStep::MintBlock {
                description: "Mint third owner funding".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after third owner funding".to_string(),
            });
        }

        steps.push(TestStep::CallContractFitsh {
            description: "Owner 1 submits a 0.3 HAC payout proposal".to_string(),
            password: "123457".to_string(),
            fee: "1:248".to_string(),
            gas_max: MSIG_GAS_MAX,
            lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
            fit_body: r#"
var id = Ms.submit_tx(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, 30000000 as u64, "payout")
assert id == (0 as u64)
return 0
"#
            .to_string(),
        });
        steps.push(TestStep::MintBlock {
            description: "Mint submit tx".to_string(),
        });
        steps.push(TestStep::MintBlockDrain {
            description: "Drain after submit".to_string(),
        });
        steps
    }

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MSIG.2",
            "Execute before quorum FAILS",
            "Executing a 2-of-2 pending tx with only the submitter's confirmation must revert",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "MultiSigWallet",
            &multisig_wallet_contract(),
        )],
        steps: {
            let mut steps = msig_setup_steps(None);
            steps.push(TestStep::CallContractFitsh {
                description: "Owner 1 executes with only one confirmation".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: r#"
Ms.execute_tx(0 as u64)
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint early execute".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Early execute below quorum is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MSIG.3",
            "Multisig submit, confirm, execute",
            "2-of-3 owners submit, two non-submitters confirm a 0.3 HAC payout, execute it, and verify state and balances",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "MultiSigWallet",
            &multisig_wallet_contract(),
        )],
        steps: {
            let owner3 = msig_owner_three_address();
            let mut steps = msig_setup_steps(Some(&owner3));
            steps.push(TestStep::SandboxCall {
                description: "Query confirm count after submit".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "get_confirm_count".to_string(),
                params: "0:u64".to_string(),
            });

            steps.push(TestStep::Verify {
                description: "count after submit is 0 (submitter confirm is flag-only)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Owner 2 confirms tx 0".to_string(),
                password: "123456".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: r#"
var r = Ms.confirm_tx(0 as u64)
assert r == (0 as u32)
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint confirm tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after confirm".to_string(),
            });
            steps.push(TestStep::SandboxCall {
                description: "Query confirm count after owner 2 confirms".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "get_confirm_count".to_string(),
                params: "0:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "count after first confirm = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Owner 3 confirms tx 0, reaching quorum".to_string(),
                password: "msig_owner_three".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: r#"
var r = Ms.confirm_tx(0 as u64)
assert r == (0 as u32)
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint third owner confirm tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after third owner confirm".to_string(),
            });
            steps.push(TestStep::SandboxCall {
                description: "Query confirm count after owner 3 confirms".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "get_confirm_count".to_string(),
                params: "0:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "quorum reached: count = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Owner 1 executes tx 0 and withdraws the approved 0.3 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![("Ms".to_string(), "MultiSigWallet".to_string())],
                fit_body: r#"
var wallet = {{MultiSigWallet}}
var r = Ms.execute_tx(0 as u64)
assert r == (0 as u32)
transfer_hac_from(wallet, zhu_to_hac(30000000 as u64))
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint execute tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after execute".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Execute succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(TestStep::SandboxCall {
                description: "Query executed flag".to_string(),
                contract_key: "MultiSigWallet".to_string(),
                function: "is_executed".to_string(),
                params: "0:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "tx 0 marked executed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::CallContractFitsh {
                description: "Wallet balance reduced by the exact payout".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: MSIG_GAS_MAX,
                lib_bindings: vec![],
                fit_body: r#"
var wallet = {{MultiSigWallet}}
var held = hac_to_zhu(buf_left_drop(12, balance_coin(wallet)))
assert held == (70000000 as u64)
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint balance probe".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Wallet holds 0.7 HAC after the payout".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));
}
