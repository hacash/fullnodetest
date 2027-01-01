use crate::testing::*;

fn arithmetic_ext_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ArithmeticExtTest {
    // --- DIVUP: ceiling division ---
    function external ircode test_div_up(a: u64, b: u64) -> u64 {
        return div_up(a, b)
    }

    // --- DIVEXACT: exact division (fails if not exact) ---
    function external ircode test_div_exact_ok(a: u64, b: u64) -> u64 {
        return div_exact_op(a, b)
    }

    function external ircode test_div_exact_fail(a: u64, b: u64) -> u64 {
        return div_exact_op(a, b)
    }

    // --- ADDMOD: (a + b) % c ---
    function external ircode test_add_mod(a: u64, b: u64, c: u64) -> u64 {
        return add_mod(a, b, c)
    }

    // --- MULMOD: (a * b) % c ---
    function external ircode test_mul_mod(a: u64, b: u64, c: u64) -> u64 {
        return mul_mod(a, b, c)
    }

    // --- MULDIV: floor((a * b) / c) ---
    function external ircode test_mul_div(a: u64, b: u64, c: u64) -> u64 {
        return mul_div(a, b, c)
    }

    // --- MULDIVUP: ceil((a * b) / c) ---
    function external ircode test_mul_div_up(a: u64, b: u64, c: u64) -> u64 {
        return mul_div_up(a, b, c)
    }

    // --- MULADD: (a * b) + c ---
    function external ircode test_mul_add(a: u64, b: u64, c: u64) -> u64 {
        return mul_add(a, b, c)
    }

    // --- MULSUB: (a * b) - c ---
    function external ircode test_mul_sub(a: u64, b: u64, c: u64) -> u64 {
        return mul_sub(a, b, c)
    }

    // --- CLAMP: clamp(x, lo, hi) ---
    function external ircode test_clamp(x: u64, lo: u64, hi: u64) -> u64 {
        return clamp(x, lo, hi)
    }

    // --- ABSDIFF: |a - b| ---
    function external ircode test_abs_diff(a: u64, b: u64) -> u64 {
        return abs_diff(a, b)
    }

    // --- MAX: max(a, b) ---
    function external ircode test_max(a: u64, b: u64) -> u64 {
        return max(a, b)
    }

    // --- MIN: min(a, b) ---
    function external ircode test_min(a: u64, b: u64) -> u64 {
        return min(a, b)
    }

    // --- INCREASE: v += 1 ---
    function external ircode test_increase(x: u64) -> u64 {
        return x + 1
    }

    // --- DECREASE: v -= 1 ---
    function external ircode test_decrease(x: u64) -> u64 {
        return x - 1
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.1",
            "DIVUP ceiling division",
            "div_up(7, 3) = 3, div_up(9, 3) = 3",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "div_up(7,3)=3".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_div_up".to_string(),
                params: "7:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Ceil division: 7/3 = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "div_up(9,3)=3".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_div_up".to_string(),
                params: "9:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Exact division: 9/3 = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "div_up(0,5)=0".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_div_up".to_string(),
                params: "0:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Zero: 0/5 = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.2",
            "DIVEXACT exact division",
            "div_exact_op(6, 3) = 2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "div_exact(6,3)=2".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_div_exact_ok".to_string(),
                params: "6:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Exact division: 6/3 = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.3",
            "DIVEXACT non-exact fails",
            "div_exact_op(7, 3) must fail",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "div_exact(7,3) fails".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_div_exact_fail".to_string(),
                params: "7:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Non-exact division rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("Arithmetic(521): arithmetic div_exact_op check failed with U64(7) and U64(3)".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.4",
            "ADDMOD add-modulo",
            "add_mod(7, 3, 5) = 0, add_mod(7, 4, 5) = 1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "add_mod(7,3,5)=0".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_add_mod".to_string(),
                params: "7:u64,3:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "(7+3)%5 = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "add_mod(7,4,5)=1".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_add_mod".to_string(),
                params: "7:u64,4:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "(7+4)%5 = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.5",
            "MULMOD multiply-modulo",
            "mul_mod(7, 3, 5) = 1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_mod(7,3,5)=1".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_mul_mod".to_string(),
                params: "7:u64,3:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "(7*3)%5 = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.6",
            "MULDIV mul-then-div floor",
            "mul_div(7, 3, 2) = 10",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_div(7,3,2)=10".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_mul_div".to_string(),
                params: "7:u64,3:u64,2:u64".to_string(),
            },
            TestStep::Verify {
                description: "floor((7*3)/2) = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.7",
            "MULDIVUP mul-then-div ceil",
            "mul_div_up(7, 3, 2) = 11",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_div_up(7,3,2)=11".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_mul_div_up".to_string(),
                params: "7:u64,3:u64,2:u64".to_string(),
            },
            TestStep::Verify {
                description: "ceil((7*3)/2) = 11".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.8",
            "MULADD mul-add",
            "mul_add(3, 4, 5) = 17",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_add(3,4,5)=17".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_mul_add".to_string(),
                params: "3:u64,4:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "(3*4)+5 = 17".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "17".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.ARITH.9",
            "MULSUB mul-sub",
            "mul_sub(3, 4, 5) = 7",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "mul_sub(3,4,5)=7".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_mul_sub".to_string(),
                params: "3:u64,4:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "(3*4)-5 = 7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.MATH.1",
            "CLAMP clamp value",
            "clamp(50, 10, 30) = 30, clamp(5, 10, 30) = 10, clamp(20, 10, 30) = 20",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "clamp(50,10,30)=30".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_clamp".to_string(),
                params: "50:u64,10:u64,30:u64".to_string(),
            },
            TestStep::Verify {
                description: "50 clamped to 30".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clamp(5,10,30)=10".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_clamp".to_string(),
                params: "5:u64,10:u64,30:u64".to_string(),
            },
            TestStep::Verify {
                description: "5 clamped to 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clamp(20,10,30)=20".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_clamp".to_string(),
                params: "20:u64,10:u64,30:u64".to_string(),
            },
            TestStep::Verify {
                description: "20 stays 20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.MATH.2",
            "ABSDIFF absolute diff",
            "abs_diff(10, 3) = 7, abs_diff(3, 10) = 7",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "abs_diff(10,3)=7".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_abs_diff".to_string(),
                params: "10:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "|10-3| = 7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "abs_diff(3,10)=7".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_abs_diff".to_string(),
                params: "3:u64,10:u64".to_string(),
            },
            TestStep::Verify {
                description: "|3-10| = 7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.MATH.3",
            "MAX/MIN functions",
            "max(3, 7) = 7, min(3, 7) = 3",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "max(3,7)=7".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_max".to_string(),
                params: "3:u64,7:u64".to_string(),
            },
            TestStep::Verify {
                description: "max = 7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "min(3,7)=3".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_min".to_string(),
                params: "3:u64,7:u64".to_string(),
            },
            TestStep::Verify {
                description: "min = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OP.MATH.4",
            "INCREASE/DECREASE",
            "increase(x) = x+1, decrease(x) = x-1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticExtTest",
            &arithmetic_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "increase(5)=6".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_increase".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "5+1 = 6".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "6".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "decrease(5)=4".to_string(),
                contract_key: "ArithmeticExtTest".to_string(),
                function: "test_decrease".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "5-1 = 4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
        ],
    }));
}
