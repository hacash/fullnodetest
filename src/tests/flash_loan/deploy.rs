use crate::testing::*;

fn minimal_test_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract MinimalTest {
    function external borrow(amount: u64) -> u32 {
        var __sv_1_k = "borrower"
        var __sv_1_v = tx_main_addr() as bytes
        var __sv_1_old = storage_load(__sv_1_k)
        if __sv_1_old is nil {
            storage_new(__sv_1_k, __sv_1_v, 100)
        } else {
            storage_edit(__sv_1_k, __sv_1_v)
        }
        var __sv_2_k = "amount"
        var __sv_2_v = amount as bytes
        var __sv_2_old = storage_load(__sv_2_k)
        if __sv_2_old is nil {
            storage_new(__sv_2_k, __sv_2_v, 100)
        } else {
            storage_edit(__sv_2_k, __sv_2_v)
        }
        return 0
    }

    function external ircode get_amount() -> u64 {
        var v = storage_load("amount")
        if v is nil {
            return 0
        }
        return v as u64
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FL.1",
            "FlashLoan contract deployment",
            "Deploy FlashLoan with PayableHAC/PermitHAC hooks, 0.09% fee",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("FlashLoan", &flash_loan_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoan".to_string(),
                description: "Deploy FlashLoan contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query fee numerator".to_string(),
                contract_key: "FlashLoan".to_string(),
                function: "fee_num".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify fee_num = 9".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query fee denominator".to_string(),
                contract_key: "FlashLoan".to_string(),
                function: "fee_den".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify fee_den = 10000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FL.2",
            "FlashLoan fresh check_repaid",
            "Freshly deployed contract should report not repaid (1)",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FlashLoan", &flash_loan_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoan".to_string(),
                description: "Deploy FlashLoan".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check repaid on fresh contract".to_string(),
                contract_key: "FlashLoan".to_string(),
                function: "check_repaid".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Should return 1 (not repaid)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FL.8",
            "Minimal contract borrow call",
            "Test minimal contract without abstract hooks",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "MinimalTest",
            &minimal_test_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "MinimalTest".to_string(),
                description: "Deploy minimal test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call borrow on minimal contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                lib_bindings: vec![("Lib".to_string(), "MinimalTest".to_string())],
                fit_body: r#"
Lib.borrow(100000000 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint borrow tx".to_string(),
            },
            TestStep::Verify {
                description: "Verify borrow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Check stored amount".to_string(),
                contract_key: "MinimalTest".to_string(),
                function: "get_amount".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Amount should be 100000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100000000".to_string(),
                },
            },
        ],
    }));
}
