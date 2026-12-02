use crate::testing::*;

const SELLER_ADDRESS: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const BUYER_ADDRESS: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";

const ESCROW_ZHU: u64 = 50_000_000;

const REFUND_ZHU: u64 = 30_000_000;

fn push_filler_block(steps: &mut Vec<TestStep>, zhu: u64) {
    steps.push(TestStep::SubmitTransaction {
        description: format!("Submit advance-height filler tx ({} zhu)", zhu),
        password: "123457".to_string(),
        fee: "2:244".to_string(),
        gas_max: 0,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            serde_json::json!({ "to": BUYER_ADDRESS, "zhu": zhu }),
        )],
    });
    steps.push(TestStep::MintBlock {
        description: "Mint advance-height block".to_string(),
    });
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ESC.1",
            "Escrow deployment",
            "Deploy escrow contract and verify zero escrows",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Escrow", &escrow_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Escrow".to_string(),
                description: "Deploy escrow".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query escrow count".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "escrow_count is 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ESC.2",
            "Escrow create, ship, release",
            "Buyer funds escrow 0.5 HAC, seller confirms shipment, buyer releases; state and balances verified at each step",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Escrow", &escrow_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Escrow".to_string(),
                description: "Deploy escrow contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Buyer creates escrow 0 and funds 0.5 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                fit_body: format!(
                    r#"
var esc = address_ptr(1)
var r = Escrow.create({}, 0 as u64, {} as u64)
assert r == (0 as u32)
transfer_hac_to(esc, zhu_to_hac({} as u64))
return 0
"#,
                    SELLER_ADDRESS, ESCROW_ZHU, ESCROW_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint escrow creation".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after escrow creation".to_string(),
            },
            TestStep::Verify {
                description: "Escrow creation succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query escrow count".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "escrow_count = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query escrow 0 status".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_status".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "escrow 0 status = 1 (Created)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query escrow 0 amount".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_amount".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "escrow 0 amount = 50000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: ESCROW_ZHU.to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query escrow 0 buyer".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_buyer".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "escrow 0 buyer is the creating account".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: BUYER_ADDRESS.to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query escrow 0 seller".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_seller".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "escrow 0 seller is the named account".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: SELLER_ADDRESS.to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Seller confirms shipment of escrow 0".to_string(),
                password: "123456".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                fit_body: r#"
var r = Escrow.confirm_shipment(0 as u64)
assert r == (0 as u32)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint shipment confirmation".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after shipment confirmation".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query escrow 0 status after shipping".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_status".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "escrow 0 status = 2 (Shipped)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Buyer releases escrow 0 and pays the seller".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                fit_body: format!(
                    r#"
var esc = address_ptr(1)
var seller = Escrow.get_escrow_seller(0 as u64)
var before = hac_to_zhu(buf_left_drop(12, balance_coin(seller)))
var r = Escrow.release(0 as u64)
assert r == (0 as u32)
transfer_hac_from_to(esc, seller, zhu_to_hac({} as u64))
var after = hac_to_zhu(buf_left_drop(12, balance_coin(seller)))
assert after - before == ({} as u64)
return 0
"#,
                    ESCROW_ZHU, ESCROW_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint escrow release".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after escrow release".to_string(),
            },
            TestStep::Verify {
                description: "Escrow release succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "Escrow 0 completed and contract fully drained".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                fit_body: r#"
var esc = {{Escrow}}
assert Escrow.get_escrow_status(0 as u64) == (3 as u64)
var held = hac_to_zhu(buf_left_drop(12, balance_coin(esc)))
assert held == (0 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint final state probe".to_string(),
            },
            TestStep::Verify {
                description: "Escrow 0 completed with zero balance".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ESC.3",
            "Escrow timeout refund",
            "Buyer funds a 0.3 HAC escrow with a 2-block timeout; after expiry the buyer refunds and the contract drains",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Escrow", &escrow_contract())],
        steps: {
            let mut steps = vec![
                TestStep::DeployContract {
                    contract_name: "Escrow".to_string(),
                    description: "Deploy escrow contract".to_string(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Mint deploy".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after deploy".to_string(),
                },

                TestStep::CallContractFitsh {
                    description: "Buyer creates escrow 0 (timeout 2) and funds 0.3 HAC".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: 128,
                    lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                    fit_body: format!(
                        r#"
var esc = address_ptr(1)
var r = Escrow.create({}, 2 as u64, {} as u64)
assert r == (0 as u32)
transfer_hac_to(esc, zhu_to_hac({} as u64))
return 0
"#,
                        SELLER_ADDRESS, REFUND_ZHU, REFUND_ZHU
                    ),
                },
                TestStep::MintBlock {
                    description: "Mint escrow creation".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after escrow creation".to_string(),
                },
                TestStep::Verify {
                    description: "Escrow creation succeeded".to_string(),
                    assertion: Assertion::TxSuccess,
                },
                TestStep::SandboxCall {
                    description: "Query escrow 0 status".to_string(),
                    contract_key: "Escrow".to_string(),
                    function: "get_escrow_status".to_string(),
                    params: "0:u64".to_string(),
                },
                TestStep::Verify {
                    description: "escrow 0 status = 1 (Created)".to_string(),
                    assertion: Assertion::ReturnEquals {
                        expected: "1".to_string(),
                    },
                },
            ];

            push_filler_block(&mut steps, 9_001);
            push_filler_block(&mut steps, 9_002);

            steps.push(TestStep::CallContractFitsh {
                description: "Buyer refunds the expired escrow 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("Escrow".to_string(), "Escrow".to_string())],
                fit_body: format!(
                    r#"
var esc = {{{{Escrow}}}}
var r = Escrow.refund(0 as u64)
assert r == (0 as u32)
assert Escrow.get_escrow_status(0 as u64) == (4 as u64)
transfer_hac_from(esc, zhu_to_hac({} as u64))
var held = hac_to_zhu(buf_left_drop(12, balance_coin(esc)))
assert held == (0 as u64)
return 0
"#,
                    REFUND_ZHU
                ),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint refund transaction".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after refund".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Refund tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(TestStep::SandboxCall {
                description: "Query escrow 0 status after refund".to_string(),
                contract_key: "Escrow".to_string(),
                function: "get_escrow_status".to_string(),
                params: "0:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "escrow 0 status = 4 (Refunded)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            });
            steps
        },
    }));
}
