use crate::testing::*;

const CONTRACT: &str = "FinMathTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &fin_math_contract())]
}

fn success_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
) {
    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: format!("Deploy {}", CONTRACT),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
        TestStep::SandboxCall {
            description: description.to_string(),
            contract_key: CONTRACT.to_string(),
            function: function.to_string(),
            params: String::new(),
        },
    ];
    steps.push(TestStep::Verify {
        description: format!("{} returned 1 (all pinned values held)", function),
        assertion: Assertion::ReturnEquals {
            expected: "1".to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contract(),
        steps,
    }));
}

fn revert_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    error_contains: &str,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: contract(),
        steps: vec![
            TestStep::DeployContract {
                contract_name: CONTRACT.to_string(),
                description: format!("Deploy {}", CONTRACT),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: description.to_string(),
                contract_key: CONTRACT.to_string(),
                function: function.to_string(),
                params: String::new(),
            },
            TestStep::Verify {
                description: format!("{} reverts with the pinned arithmetic fault", function),
                assertion: Assertion::TxFailure {
                    error_contains: Some(error_contains.to_string()),
                },
            },
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    success_case(
        registry,
        "1.14.1",
        "FIN2 division round policies",
        "div_exact / div_floor / div_ceil / div_half_up / div_half_even each pin a hand-computed quotient",
        "fin2_div_policies",
    );
    success_case(
        registry,
        "1.14.2",
        "FIN2 division boundaries",
        "u128 max over divisor 1 and the half-up / half-even tie thresholds at small divisors",
        "fin2_div_boundaries",
    );
    success_case(
        registry,
        "1.14.3",
        "FIN2 sqrt_mul floor and ceil",
        "sqrt_mul folds the 256-bit product first; u128max * u128max is a perfect square of u128max",
        "fin2_sqrt_mul",
    );
    success_case(
        registry,
        "1.14.4",
        "FIN2 quantize floor and ceil",
        "quantize rounds to a step multiple; u128max is an exact multiple of 3 but not of 7",
        "fin2_quantize",
    );
    success_case(
        registry,
        "1.14.5",
        "FIN2 saturating add and sub",
        "sat_add / sat_sub clamp at the width of the first operand (u8 and u128)",
        "fin2_sat",
    );
    revert_case(
        registry,
        "1.14.6",
        "FIN2 div_floor rejects a zero divisor",
        "div_floor with divisor 0 reverts with the pinned arithmetic fault",
        "fin2_err_div_zero",
        "Arithmetic(521): arithmetic div_floor check failed with U128(7) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.7",
        "FIN2 div_exact rejects a remainder",
        "div_exact reverts when the division is not exact",
        "fin2_err_div_exact_remainder",
        "Arithmetic(521): arithmetic div_exact check failed with U128(10) and U128(3)",
    );
    revert_case(
        registry,
        "1.14.8",
        "FIN2 quantize rejects a zero step",
        "quantize_floor with step 0 reverts instead of dividing by zero",
        "fin2_err_quantize_zero_step",
        "Arithmetic(521): arithmetic quantize_floor check failed with U128(17) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.9",
        "FIN2 quantize_ceil overflows the u8 result width",
        "quantize_ceil(253, 7) rounds to 259 which no longer fits the u8 first operand",
        "fin2_err_quantize_ceil_width",
        "Arithmetic(521): arithmetic quantize_ceil check failed with U8(253) and U8(7)",
    );

    success_case(
        registry,
        "1.14.11",
        "FIN3 mul_div round policies",
        "mul_div_exact / floor / ceil / half_up / half_even each pin a hand-computed quotient of the 256-bit product",
        "fin3_mul_div_policies",
    );
    success_case(
        registry,
        "1.14.12",
        "FIN3 mul_div wide product",
        "u128max * u128max / u128max divides exactly to u128max",
        "fin3_mul_div_wide",
    );
    success_case(
        registry,
        "1.14.13",
        "FIN3 scaled_div round policies",
        "scaled_div shares the mul_div kernel under its own name",
        "fin3_scaled_div",
    );
    success_case(
        registry,
        "1.14.14",
        "FIN3 dev_scaled round policies",
        "dev_scaled divides |x-ref|*scale by ref; zero quotients round down at the tie",
        "fin3_dev_scaled",
    );
    success_case(
        registry,
        "1.14.15",
        "FIN3 mul_shr floor and ceil",
        "mul_shr shifts the 256-bit product; ceil bumps once on dropped bits; shift 256 saturates",
        "fin3_mul_shr",
    );
    success_case(
        registry,
        "1.14.16",
        "FIN3 scaled_add and scaled_sub",
        "scaled add/sub apply the rounded x*rate/scale delta to x",
        "fin3_scaled_add_sub",
    );
    success_case(
        registry,
        "1.14.17",
        "FIN3 denominator add and sub",
        "mul_div_den_add divides by z+y and mul_div_den_sub by z-y",
        "fin3_den_add_sub",
    );
    success_case(
        registry,
        "1.14.18",
        "FIN3 u64_mad",
        "u64_mad computes base + index*stride in 256-bit arithmetic",
        "fin3_u64_mad",
    );
    revert_case(
        registry,
        "1.14.19",
        "FIN3 mul_div rejects a zero divisor",
        "mul_div_floor with divisor 0 reverts",
        "fin3_err_mul_div_zero",
        "Arithmetic(521): arithmetic mul_div_floor check failed with U128(7), U128(7) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.20",
        "FIN3 mul_div_exact rejects a remainder",
        "mul_div_exact reverts when the wide product does not divide evenly",
        "fin3_err_mul_div_exact_remainder",
        "Arithmetic(521): arithmetic mul_div_exact check failed with U128(10), U128(3) and U128(4)",
    );
    revert_case(
        registry,
        "1.14.21",
        "FIN3 mul_div rejects a quotient beyond u128",
        "u128max * u128max / 2 needs more than 128 bits of quotient",
        "fin3_err_mul_div_quotient_wide",
        "Arithmetic(521): arithmetic mul_div_floor check failed with U128(340282366920938463463374607431768211455), U128(340282366920938463463374607431768211455) and U128(2)",
    );
    revert_case(
        registry,
        "1.14.22",
        "FIN3 dev_scaled rejects a zero reference",
        "dev_scaled with reference 0 reverts",
        "fin3_err_dev_scaled_zero_ref",
        "Arithmetic(521): arithmetic dev_scaled_floor check failed with U128(120), U128(0) and U128(100)",
    );
    revert_case(
        registry,
        "1.14.23",
        "FIN3 dev_scaled rejects a zero scale",
        "dev_scaled with scale 0 reverts",
        "fin3_err_dev_scaled_zero_scale",
        "Arithmetic(521): arithmetic dev_scaled_floor check failed with U128(120), U128(100) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.24",
        "FIN3 scaled_add overflows the u64 width",
        "u64max + u64max*2/1 exceeds the first operand's width",
        "fin3_err_scaled_add_width_overflow",
        "Arithmetic(521): arithmetic scaled_add_floor check failed with U64(18446744073709551615), U64(2) and U64(1)",
    );
    revert_case(
        registry,
        "1.14.25",
        "FIN3 scaled_sub rejects underflow",
        "scaled_sub reverts when the delta exceeds the value",
        "fin3_err_scaled_sub_underflow",
        "Arithmetic(521): arithmetic scaled_sub_floor check failed with U128(3), U128(10) and U128(1)",
    );
    revert_case(
        registry,
        "1.14.26",
        "FIN3 den_sub rejects a zero denominator",
        "mul_div_den_sub with z == y leaves an empty denominator",
        "fin3_err_den_sub_zero",
        "Arithmetic(521): arithmetic mul_div_den_sub_floor check failed with U128(10), U128(5) and U128(5)",
    );
    revert_case(
        registry,
        "1.14.27",
        "FIN3 den_sub rejects an inverted denominator",
        "mul_div_den_sub with y > z underflows the denominator",
        "fin3_err_den_sub_inverted",
        "Arithmetic(521): arithmetic mul_div_den_sub_floor check failed with U128(10), U128(8) and U128(5)",
    );
    revert_case(
        registry,
        "1.14.28",
        "FIN3 u64_mad rejects a product beyond u128",
        "u128max * 2 does not fit the 128-bit product window",
        "fin3_err_u64_mad_product_wide",
        "Arithmetic(521): arithmetic u64_mad check failed with U128(340282366920938463463374607431768211455), U128(340282366920938463463374607431768211455) and U128(2)",
    );
    revert_case(
        registry,
        "1.14.29",
        "FIN3 u64_mad overflows the u64 base width",
        "u64max + 1*1 exceeds the base operand's width",
        "fin3_err_u64_mad_sum_width",
        "Arithmetic(521): arithmetic u64_mad check failed with U64(18446744073709551615), U64(1) and U64(1)",
    );

    success_case(
        registry,
        "1.14.30",
        "FIN4 mul_add_div round policies",
        "(x*y+z)/w under exact / floor / ceil / half_up / half_even rounding",
        "fin4_mul_add_div_policies",
    );
    success_case(
        registry,
        "1.14.31",
        "FIN4 mul_sub_div round policies",
        "(x*y-z)/w under exact / floor / ceil rounding",
        "fin4_mul_sub_div_policies",
    );
    success_case(
        registry,
        "1.14.32",
        "FIN4 mul3_div round policies",
        "(x*y*z)/w under all five roundings plus the u128max wide product",
        "fin4_mul3_div_policies",
    );
    success_case(
        registry,
        "1.14.33",
        "FIN4 wavg2 weighted average",
        "wavg2 blends two values under their weights with all five roundings and the equal-values shortcut",
        "fin4_wavg2",
    );
    success_case(
        registry,
        "1.14.34",
        "FIN4 lerp",
        "lerp interpolates start/end at weight/base with all five roundings and both degenerate weights",
        "fin4_lerp",
    );
    revert_case(
        registry,
        "1.14.35",
        "FIN4 mul_add_div_exact rejects a remainder",
        "mul_add_div_exact reverts when (x*y+z)/w is not exact",
        "fin4_err_mul_add_div_remainder",
        "Arithmetic(521): arithmetic mul_add_div_exact check failed with U128(10), U128(10), U128(5) and U128(8)",
    );
    revert_case(
        registry,
        "1.14.36",
        "FIN4 mul_sub_div rejects underflow",
        "mul_sub_div reverts when z exceeds the wide product",
        "fin4_err_mul_sub_div_underflow",
        "Arithmetic(521): arithmetic mul_sub_div_floor check failed with U128(3), U128(3), U128(20) and U128(6)",
    );
    revert_case(
        registry,
        "1.14.37",
        "FIN4 mul3_div_exact rejects a remainder",
        "mul3_div_exact reverts on a non-exact triple product division",
        "fin4_err_mul3_div_remainder",
        "Arithmetic(521): arithmetic mul3_div_exact check failed with U128(1), U128(1), U128(1) and U128(2)",
    );
    revert_case(
        registry,
        "1.14.38",
        "FIN4 mul3_div rejects a product beyond 256 bits",
        "u128max cubed overflows the 256-bit product window",
        "fin4_err_mul3_div_wide",
        "Arithmetic(521): arithmetic mul3_div_floor check failed with U128(340282366920938463463374607431768211455), U128(340282366920938463463374607431768211455), U128(340282366920938463463374607431768211455) and U128(1)",
    );
    revert_case(
        registry,
        "1.14.39",
        "FIN4 wavg2 rejects zero total weight",
        "wavg2 with weights summing to zero has no defined blend",
        "fin4_err_wavg2_zero_weights",
        "Arithmetic(521): arithmetic wavg2_floor check failed with U128(100), U128(0), U128(200) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.40",
        "FIN4 lerp rejects a zero base",
        "lerp with base 0 reverts",
        "fin4_err_lerp_zero_base",
        "Arithmetic(521): arithmetic lerp_floor check failed with U128(100), U128(200), U128(1) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.41",
        "FIN4 lerp rejects weight above base",
        "lerp requires weight <= base",
        "fin4_err_lerp_weight_gt_base",
        "Arithmetic(521): arithmetic lerp_floor check failed with U128(100), U128(200), U128(3) and U128(2)",
    );

    success_case(
        registry,
        "1.14.42",
        "FINP3 abs_diff_lte",
        "the |x-y| <= tol predicate answers true at the boundary and false one past it",
        "finp_abs_diff_lte",
    );
    success_case(
        registry,
        "1.14.43",
        "FINP4 within_bps",
        "the bps tolerance predicate answers true at the exact boundary and false beyond it",
        "finp_within_bps",
    );
    success_case(
        registry,
        "1.14.44",
        "FINP4 cross multiply comparisons",
        "cross_lte / cross_gte / cross_eq compare 256-bit products x*y vs z*w",
        "finp_cross_mul",
    );
    revert_case(
        registry,
        "1.14.45",
        "within_bps rejects a zero reference",
        "within_bps with reference 0 reverts",
        "finp_err_within_bps_zero_ref",
        "Arithmetic(521): arithmetic within_bps check failed with U128(105), U128(0), U128(500) and U128(10000)",
    );
    revert_case(
        registry,
        "1.14.46",
        "within_bps rejects a zero scale",
        "within_bps with scale 0 reverts",
        "finp_err_within_bps_zero_scale",
        "Arithmetic(521): arithmetic within_bps check failed with U128(105), U128(100), U128(500) and U128(0)",
    );
    revert_case(
        registry,
        "1.14.47",
        "within_bps rejects tolerance above scale",
        "within_bps requires tolerance <= scale",
        "finp_err_within_bps_tolerance_gt_scale",
        "Arithmetic(521): arithmetic within_bps check failed with U128(105), U128(100), U128(20000) and U128(10000)",
    );

    success_case(
        registry,
        "1.14.48",
        "FINPOW3 rpow_half_up",
        "rpow computes x^n / base^(n-1) in base-scaled fixed point for n = 0, 1, 2, 3",
        "finp_rpow",
    );
    revert_case(
        registry,
        "1.14.49",
        "rpow rejects a zero base",
        "rpow_half_up with base 0 reverts",
        "finp_err_rpow_zero_base",
        "Arithmetic(521): arithmetic rpow_half_up check failed with U128(5), U128(2) and U128(0)",
    );
}
