use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.57",
            "Calculation opcode coverage",
            "Test logic, comparison, bitwise, scalar arithmetic, and direct calculation helper opcodes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "CalculationOpcodeTest",
            &calculation_opcode_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CalculationOpcodeTest".to_string(),
                description: "Deploy calculation opcode test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint calculation opcode test contract deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_operator_calculations()".to_string(),
                contract_key: "CalculationOpcodeTest".to_string(),
                function: "test_operator_calculations".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify operator calculation assertions passed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call test_helper_calculations()".to_string(),
                contract_key: "CalculationOpcodeTest".to_string(),
                function: "test_helper_calculations".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify helper calculation assertions passed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call test_sqrt_floor()".to_string(),
                contract_key: "CalculationOpcodeTest".to_string(),
                function: "test_sqrt_floor".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify SQRT floor result".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call test_sqrt_up()".to_string(),
                contract_key: "CalculationOpcodeTest".to_string(),
                function: "test_sqrt_up".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify SQRTUP ceil result".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));
}
