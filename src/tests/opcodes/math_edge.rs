use crate::testing::*;

const CONTRACT: &str = "MathEdgeTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &math_edge_contract())]
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: format!("Deploy {}", CONTRACT),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
    ]
}

fn returns_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
    expected: &str,
) {
    let mut steps = deploy_steps();
    steps.push(TestStep::SandboxCall {
        description: format!("Call {}({})", function, params),
        contract_key: CONTRACT.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("Verify {} returned {}", function, expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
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

fn reverts_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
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
                description: format!("Call {}({})", function, params),
                contract_key: CONTRACT.to_string(),
                function: function.to_string(),
                params: params.to_string(),
            },
            TestStep::Verify {
                description: format!("Verify {} reverts with the pinned fault", function),
                assertion: Assertion::TxFailure {
                    error_contains: Some(error_contains.to_string()),
                },
            },
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    returns_case(
        registry,
        "1.21.1",
        "MathEdge: add_mod basic",
        "(10 + 7) % 12 = 5 with the result in the first operand's width",
        "add_mod_ok",
        "",
        "5",
    );
    returns_case(
        registry,
        "1.21.2",
        "MathEdge: add_mod wraps at the modulus without overflow",
        "u64::MAX inputs reduce via the modulus before adding",
        "add_mod_wrap",
        "",
        "0",
    );
    returns_case(
        registry,
        "1.21.3",
        "MathEdge: mul_mod basic",
        "(7 * 8) % 6 = 2",
        "mul_mod_ok",
        "",
        "2",
    );
    returns_case(
        registry,
        "1.21.4",
        "MathEdge: mul_mod across the u64 product boundary",
        "(2^32 * 2^32) % 1000 = 616 through the u128 intermediate",
        "mul_mod_big",
        "",
        "616",
    );
    returns_case(
        registry,
        "1.21.5",
        "MathEdge: mul_add basic",
        "(6 * 7) + 5 = 47",
        "mul_add_ok",
        "",
        "47",
    );
    returns_case(
        registry,
        "1.21.6",
        "MathEdge: mul_sub basic",
        "(6 * 7) - 5 = 37",
        "mul_sub_ok",
        "",
        "37",
    );
    returns_case(
        registry,
        "1.21.7",
        "MathEdge: div_up rounds up but not on exact division",
        "10/3 ceil = 4 while 9/3 stays 3",
        "div_up_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.21.8",
        "MathEdge: div_exact_op exact division",
        "10/2 = 5 with no remainder",
        "div_exact_ok",
        "",
        "5",
    );
    returns_case(
        registry,
        "1.21.9",
        "MathEdge: max and min with equal operands",
        "max/min boundaries including the equal-value case",
        "max_min_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.21.10",
        "MathEdge: max compares across widths",
        "max(u8 5, u64 7) compares numerically and returns u64 7",
        "max_cross_width",
        "",
        "7",
    );
    returns_case(
        registry,
        "1.21.11",
        "MathEdge: clamp mid, below, above and both edges",
        "clamp keeps in-range values and pins to lo/hi",
        "clamp_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.21.12",
        "MathEdge: abs_diff is symmetric",
        "abs_diff(3,10) == abs_diff(10,3) == 7 and u8 spans to 255",
        "abs_diff_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.21.13",
        "MathEdge: increase with immediate first",
        "increase(imm, value) = value + imm",
        "increase_ok",
        "",
        "8",
    );
    returns_case(
        registry,
        "1.21.14",
        "MathEdge: decrease with immediate first",
        "decrease(imm, value) = value - imm",
        "decrease_ok",
        "",
        "2",
    );
    returns_case(
        registry,
        "1.21.15",
        "MathEdge: zero exponent returns one",
        "0^0 and 5^0 both produce 1",
        "pow_zero_ok",
        "",
        "1",
    );

    reverts_case(
        registry,
        "1.21.16",
        "MathEdge: add_mod zero modulus faults",
        "The modulus must be non-zero",
        "add_mod_zero_mod",
        "1:u64,2:u64,0:u64",
        "arithmetic add_mod check failed with U64(1), U64(2) and U64(0)",
    );
    reverts_case(
        registry,
        "1.21.17",
        "MathEdge: mul_add result past the first operand's width",
        "2^63 * 4 fits u128 but cannot cast back to u64",
        "mul_add_wide",
        "9223372036854775808:u64,4:u64,0:u64",
        "arithmetic mul_add check failed with U64(9223372036854775808), U64(4) and U64(0)",
    );
    reverts_case(
        registry,
        "1.21.18",
        "MathEdge: mul_sub underflow faults",
        "6 - 10 goes negative with no unsigned floor",
        "mul_sub_underflow",
        "2:u64,3:u64,10:u64",
        "arithmetic mul_sub check failed with U64(2), U64(3) and U64(10)",
    );
    reverts_case(
        registry,
        "1.21.19",
        "MathEdge: div_up by zero faults",
        "Ceiling division by zero is rejected",
        "div_up_zero",
        "10:u64,0:u64",
        "arithmetic div_up check failed with U64(10) and U64(0)",
    );
    reverts_case(
        registry,
        "1.21.20",
        "MathEdge: div_exact_op rejects a remainder",
        "10/3 is not exact and pins the op-name message",
        "div_exact_rem",
        "10:u64,3:u64",
        "arithmetic div_exact_op check failed with U64(10) and U64(3)",
    );
    reverts_case(
        registry,
        "1.21.21",
        "MathEdge: clamp with lo > hi faults",
        "An inverted clamp window is a caller error",
        "clamp_inverted",
        "5:u64,10:u64,1:u64",
        "arithmetic clamp check failed with U64(5), U64(10) and U64(1)",
    );
    reverts_case(
        registry,
        "1.21.22",
        "MathEdge: increase overflows u64::MAX",
        "In-place add on the max u64 pins the bare-integer message",
        "increase_u64max",
        "18446744073709551615:u64",
        "checked_add failed for 18446744073709551615 and 1",
    );
    reverts_case(
        registry,
        "1.21.23",
        "MathEdge: increase keeps the u8 operand width",
        "250 + 10 overflows the u8 slot",
        "increase_u8ovf",
        "250:u8",
        "checked_add failed for 250 and 10",
    );
}
