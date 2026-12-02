use crate::testing::*;

const STK_GAS_MAX: u8 = 128;

const SHORT_LOCKUP: u64 = 100;

const LONG_LOCKUP: u64 = 2000;

fn push_filler_block(steps: &mut Vec<TestStep>, zhu: u64) {
    steps.push(TestStep::SubmitTransaction {
        description: format!("Submit advance-height filler tx ({} zhu)", zhu),
        password: "123457".to_string(),
        fee: "2:244".to_string(),
        gas_max: 0,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            serde_json::json!({ "to": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K", "zhu": zhu }),
        )],
    });
    steps.push(TestStep::MintBlock {
        description: "Mint advance-height block".to_string(),
    });
}

fn stake_first_owned_hacd_fit_body(lockup: u64) -> String {
    stake_first_owned_hacd_fit_body_with_prelude(lockup, "")
}

fn stake_first_owned_hacd_fit_body_with_prelude(lockup: u64, prelude: &str) -> String {
    format!(
        r#"
var staking = {{{{Staking}}}}
{prelude}Stk.prepare_stake({lockup} as u64)
var names = hacd_name_list(tx_main_addr(), 0x000000, 0x000001)
assert size(names) == 6
transfer_hacd_to(staking, 0x01 ++ names)
var me = tx_main_addr()
assert Stk.get_stake(me) == (1 as u64)
assert Stk.get_total_staked() == (1 as u64)
assert Stk.get_lockup_remaining(me) == ({lockup} as u64)
return 0
"#
    )
}

