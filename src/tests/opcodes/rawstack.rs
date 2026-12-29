use crate::testing::*;

const CONTRACT: &str = "StackRawTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &stack_raw_contract())]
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
        "1.15.1",
        "SQRT floors the integer square root",
        "raw bytecode SQRT pins 0, 1, 2, 4 and a non-square input across separate calls",
        "op_sqrt",
        "4:u128",
        "2",
    );
    returns_case(
        registry,
        "1.15.2",
        "SQRT at the u128 boundary",
        "isqrt(u128max) = u64max because (u64max)^2 is the largest square below 2^128",
        "op_sqrt",
        "340282366920938463463374607431768211455:u128",
        "18446744073709551615",
    );
    returns_case(
        registry,
        "1.15.3",
        "SQRTUP ceils the integer square root",
        "raw bytecode SQRTUP pins the ceiling on a non-square input (5 -> 3)",
        "op_sqrt_up",
        "5:u128",
        "3",
    );
    returns_case(
        registry,
        "1.15.4",
        "SQRTUP at the u128 boundary",
        "sqrt_up(u128max) = u64max + 1, asserted in-contract because the value itself cannot round-trip the u64 JSON return window",
        "sqrt_up_max_checked",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.15.5",
        "DUP duplicates the stack top",
        "raw DUP then SUB folds a - a to zero",
        "op_dup",
        "77:u64",
        "0",
    );
    returns_case(
        registry,
        "1.15.6",
        "DUPN 2 duplicates the top two items",
        "[a, b] -> [a, b, a, b]; the MUL MUL chain returns a*b*b = 12 for (3, 2)",
        "op_dupn",
        "3:u64,2:u64",
        "12",
    );
    returns_case(
        registry,
        "1.15.7",
        "POP discards the stack top",
        "raw POP drops b and returns a",
        "op_pop",
        "7:u64,8:u64",
        "7",
    );
    returns_case(
        registry,
        "1.15.8",
        "POPN discards exactly n items",
        "raw POPN 1 drops b and returns a",
        "op_popn",
        "7:u64,8:u64",
        "7",
    );
    returns_case(
        registry,
        "1.15.9",
        "SWAP exchanges the top two items",
        "[a, b] SWAP SUB = b - a = 7 for (3, 10); without the swap it would underflow",
        "op_swap",
        "3:u64,10:u64",
        "7",
    );
    returns_case(
        registry,
        "1.15.10",
        "REV 3 reverses the top three items",
        "[a, b, c] -> [c, b, a]; the MUL ADD chain returns c + b*a = 11 for (1, 2, 9), not the unreversed 19",
        "op_rev3",
        "1:u64,2:u64,9:u64",
        "11",
    );
    returns_case(
        registry,
        "1.15.11",
        "ROLL 2 pulls the third item to the top",
        "[a, b, c] -> [b, c, a]; SUB SUB = b - c + a = 4 for (3, 10, 9), where the unreversed order would underflow",
        "op_roll",
        "3:u64,10:u64,9:u64",
        "4",
    );
    returns_case(
        registry,
        "1.15.12",
        "ROLL0 rolls the top item to the top (a no-op)",
        "[a, b] ROLL0 SUB = a - b = 7 for (10, 3); a swapping ROLL0 would underflow instead",
        "op_roll0_noop",
        "10:u64,3:u64",
        "7",
    );
    returns_case(
        registry,
        "1.15.13",
        "UNPACK writes container items into locals",
        "a packed list [1, 2, 3] unpacked at slot 0 overwrites the locals; the ADD chain returns 6 regardless of the arguments",
        "op_unpack_sum3",
        "90:u64,90:u64,90:u64",
        "6",
    );

    returns_case(
        registry,
        "1.15.14",
        "XLG Eq mark compares a local against the stack rhs",
        "the raw XLG Eq mark folds local[0] == b through CHOOSE to 1",
        "op_xlg_eq",
        "7:u64,7:u64",
        "1",
    );
    returns_case(
        registry,
        "1.15.15",
        "XLG Eq mark answers 0 on inequality",
        "the raw XLG Eq mark folds local[0] == b through CHOOSE to 0",
        "op_xlg_eq",
        "7:u64,8:u64",
        "0",
    );
    returns_case(
        registry,
        "1.15.16",
        "XLG Lt mark compares a local against the stack rhs",
        "local[0] < b holds for (3, 10) so the raw XLG Lt mark yields 1",
        "op_xlg_lt",
        "3:u64,10:u64",
        "1",
    );
    returns_case(
        registry,
        "1.15.17",
        "XLG Lt mark answers 0 when the local is larger",
        "local[0] < b fails for (10, 3) so the raw XLG Lt mark yields 0",
        "op_xlg_lt",
        "10:u64,3:u64",
        "0",
    );
    returns_case(
        registry,
        "1.15.18",
        "XLG Ge mark answers 1 at the equal boundary",
        "local[0] >= b holds at (5, 5) so the raw XLG Ge mark yields 1",
        "op_xlg_ge",
        "5:u64,5:u64",
        "1",
    );

    returns_case(
        registry,
        "1.15.19",
        "INC adds an immediate in place",
        "raw INC 1 on the stack top: a + 1 = 41",
        "op_inc",
        "40:u64",
        "41",
    );
    returns_case(
        registry,
        "1.15.20",
        "DEC subtracts an immediate in place",
        "raw DEC 1 on the stack top: a - 1 = 39",
        "op_dec",
        "40:u64",
        "39",
    );
    reverts_case(
        registry,
        "1.15.21",
        "INC rejects a u8 overflow",
        "raw INC 1 on u8max fails the checked in-place add",
        "op_inc_u8",
        "255:u8",
        "Arithmetic(521): checked_add failed for 255 and 1",
    );
    reverts_case(
        registry,
        "1.15.22",
        "DEC rejects a u8 underflow",
        "raw DEC 1 at zero fails the checked in-place sub",
        "op_dec_u8",
        "0:u8",
        "Arithmetic(521): checked_sub failed for 0 and 1",
    );

    returns_case(
        registry,
        "1.15.23",
        "BURN consumes gas and continues",
        "raw BURN 10 burns a fixed amount and the return value survives",
        "op_burn",
        "5:u64",
        "5",
    );
    returns_case(
        registry,
        "1.15.24",
        "NOP does nothing",
        "raw NOP between pushes leaves the value intact",
        "op_nop",
        "9:u64",
        "9",
    );
}
