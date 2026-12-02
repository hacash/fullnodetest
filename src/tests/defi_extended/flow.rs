use crate::testing::*;
use serde_json::json;

const GENESIS_ADDR_PARAM: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address";

const MAIN_PASSWORD: &str = "123457";
const CALL_FEE: &str = "1:248";
const ADVANCE_FEE: &str = "2:244";
const ADVANCE_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const DEFI_GAS_MAX: u8 = 128;

fn dep_drain(name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: name.to_string(),
            description: format!("Deploy {}", name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain pool".to_string(),
        },
    ]
}

fn mc_call(contract: &str, password: &str, body: &str, desc: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: desc.to_string(),
        password: password.to_string(),
        fee: CALL_FEE.to_string(),
        gas_max: DEFI_GAS_MAX,
        lib_bindings: vec![(contract.to_string(), contract.to_string())],
        fit_body: body.to_string(),
    }
}

fn advance_blocks(steps: &mut Vec<TestStep>, salt: u64, from_round: u64, count: u32) {
    for i in 0..count {
        let zhu = salt * 100 + from_round + i as u64;
        steps.push(TestStep::SubmitTransaction {
            description: format!(
                "Advance-height filler tx {} ({} zhu)",
                from_round + i as u64,
                zhu
            ),
            password: MAIN_PASSWORD.to_string(),
            fee: ADVANCE_FEE.to_string(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": ADVANCE_TO, "zhu": zhu }),
            )],
        });
        steps.push(TestStep::MintBlock {
            description: format!("Mint advance block {}", from_round + i as u64),
        });
    }
}

fn mc_mint(desc: &str) -> TestStep {
    TestStep::MintBlock {
        description: desc.to_string(),
    }
}