fn unstake_and_return_hacd_fit_body() -> String {
    r#"
var staking = {{Staking}}
var held = hacd_name_list(staking, 0x000000, 0x000001)
assert size(held) == 6
Stk.unstake()
transfer_hacd_from(staking, 0x01 ++ held)
var me = tx_main_addr()
assert Stk.get_stake(me) == (0 as u64)
assert Stk.get_total_staked() == (0 as u64)
assert hacd_owner_addrs(0x01 ++ held) == me
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.1",
            "Staking deployment",
            "Deploy staking contract and verify initial state",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total_staked (empty)".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_total_staked".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_staked = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query reward_per_block".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_reward_per_block".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "reward_per_block = 10000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.2",
            "Staking prepare_stake",
            "Prepare stake with valid lockup period",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Prepare 2000-block lockup and stake the caller's HACD".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: stake_first_owned_hacd_fit_body(LONG_LOCKUP),
            },
            TestStep::MintBlock {
                description: "Mint stake transaction".to_string(),
            },
            TestStep::Verify {
                description: "The stake position matches the prepared lockup".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "Unstake and hand the diamond back".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: unstake_and_return_hacd_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint unstake transaction".to_string(),
            },
            TestStep::Verify {
                description: "The position is cleared and the diamond is back with the caller"
                    .to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.3",
            "Staking short lockup FAILS",
            "Prepare stake with lockup below minimum (1440 blocks)",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Prepare stake with 100 blocks (below min)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: format!(
                    r#"
Stk.prepare_stake({} as u64)
return 0
"#,
                    SHORT_LOCKUP
                ),
            },
            TestStep::MintBlock {
                description: "Mint failed prepare_stake".to_string(),
            },
            TestStep::Verify {
                description: "Verify short lockup is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.4",
            "Staking query empty stake",
            "Query stake for address with no stake",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query stake for non-staker".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_stake".to_string(),
                params: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9:address".to_string(),
            },
            TestStep::Verify {
                description: "stake = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.5",
            "Unstake without stake FAILS",
            "Unstake when no stake exists",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Unstake without stake".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: r#"
Stk.unstake()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed unstake".to_string(),
            },
            TestStep::Verify {
                description: "Verify unstake without a position is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.6",
            "Claim without stake FAILS",
            "Claim rewards when no stake exists",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Claim rewards without stake".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: r#"
Stk.claim_rewards()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed claim".to_string(),
            },
            TestStep::Verify {
                description: "Verify reward claim without a position is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.7",
            "Extend lockup without stake FAILS",
            "Extend lockup when no stake exists",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Extend lockup without stake".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: format!(
                    r#"
Stk.extend_lockup({} as u64)
return 0
"#,
                    LONG_LOCKUP
                ),
            },
            TestStep::MintBlock {
                description: "Mint failed extend".to_string(),
            },
            TestStep::Verify {
                description: "Verify lockup extension without a position is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.8",
            "Query lockup remaining",
            "Query lockup remaining for non-staker returns 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query lockup remaining".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_lockup_remaining".to_string(),
                params: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9:address".to_string(),
            },
            TestStep::Verify {
                description: "lockup_remaining = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.9",
            "Query reward pool",
            "Query reward pool on fresh contract returns 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query reward pool".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_reward_pool".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "reward_pool = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.10",
            "Reward accrual and claim",
            "Fund pool, stake, unstake, restake, claim exactly 2 blocks of rewards and verify the payout",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Staking".to_string(),
                description: "Deploy staking".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Fund the reward pool with 0.01 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![],
                fit_body: r#"
var staking = {{Staking}}
transfer_hac_to(staking, zhu_to_hac(1000000 as u64))
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint pool funding".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after pool funding".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Stake the caller's first HACD under a 2000-block lockup".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: stake_first_owned_hacd_fit_body(LONG_LOCKUP),
            },
            TestStep::MintBlock {
                description: "Mint stake transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after stake".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Unstake and hand the diamond back".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: unstake_and_return_hacd_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint unstake transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after unstake".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Restake the same HACD under a 2000-block lockup".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: stake_first_owned_hacd_fit_body_with_prelude(
                    LONG_LOCKUP,
                    "assert Stk.get_stake(tx_main_addr()) == (0 as u64)\n",
                ),
            },
            TestStep::MintBlock {
                description: "Mint restake transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after restake".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Claim 2 blocks of rewards (20000 zhu)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: r#"
var staking = {{Staking}}
Stk.claim_rewards()
transfer_hac_from(staking, zhu_to_hac(20000 as u64))
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint claim transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after claim".to_string(),
            },
            TestStep::Verify {
                description: "Reward claim succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query the reward pool after the claim".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_reward_pool".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "reward_pool = 980000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "980000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query the restaked position".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_stake".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "stake = 1 after restake".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STK.11",
            "Early unstake penalty",
            "Stake 10 HACD under a 1440-block lockup, unstake after 2 blocks, verify the 10% penalty keeps 1 diamond in the contract",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Staking", &staking_contract())],
        steps: {
            let mut steps = vec![
                TestStep::DeployContract {
                    contract_name: "Staking".to_string(),
                    description: "Deploy staking".to_string(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Mint deploy".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after deploy".to_string(),
                },

                TestStep::CallContractFitsh {
                    description: "Fund the reward pool with 0.01 HAC".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: STK_GAS_MAX,
                    lib_bindings: vec![],
                    fit_body: r#"
var staking = {{Staking}}
transfer_hac_to(staking, zhu_to_hac(1000000 as u64))
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint pool funding".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after pool funding".to_string(),
                },

                TestStep::CallContractFitsh {
                    description: "Stake 10 HACD under a 1440-block lockup".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: STK_GAS_MAX,
                    lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                    fit_body: r#"
var staking = {{Staking}}
Stk.prepare_stake(1440 as u64)
transfer_hacd_to(staking, 0x0A ++ "AZIBVX" ++ "BWKYNT" ++ "KYVIHB" ++ "VKVYEW" ++ "XAYIZS" ++ "WYNEIX" ++ "INUMVW" ++ "YWHXWS" ++ "NENYVV" ++ "KBYBYK")
var me = tx_main_addr()
assert Stk.get_stake(me) == (10 as u64)
assert Stk.get_total_staked() == (10 as u64)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint stake transaction".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after stake".to_string(),
                },
                TestStep::Verify {
                    description: "Stake of 10 HACD succeeded".to_string(),
                    assertion: Assertion::TxSuccess,
                },
            ];

            push_filler_block(&mut steps, 7_001);

            steps.push(TestStep::CallContractFitsh {
                description: "Unstake early and take back the 9 remaining diamonds".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: STK_GAS_MAX,
                lib_bindings: vec![("Stk".to_string(), "Staking".to_string())],
                fit_body: r#"
var staking = {{Staking}}
var me = tx_main_addr()
Stk.unstake()
var returned = hacd_name_list(staking, 0x000000, 0x000009)
assert size(returned) == 54
transfer_hacd_from(staking, 0x09 ++ returned)
assert Stk.get_stake(me) == (0 as u64)
assert Stk.get_total_staked() == (0 as u64)
var penalized = hacd_name_list(staking, 0x000000, 0x000001)
assert size(penalized) == 6
assert hacd_owner_addrs(0x01 ++ penalized) == staking
return 0
"#
                .to_string(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint early-unstake transaction".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after early unstake".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Early unstake succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(TestStep::SandboxCall {
                description: "Query the reward pool after the penalty".to_string(),
                contract_key: "Staking".to_string(),
                function: "get_reward_pool".to_string(),
                params: "".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "reward_pool = 1000001 (funding + penalty)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000001".to_string(),
                },
            });
            steps
        },
    }));
}
