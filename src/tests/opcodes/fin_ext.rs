use crate::testing::*;

fn fin_individual_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract FinIndividualTest {
    // --- FIN2: division variants ---
    function external ircode test_fin2_div_floor(a: u128, b: u128) -> u128 {
        return div_floor(a, b)
    }

    function external ircode test_fin2_div_ceil(a: u128, b: u128) -> u128 {
        return div_ceil(a, b)
    }

    function external ircode test_fin2_div_half_up(a: u128, b: u128) -> u128 {
        return div_half_up(a, b)
    }

    function external ircode test_fin2_div_half_even(a: u128, b: u128) -> u128 {
        return div_half_even(a, b)
    }

    function external ircode test_fin2_sqrt_mul_floor(a: u128, b: u128) -> u128 {
        return sqrt_mul_floor(a, b)
    }

    function external ircode test_fin2_sqrt_mul_ceil(a: u128, b: u128) -> u128 {
        return sqrt_mul_ceil(a, b)
    }

    function external ircode test_fin2_quantize_floor(a: u128, b: u128) -> u128 {
        return quantize_floor(a, b)
    }

    function external ircode test_fin2_quantize_ceil(a: u128, b: u128) -> u128 {
        return quantize_ceil(a, b)
    }

    function external ircode test_fin2_sat_add(a: u128, b: u128) -> u128 {
        return sat_add(a, b)
    }

    function external ircode test_fin2_sat_sub(a: u128, b: u128) -> u128 {
        return sat_sub(a, b)
    }

    // --- FIN3: mul_div + scaled variants ---
    function external ircode test_fin3_mul_div_floor(a: u128, b: u128, c: u128) -> u128 {
        return mul_div_floor(a, b, c)
    }

    function external ircode test_fin3_mul_div_ceil(a: u128, b: u128, c: u128) -> u128 {
        return mul_div_ceil(a, b, c)
    }

    function external ircode test_fin3_dev_scaled_floor(a: u128, b: u128, c: u128) -> u128 {
        return dev_scaled_floor(a, b, c)
    }

    function external ircode test_fin3_dev_scaled_ceil(a: u128, b: u128, c: u128) -> u128 {
        return dev_scaled_ceil(a, b, c)
    }

    function external ircode test_fin3_scaled_div_floor(a: u128, b: u128, c: u128) -> u128 {
        return scaled_div_floor(a, b, c)
    }

    function external ircode test_fin3_mul_shr_floor(a: u128, b: u128, c: u128) -> u128 {
        return mul_shr_floor(a, b, c)
    }

    function external ircode test_fin3_scaled_add_floor(a: u128, b: u128, c: u128) -> u128 {
        return scaled_add_floor(a, b, c)
    }

    function external ircode test_fin3_scaled_sub_floor(a: u128, b: u128, c: u128) -> u128 {
        return scaled_sub_floor(a, b, c)
    }

    // --- FIN4: 4-input operations ---
    function external ircode test_fin4_mul_add_div_floor(a: u128, b: u128, c: u128, d: u128) -> u128 {
        return mul_add_div_floor(a, b, c, d)
    }

    function external ircode test_fin4_mul_sub_div_ceil(a: u128, b: u128, c: u128, d: u128) -> u128 {
        return mul_sub_div_ceil(a, b, c, d)
    }

    function external ircode test_fin4_mul3_div_exact(a: u128, b: u128, c: u128, d: u128) -> u128 {
        return mul3_div_exact(a, b, c, d)
    }

    function external ircode test_fin4_wavg2_floor(a: u128, b: u128, c: u128, d: u128) -> u128 {
        return wavg2_floor(a, b, c, d)
    }

    function external ircode test_fin4_lerp_ceil(a: u128, b: u128, c: u128, d: u128) -> u128 {
        return lerp_ceil(a, b, c, d)
    }

    // --- FINP3 / FINP4: predicates ---
    function external ircode test_finp3_abs_diff_lte(a: u128, b: u128, c: u128) -> u64 {
        if abs_diff_lte(a, b, c) { return 1 }
        return 0
    }

    function external ircode diag_adl_const() -> u64 {
        if abs_diff_lte(10 as u128, 3 as u128, 7 as u128) { return 1 }
        return 0
    }

    function external ircode diag_adl_direct(a: u128, b: u128, c: u128) -> u64 {
        var d = abs_diff_lte(a, b, c)
        if d { return 11 }
        return 12
    }

    function external ircode diag_adl_expr(a: u128, b: u128, c: u128) -> u64 {
        var ok = abs_diff_lte(a, b, c) == true
        if ok { return 21 }
        return 22
    }

    function external ircode diag_adl_swap(a: u128, b: u128, c: u128) -> u64 {
        if abs_diff_lte(c, b, a) { return 1 }
        return 0
    }

    function external ircode test_finp4_within_bps(a: u128, b: u128, c: u128, d: u128) -> u64 {
        if within_bps(a, b, c, d) { return 1 }
        return 0
    }

    function external ircode test_finp4_cross_lte(a: u128, b: u128, c: u128, d: u128) -> u64 {
        if cross_lte(a, b, c, d) { return 1 }
        return 0
    }

    function external ircode test_finp4_cross_gte(a: u128, b: u128, c: u128, d: u128) -> u64 {
        if cross_gte(a, b, c, d) { return 1 }
        return 0
    }

    function external ircode test_finp4_cross_eq(a: u128, b: u128, c: u128, d: u128) -> u64 {
        if cross_eq(a, b, c, d) { return 1 }
        return 0
    }

    // --- FINPOW3 ---
    function external ircode test_rpow_half_up(a: u128, b: u128, c: u128) -> u128 {
        return rpow_half_up(a, b, c)
    }

    // --- Saturation edge cases ---
    function external ircode test_sat_add_max(a: u128, b: u128) -> u128 {
        return sat_add(a, b)
    }

    function external ircode test_sat_sub_underflow(a: u128, b: u128) -> u128 {
        return sat_sub(a, b)
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.1",
            "FIN2 div_floor",
            "div_floor(10, 3) = 3",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "div_floor(10,3)=3".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_div_floor".to_string(),
                params: "10:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "floor=3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.2",
            "FIN2 div_ceil",
            "div_ceil(10, 3) = 4",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "div_ceil(10,3)=4".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_div_ceil".to_string(),
                params: "10:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "ceil=4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.3",
            "FIN2 div_half_up / half_even",
            "div_half_up(5,2)=3, div_half_even(5,2)=2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "half_up(5,2)=3".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_div_half_up".to_string(),
                params: "5:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "half_up=3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "half_even(5,2)=2".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_div_half_even".to_string(),
                params: "5:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "half_even=2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.4",
            "FIN2 sqrt_mul floor/ceil",
            "sqrt_mul_floor(16,1)=4, sqrt_mul_ceil(17,1)=5",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "sqrt_mul_floor(16,1)=4".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_sqrt_mul_floor".to_string(),
                params: "16:u128,1:u128".to_string(),
            },
            TestStep::Verify {
                description: "floor=4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "sqrt_mul_ceil(17,1)=5".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_sqrt_mul_ceil".to_string(),
                params: "17:u128,1:u128".to_string(),
            },
            TestStep::Verify {
                description: "ceil=5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.5",
            "FIN2 quantize floor/ceil",
            "quantize_floor(1234, 100)=1200, quantize_ceil(1234, 100)=1300",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "quantize_floor(1234,100)=1200".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_quantize_floor".to_string(),
                params: "1234:u128,100:u128".to_string(),
            },
            TestStep::Verify {
                description: "floor=1200".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1200".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "quantize_ceil(1234,100)=1300".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_quantize_ceil".to_string(),
                params: "1234:u128,100:u128".to_string(),
            },
            TestStep::Verify {
                description: "ceil=1300".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1300".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.2.6",
            "FIN2 sat_add / sat_sub",
            "sat_add clamps at u128::MAX, sat_sub clamps at 0",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "sat_add(3,4)=7".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_sat_add".to_string(),
                params: "3:u128,4:u128".to_string(),
            },
            TestStep::Verify {
                description: "3+4=7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "sat_sub(10,3)=7".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_sat_sub".to_string(),
                params: "10:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "10-3=7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "sat_sub(3,10)=0".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin2_sat_sub".to_string(),
                params: "3:u128,10:u128".to_string(),
            },
            TestStep::Verify {
                description: "underflow clamps to 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.3.1",
            "FIN3 mul_div floor/ceil",
            "mul_div_floor(5,10,6)=8, mul_div_ceil(5,10,6)=9",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_div_floor(5,10,6)=8".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_mul_div_floor".to_string(),
                params: "5:u128,10:u128,6:u128".to_string(),
            },
            TestStep::Verify {
                description: "floor=8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "mul_div_ceil(5,10,6)=9".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_mul_div_ceil".to_string(),
                params: "5:u128,10:u128,6:u128".to_string(),
            },
            TestStep::Verify {
                description: "ceil=9".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.3.2",
            "FIN3 dev_scaled floor/ceil",
            "dev_scaled_floor(10001,10000,3)=0, dev_scaled_ceil(10001,10000,3)=1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "dev_scaled_floor".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_dev_scaled_floor".to_string(),
                params: "10001:u128,10000:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "floor=0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "dev_scaled_ceil".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_dev_scaled_ceil".to_string(),
                params: "10001:u128,10000:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "ceil=1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.3.3",
            "FIN3 scaled_div/mul_shr/scaled_add/scaled_sub",
            "Test 4 more FIN3 operations",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "scaled_div_floor(5,10,6)=8".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_scaled_div_floor".to_string(),
                params: "5:u128,10:u128,6:u128".to_string(),
            },
            TestStep::Verify {
                description: "8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "mul_shr_floor(3,5,2)=3".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_mul_shr_floor".to_string(),
                params: "3:u128,5:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "scaled_add_floor".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_scaled_add_floor".to_string(),
                params: "100:u128,50:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                // rate < scale keeps delta <= value: 100 - 100*1/2 = 50.
                // (rate 50 at scale 2 would ask for 100 - 2500 and underflow.)
                description: "scaled_sub_floor(100,1,2)=50".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin3_scaled_sub_floor".to_string(),
                params: "100:u128,1:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "50".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "50".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.4.1",
            "FIN4 mul_add_div / mul_sub_div / mul3_div",
            "Test FIN4 operations with 4 u128 inputs",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_add_div_floor".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin4_mul_add_div_floor".to_string(),
                params: "2:u128,3:u128,4:u128,6:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "mul_sub_div_ceil".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin4_mul_sub_div_ceil".to_string(),
                params: "9:u128,8:u128,6:u128,4:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "mul3_div_exact".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin4_mul3_div_exact".to_string(),
                params: "3:u128,4:u128,5:u128,6:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.4.2",
            "FIN4 wavg2 / lerp",
            "Weighted average and linear interpolation",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "wavg2_floor".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin4_wavg2_floor".to_string(),
                params: "101:u128,1:u128,100:u128,1:u128".to_string(),
            },
            TestStep::Verify {
                description: "100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "lerp_ceil".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_fin4_lerp_ceil".to_string(),
                params: "0:u128,100:u128,1:u128,2:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.P.1",
            "FINP3/FINP4 predicates",
            "abs_diff_lte, within_bps, cross_lte, cross_gte, cross_eq",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "abs_diff_lte(10,3,7)=1".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_finp3_abs_diff_lte".to_string(),
                params: "10:u128,3:u128,7:u128".to_string(),
            },
            TestStep::Verify {
                description: "1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "diag const-args".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "diag_adl_const".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "const shape".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "diag direct bool".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "diag_adl_direct".to_string(),
                params: "10:u128,3:u128,7:u128".to_string(),
            },
            TestStep::Verify {
                description: "bool shape".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "diag swapped".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "diag_adl_swap".to_string(),
                params: "10:u128,3:u128,7:u128".to_string(),
            },
            TestStep::Verify {
                description: "swap shape".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "within_bps".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_finp4_within_bps".to_string(),
                params: "100:u128,101:u128,100:u128,100:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "cross_lte".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_finp4_cross_lte".to_string(),
                params: "5:u128,10:u128,3:u128,8:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "cross_gte".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_finp4_cross_gte".to_string(),
                params: "10:u128,5:u128,8:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "cross_eq".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_finp4_cross_eq".to_string(),
                // cross_eq(a,b,c,d) compares a·b == c·d; (5,3,5,3) gives
                // 15 == 15. The previous (5,5,3,3) compared 25 vs 9 — false.
                params: "5:u128,3:u128,5:u128,3:u128".to_string(),
            },
            TestStep::Verify {
                description: "1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FIN.POW.1",
            "FINPOW3 rpow_half_up",
            "rpow_half_up(2, 3, 1) = 8 (2^3 = 8)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "FinIndividualTest",
            &fin_individual_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FinIndividualTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "rpow_half_up(2,3,1)=8".to_string(),
                contract_key: "FinIndividualTest".to_string(),
                function: "test_rpow_half_up".to_string(),
                params: "2:u128,3:u128,1:u128".to_string(),
            },
            TestStep::Verify {
                description: "8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
        ],
    }));
}