fn mc_read(contract: &str, function: &str, params: &str, desc: &str) -> TestStep {
    TestStep::SandboxCall {
        description: desc.to_string(),
        contract_key: contract.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn mc_eq(expected: &str, desc: &str) -> TestStep {
    TestStep::Verify {
        description: desc.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn mc_ok(desc: &str) -> TestStep {
    TestStep::Verify {
        description: desc.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TKL.1",
            "TokenLockup deploy",
            "Deploy TokenLockup; releasable is 0 without lock",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "TokenLockup",
            &token_lockup_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TokenLockup".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "releasable(genesis)".to_string(),
                contract_key: "TokenLockup".to_string(),
                function: "releasable".to_string(),
                params: GENESIS_ADDR_PARAM.to_string(),
            },
            TestStep::Verify {
                description: "releasable == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FEE.1",
            "FeeDistributor deploy",
            "Deploy FeeDistributor; pool is 0 before init",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FeeDistributor",
            &fee_distributor_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FeeDistributor".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "get_pool".to_string(),
                contract_key: "FeeDistributor".to_string(),
                function: "get_pool".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "pool == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AUC.1",
            "DutchAuction deploy",
            "Deploy DutchAuction; price 0 before configure",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("DutchAuction", &auction_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DutchAuction".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "current_price".to_string(),
                contract_key: "DutchAuction".to_string(),
                function: "current_price".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "price == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LOT.1",
            "SimpleLottery deploy",
            "Deploy SimpleLottery; ticket_count is 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SimpleLottery", &lottery_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "SimpleLottery".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "ticket_count".to_string(),
                contract_key: "SimpleLottery".to_string(),
                function: "ticket_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "count == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INS.1",
            "InsurancePool deploy",
            "Deploy InsurancePool; surplus is 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "InsurancePool",
            &insurance_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "InsurancePool".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "surplus".to_string(),
                contract_key: "InsurancePool".to_string(),
                function: "surplus".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "surplus == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LM.1",
            "LiquidityMining deploy",
            "Deploy LiquidityMining; total_staked is 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "LiquidityMining",
            &liquidity_mining_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LiquidityMining".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "total_staked".to_string(),
                contract_key: "LiquidityMining".to_string(),
                function: "total_staked".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TL.1",
            "Timelock deploy",
            "Deploy Timelock; unknown op not ready",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Timelock", &timelock_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Timelock".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "ready(0)".to_string(),
                contract_key: "Timelock".to_string(),
                function: "ready".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "ready == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PF.1",
            "TwapPriceFeed deploy",
            "Deploy TwapPriceFeed; last price 0 before init",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "TwapPriceFeed",
            &price_feed_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TwapPriceFeed".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "get_last".to_string(),
                contract_key: "TwapPriceFeed".to_string(),
                function: "get_last".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "last == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BAT.1",
            "BatchTransferStub verify_split",
            "Equal split 100 into 4 x 25 is valid",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "BatchTransferStub",
            &batch_transfer_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BatchTransferStub".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "verify_split".to_string(),
                contract_key: "BatchTransferStub".to_string(),
                function: "verify_split".to_string(),
                params: "100:u64,4:u64,25:u64".to_string(),
            },
            TestStep::Verify {
                description: "returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VST.1",
            "VestingSchedule deploy",
            "Deploy VestingSchedule; vested is 0 without schedule",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("VestingSchedule", &vesting_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "VestingSchedule".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "vested(genesis)".to_string(),
                contract_key: "VestingSchedule".to_string(),
                function: "vested".to_string(),
                params: GENESIS_ADDR_PARAM.to_string(),
            },
            TestStep::Verify {
                description: "vested == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PERP.1",
            "PerpPosition deploy",
            "Deploy PerpPosition; no position -> liquidation_price 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P3,
        ),
        contracts: vec![make_contract_source(
            "PerpPosition",
            &perp_position_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PerpPosition".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "liquidation_price(genesis)".to_string(),
                contract_key: "PerpPosition".to_string(),
                function: "liquidation_price".to_string(),
                params: GENESIS_ADDR_PARAM.to_string(),
            },
            TestStep::Verify {
                description: "liq price == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OPT.1",
            "VanillaOption intrinsic call",
            "intrinsic call spot 100 strike 80 -> 20",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P3,
        ),
        contracts: vec![make_contract_source("VanillaOption", &options_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "VanillaOption".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "intrinsic".to_string(),
                contract_key: "VanillaOption".to_string(),
                function: "intrinsic".to_string(),
                params: "100:u64,80:u64,1:u32".to_string(),
            },
            TestStep::Verify {
                description: "intrinsic == 20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TKL.2",
            "TokenLockup real lock lifecycle",
            "register_lock(8000, dur 3) on-chain; releasable goes 2666 -> 5333 -> 8000 as blocks pass",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("TokenLockup", &token_lockup_contract())],
        steps: {
            let mut steps = dep_drain("TokenLockup");
            steps.push(mc_call("TokenLockup", MAIN_PASSWORD, r#"
TokenLockup.register_lock(8000 as u64, 3 as u64)
return 0"#, "register_lock(8000, dur 3) on-chain"));
            steps.push(mc_mint("Mint register_lock"));
            steps.push(mc_read("TokenLockup", "releasable", GENESIS_ADDR_PARAM, "releasable right after lock"));
            steps.push(mc_eq("2666", "releasable == floor(8000*1/3) = 2666 (elapsed 1)"));
            advance_blocks(&mut steps, 1, 1, 1);
            steps.push(mc_read("TokenLockup", "releasable", GENESIS_ADDR_PARAM, "releasable after one more block"));
            steps.push(mc_eq("5333", "releasable == floor(8000*2/3) = 5333 (elapsed 2)"));
            advance_blocks(&mut steps, 1, 2, 3);
            steps.push(mc_read("TokenLockup", "releasable", GENESIS_ADDR_PARAM, "releasable after duration"));
            steps.push(mc_eq("8000", "releasable == 8000 (elapsed >= duration)"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FEE.2",
            "FeeDistributor real fee accumulation",
            "init on-chain, add_fees 5000 then 2500, committed pool reads 7500",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FeeDistributor",
            &fee_distributor_contract(),
        )],
        steps: {
            let mut steps = dep_drain("FeeDistributor");
            steps.push(mc_call(
                "FeeDistributor",
                MAIN_PASSWORD,
                r#"
FeeDistributor.init()
return 0"#,
                "init on-chain",
            ));
            steps.push(mc_mint("Mint init"));
            steps.push(mc_read(
                "FeeDistributor",
                "get_pool",
                "",
                "pool right after init",
            ));
            steps.push(mc_eq("0", "pool == 0 after init"));
            steps.push(mc_call(
                "FeeDistributor",
                MAIN_PASSWORD,
                r#"
FeeDistributor.add_fees(5000 as u64)
return 0"#,
                "add_fees(5000) on-chain",
            ));
            steps.push(mc_mint("Mint add_fees 5000"));
            steps.push(mc_call(
                "FeeDistributor",
                MAIN_PASSWORD,
                r#"
FeeDistributor.add_fees(2500 as u64)
return 0"#,
                "add_fees(2500) on-chain",
            ));
            steps.push(mc_mint("Mint add_fees 2500"));
            steps.push(mc_read(
                "FeeDistributor",
                "get_pool",
                "",
                "pool after both add_fees",
            ));
            steps.push(mc_eq("7500", "pool == 7500"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FEE.3",
            "FeeDistributor owner gate",
            "add_fees from a non-owner account aborts the maincall",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FeeDistributor",
            &fee_distributor_contract(),
        )],
        steps: {
            let mut steps = dep_drain("FeeDistributor");
            steps.push(mc_call(
                "FeeDistributor",
                MAIN_PASSWORD,
                r#"
FeeDistributor.init()
return 0"#,
                "init on-chain (owner = main)",
            ));
            steps.push(mc_mint("Mint init"));
            steps.push(mc_call(
                "FeeDistributor",
                "123456",
                r#"
FeeDistributor.add_fees(999 as u64)
return 0"#,
                "add_fees(999) from non-owner account",
            ));
            steps.push(TestStep::Verify {
                description: "non-owner add_fees aborts".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AUC.2",
            "DutchAuction real price curve",
            "configure(900, 300, dur 6) on-chain; current_price reads 800 one block in and 300 after expiry",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("DutchAuction", &auction_contract())],
        steps: {
            let mut steps = dep_drain("DutchAuction");
            steps.push(mc_call("DutchAuction", MAIN_PASSWORD, r#"
DutchAuction.configure(900 as u64, 300 as u64, 6 as u64)
return 0"#, "configure(900, 300, 6) on-chain"));
            steps.push(mc_mint("Mint configure"));
            steps.push(mc_read("DutchAuction", "current_price", "", "price right after configure"));
            steps.push(mc_eq("800", "price == 900 - 600*1/6 = 800 (elapsed 1)"));
            advance_blocks(&mut steps, 2, 1, 7);
            steps.push(mc_read("DutchAuction", "current_price", "", "price after duration elapsed"));
            steps.push(mc_eq("300", "price == 300 (elapsed >= duration)"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LOT.2",
            "SimpleLottery real ticket sales",
            "three on-chain buy_ticket txs in one block, committed ticket_count == 3",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SimpleLottery", &lottery_contract())],
        steps: {
            let mut steps = dep_drain("SimpleLottery");

            steps.push(mc_call(
                "SimpleLottery",
                MAIN_PASSWORD,
                r#"
var u1 = 1 as u64
SimpleLottery.buy_ticket()
return 0"#,
                "buy_ticket #1 on-chain",
            ));
            steps.push(mc_call(
                "SimpleLottery",
                MAIN_PASSWORD,
                r#"
var u2 = 2 as u64
SimpleLottery.buy_ticket()
return 0"#,
                "buy_ticket #2 on-chain",
            ));
            steps.push(mc_call(
                "SimpleLottery",
                MAIN_PASSWORD,
                r#"
var u3 = 3 as u64
SimpleLottery.buy_ticket()
return 0"#,
                "buy_ticket #3 on-chain",
            ));
            steps.push(mc_mint("Mint all three ticket txs in one block"));
            steps.push(mc_read(
                "SimpleLottery",
                "ticket_count",
                "",
                "committed ticket count",
            ));
            steps.push(mc_eq("3", "ticket_count == 3"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INS.2",
            "InsurancePool real premium/claim flow",
            "note_premium 700+300 and note_claim 250 on-chain; committed surplus == 750",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "InsurancePool",
            &insurance_pool_contract(),
        )],
        steps: {
            let mut steps = dep_drain("InsurancePool");
            steps.push(mc_call(
                "InsurancePool",
                MAIN_PASSWORD,
                r#"
InsurancePool.note_premium(700 as u64)
return 0"#,
                "note_premium(700) on-chain",
            ));
            steps.push(mc_mint("Mint premium 700"));
            steps.push(mc_call(
                "InsurancePool",
                MAIN_PASSWORD,
                r#"
InsurancePool.note_premium(300 as u64)
return 0"#,
                "note_premium(300) on-chain",
            ));
            steps.push(mc_mint("Mint premium 300"));
            steps.push(mc_call(
                "InsurancePool",
                MAIN_PASSWORD,
                r#"
InsurancePool.note_claim(250 as u64)
return 0"#,
                "note_claim(250) on-chain",
            ));
            steps.push(mc_mint("Mint claim 250"));
            steps.push(mc_read("InsurancePool", "surplus", "", "committed surplus"));
            steps.push(mc_eq("750", "surplus == 750"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LM.2",
            "LiquidityMining real staking totals",
            "two stake_units(400) on-chain; committed total_staked and user_stake both 800",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "LiquidityMining",
            &liquidity_mining_contract(),
        )],
        steps: {
            let mut steps = dep_drain("LiquidityMining");
            steps.push(mc_call(
                "LiquidityMining",
                MAIN_PASSWORD,
                r#"
var u1 = 1 as u64
LiquidityMining.stake_units(400 as u64)
return 0"#,
                "stake_units(400) #1 on-chain",
            ));
            steps.push(mc_call(
                "LiquidityMining",
                MAIN_PASSWORD,
                r#"
var u2 = 2 as u64
LiquidityMining.stake_units(400 as u64)
return 0"#,
                "stake_units(400) #2 on-chain",
            ));
            steps.push(mc_mint("Mint both stakes in one block"));
            steps.push(mc_read(
                "LiquidityMining",
                "total_staked",
                "",
                "committed total",
            ));
            steps.push(mc_eq("800", "total_staked == 800"));
            steps.push(mc_read(
                "LiquidityMining",
                "user_stake",
                GENESIS_ADDR_PARAM,
                "committed user stake",
            ));
            steps.push(mc_eq("800", "user_stake(main) == 800"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TL.2",
            "Timelock real schedule",
            "schedule(eta 10000000, op 7) on-chain; ready(7)==0 and eta_of(7)==10000000 from committed state",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Timelock", &timelock_contract())],
        steps: {
            let mut steps = dep_drain("Timelock");
            steps.push(mc_call("Timelock", MAIN_PASSWORD, r#"
Timelock.schedule(10000000 as u64, 7 as u64)
return 0"#, "schedule(eta 10000000, op 7) on-chain"));
            steps.push(mc_mint("Mint schedule"));
            steps.push(mc_read("Timelock", "ready", "7:u64", "op 7 readiness"));
            steps.push(mc_eq("0", "ready(7) == 0 (eta in the future)"));
            steps.push(mc_read("Timelock", "eta_of", "7:u64", "stored eta"));
            steps.push(mc_eq("10000000", "eta_of(7) == 10000000"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "TL.3",
            "Timelock past eta rejection",
            "schedule(eta 2) aborts because the chain height is already >= 2",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Timelock", &timelock_contract())],
        steps: {
            let mut steps = dep_drain("Timelock");
            steps.push(mc_call(
                "Timelock",
                MAIN_PASSWORD,
                r#"
Timelock.schedule(2 as u64, 8 as u64)
return 0"#,
                "schedule(eta 2, op 8) on-chain",
            ));
            steps.push(TestStep::Verify {
                description: "past-eta schedule aborts".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PF.2",
            "TwapPriceFeed real update/cumulative flow",
            "init_price(100); update(150) at +1 block adds 100*1 to cum; update(200) at +3 blocks adds 150*3",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("TwapPriceFeed", &price_feed_contract())],
        steps: {
            let mut steps = dep_drain("TwapPriceFeed");
            steps.push(mc_call("TwapPriceFeed", MAIN_PASSWORD, r#"
TwapPriceFeed.init_price(100 as u64)
return 0"#, "init_price(100) on-chain"));
            steps.push(mc_mint("Mint init (commit at block B1)"));
            steps.push(mc_call("TwapPriceFeed", MAIN_PASSWORD, r#"
TwapPriceFeed.update(150 as u64)
return 0"#, "update(150) on-chain (dt = 1)"));
            steps.push(mc_mint("Mint update 150 (commit at block B2)"));
            steps.push(mc_read("TwapPriceFeed", "get_last", "", "committed last price"));
            steps.push(mc_eq("150", "last == 150"));
            steps.push(mc_read("TwapPriceFeed", "get_cumulative", "", "committed cumulative"));
            steps.push(mc_eq("100", "cumulative == 100*1 = 100"));
            advance_blocks(&mut steps, 4, 1, 2);
            steps.push(mc_call("TwapPriceFeed", MAIN_PASSWORD, r#"
TwapPriceFeed.update(200 as u64)
return 0"#, "update(200) on-chain (dt = 3)"));
            steps.push(mc_mint("Mint update 200 (commit at block B5)"));
            steps.push(mc_read("TwapPriceFeed", "get_last", "", "committed last price"));
            steps.push(mc_eq("200", "last == 200"));
            steps.push(mc_read("TwapPriceFeed", "get_cumulative", "", "committed cumulative"));
            steps.push(mc_eq("550", "cumulative == 100*1 + 150*3 = 550"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PF.3",
            "TwapPriceFeed owner gate",
            "update from a non-owner account aborts the maincall",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "TwapPriceFeed",
            &price_feed_contract(),
        )],
        steps: {
            let mut steps = dep_drain("TwapPriceFeed");
            steps.push(mc_call(
                "TwapPriceFeed",
                MAIN_PASSWORD,
                r#"
TwapPriceFeed.init_price(100 as u64)
return 0"#,
                "init_price(100) on-chain (owner = main)",
            ));
            steps.push(mc_mint("Mint init"));
            steps.push(mc_call(
                "TwapPriceFeed",
                "123456",
                r#"
TwapPriceFeed.update(1 as u64)
return 0"#,
                "update(1) from non-owner account",
            ));
            steps.push(TestStep::Verify {
                description: "non-owner update aborts".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BAT.2",
            "BatchTransferStub real split verification",
            "verify_split(100,4,25) returns 1 and verify_split(100,3,25) returns 0 in real maincalls",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("BatchTransferStub", &batch_transfer_contract())],
        steps: {
            let mut steps = dep_drain("BatchTransferStub");
            steps.push(mc_call("BatchTransferStub", MAIN_PASSWORD, r#"
var r = BatchTransferStub.verify_split(100 as u64, 4 as u64, 25 as u64)
assert r == (1 as u32)
return 0"#, "verify_split(100,4,25) == 1 in a real tx"));
            steps.push(mc_mint("Mint valid split"));
            steps.push(mc_ok("valid split tx succeeded"));
            steps.push(mc_call("BatchTransferStub", MAIN_PASSWORD, r#"
var r = BatchTransferStub.verify_split(100 as u64, 3 as u64, 25 as u64)
assert r == (0 as u32)
return 0"#, "verify_split(100,3,25) == 0 in a real tx"));
            steps.push(mc_mint("Mint invalid split"));
            steps.push(mc_ok("invalid split tx succeeded with return 0"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VST.2",
            "VestingSchedule real vest to completion",
            "configure(6000, cliff 2, dur 4) on-chain; vested == 6000 once the schedule fully elapsed",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("VestingSchedule", &vesting_contract())],
        steps: {
            let mut steps = dep_drain("VestingSchedule");
            steps.push(mc_call("VestingSchedule", MAIN_PASSWORD, r#"
VestingSchedule.configure(6000 as u64, 2 as u64, 4 as u64)
return 0"#, "configure(6000, cliff 2, dur 4) on-chain"));
            steps.push(mc_mint("Mint configure"));
            advance_blocks(&mut steps, 5, 1, 8);
            steps.push(mc_read("VestingSchedule", "vested", GENESIS_ADDR_PARAM, "vested after full schedule"));
            steps.push(mc_eq("6000", "vested == 6000"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PERP.2",
            "PerpPosition real open and liquidation price",
            "open(300,100,50) then open(400,100,60) on-chain; liquidation_price follows the overwrite to 60-4=56",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("PerpPosition", &perp_position_contract())],
        steps: {
            let mut steps = dep_drain("PerpPosition");
            steps.push(mc_call("PerpPosition", MAIN_PASSWORD, r#"
PerpPosition.open(300 as u64, 100 as u64, 50 as u64)
return 0"#, "open(margin 300, size 100, entry 50) on-chain"));
            steps.push(mc_mint("Mint open #1"));
            steps.push(mc_read("PerpPosition", "liquidation_price", GENESIS_ADDR_PARAM, "liq price after open #1"));
            steps.push(mc_eq("47", "liq price == 50 - 300/100 = 47"));
            steps.push(mc_call("PerpPosition", MAIN_PASSWORD, r#"
PerpPosition.open(400 as u64, 100 as u64, 60 as u64)
return 0"#, "open(margin 400, size 100, entry 60) overwrites on-chain"));
            steps.push(mc_mint("Mint open #2"));
            steps.push(mc_read("PerpPosition", "liquidation_price", GENESIS_ADDR_PARAM, "liq price after overwrite"));
            steps.push(mc_eq("56", "liq price == 60 - 400/100 = 56"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OPT.2",
            "VanillaOption real intrinsic calls",
            "intrinsic(100,80,call)=20, intrinsic(80,100,put)=20, intrinsic(50,80,call)=0 in real maincalls",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("VanillaOption", &options_contract())],
        steps: {
            let mut steps = dep_drain("VanillaOption");
            steps.push(mc_call("VanillaOption", MAIN_PASSWORD, r#"
var v = VanillaOption.intrinsic(100 as u64, 80 as u64, 1 as u32)
assert v == (20 as u64)
return 0"#, "ITM call intrinsic == 20 in a real tx"));
            steps.push(mc_mint("Mint ITM call"));
            steps.push(mc_ok("ITM call tx succeeded"));
            steps.push(mc_call("VanillaOption", MAIN_PASSWORD, r#"
var v = VanillaOption.intrinsic(80 as u64, 100 as u64, 0 as u32)
assert v == (20 as u64)
return 0"#, "ITM put intrinsic == 20 in a real tx"));
            steps.push(mc_mint("Mint ITM put"));
            steps.push(mc_ok("ITM put tx succeeded"));
            steps.push(mc_call("VanillaOption", MAIN_PASSWORD, r#"
var v = VanillaOption.intrinsic(50 as u64, 80 as u64, 1 as u32)
assert v == (0 as u64)
return 0"#, "OTM call intrinsic == 0 in a real tx"));
            steps.push(mc_mint("Mint OTM call"));
            steps.push(mc_ok("OTM call tx succeeded"));
            steps
        },
    }));
}
