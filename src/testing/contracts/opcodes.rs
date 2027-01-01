//! VM / opcode / language test contracts: the inline opcode corpus and
//! the VM surface suites (vm_surface, vm_recent, log_api, string/JSON
//! parser sources).

pub fn arithmetic_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ArithmeticTest {
    function external ircode test_add(a: u64, b: u64) -> u64 {
        return a + b
    }
    
    function external ircode test_sub(a: u64, b: u64) -> u64 {
        return a - b
    }
    
    function external ircode test_mul(a: u64, b: u64) -> u64 {
        return a * b
    }
    
    function external ircode test_div(a: u64, b: u64) -> u64 {
        return a / b
    }
    
    function external ircode test_mod(a: u64, b: u64) -> u64 {
        return a % b
    }
    
    // VM only supports pow for u8/u16/u32, not u64. Use u32 for compatibility.
    function external ircode test_pow(a: u32, b: u32) -> u32 {
        return a ** b
    }
    
    // Avoid +=/-= compound op (CompoOpNotMatch). Use plain add/sub.
    function external ircode test_inc(a: u64) -> u64 {
        return a + 1
    }
    
    function external ircode test_dec(a: u64) -> u64 {
        return a - 1
    }
}
"#
    .to_string()
}

//
#[cfg(test)]
pub fn fin_opcode_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract FinOpcodeTest {
    function external ircode test_fin_source_names() -> u64 {
        assert div_exact(10 as u128, 2 as u128) == (5 as u128)
        assert div_floor(10 as u128, 3 as u128) == (3 as u128)
        assert div_ceil(10 as u128, 3 as u128) == (4 as u128)
        assert div_half_up(5 as u128, 2 as u128) == (3 as u128)
        assert div_half_even(5 as u128, 2 as u128) == (2 as u128)

        assert mul_div_exact(6 as u128, 4 as u128, 3 as u128) == (8 as u128)
        assert mul_div_floor(5 as u128, 10 as u128, 6 as u128) == (8 as u128)
        assert mul_div_ceil(5 as u128, 10 as u128, 6 as u128) == (9 as u128)
        assert mul_div_half_up(7 as u128, 10 as u128, 6 as u128) == (12 as u128)
        assert mul_div_half_even(5 as u128, 1 as u128, 2 as u128) == (2 as u128)

        assert dev_scaled_ceil(10001 as u128, 10000 as u128, 3 as u128) == (1 as u128)
        assert dev_scaled_floor(10001 as u128, 10000 as u128, 3 as u128) == (0 as u128)
        assert dev_scaled_half_even(125 as u128, 100 as u128, 10 as u128) == (2 as u128)
        assert scaled_div_floor(5 as u128, 10 as u128, 6 as u128) == (8 as u128)
        assert scaled_div_ceil(5 as u128, 10 as u128, 6 as u128) == (9 as u128)
        assert scaled_div_half_up(7 as u128, 10 as u128, 6 as u128) == (12 as u128)
        assert scaled_div_half_even(5 as u128, 1 as u128, 2 as u128) == (2 as u128)
        assert mul_shr_floor(3 as u128, 5 as u128, 2 as u128) == (3 as u128)
        assert mul_shr_ceil(3 as u128, 5 as u128, 2 as u128) == (4 as u128)

        assert mul_add_div_exact(2 as u128, 3 as u128, 4 as u128, 2 as u128) == (5 as u128)
        assert mul_add_div_floor(2 as u128, 3 as u128, 4 as u128, 6 as u128) == (1 as u128)
        assert mul_add_div_ceil(2 as u128, 3 as u128, 4 as u128, 6 as u128) == (2 as u128)
        assert mul_add_div_half_up(2 as u128, 3 as u128, 4 as u128, 6 as u128) == (2 as u128)
        assert mul_add_div_half_even(2 as u128, 3 as u128, 3 as u128, 2 as u128) == (4 as u128)

        assert mul_sub_div_exact(9 as u128, 8 as u128, 6 as u128, 3 as u128) == (22 as u128)
        assert mul_sub_div_floor(9 as u128, 8 as u128, 6 as u128, 4 as u128) == (16 as u128)
        assert mul_sub_div_ceil(9 as u128, 8 as u128, 6 as u128, 4 as u128) == (17 as u128)
        assert mul_sub_div_half_up(9 as u128, 8 as u128, 6 as u128, 4 as u128) == (17 as u128)
        assert mul_sub_div_half_even(9 as u128, 8 as u128, 6 as u128, 4 as u128) == (16 as u128)

        assert mul3_div_exact(3 as u128, 4 as u128, 5 as u128, 6 as u128) == (10 as u128)
        assert mul3_div_floor(2 as u128, 3 as u128, 5 as u128, 8 as u128) == (3 as u128)
        assert mul3_div_ceil(2 as u128, 3 as u128, 5 as u128, 8 as u128) == (4 as u128)
        assert mul3_div_half_up(2 as u128, 3 as u128, 5 as u128, 8 as u128) == (4 as u128)
        assert mul3_div_half_even(2 as u128, 3 as u128, 5 as u128, 12 as u128) == (2 as u128)

        assert wavg2_exact(100 as u128, 1 as u128, 300 as u128, 3 as u128) == (250 as u128)
        assert wavg2_floor(101 as u128, 1 as u128, 100 as u128, 1 as u128) == (100 as u128)
        assert wavg2_ceil(101 as u128, 1 as u128, 100 as u128, 1 as u128) == (101 as u128)
        assert wavg2_half_up(101 as u128, 1 as u128, 100 as u128, 1 as u128) == (101 as u128)
        assert wavg2_half_even(1 as u128, 1 as u128, 2 as u128, 1 as u128) == (2 as u128)

        assert lerp_exact(100 as u128, 200 as u128, 1 as u128, 4 as u128) == (125 as u128)
        assert lerp_floor(0 as u128, 1 as u128, 1 as u128, 2 as u128) == (0 as u128)
        assert lerp_ceil(0 as u128, 1 as u128, 1 as u128, 2 as u128) == (1 as u128)
        assert lerp_half_up(0 as u128, 1 as u128, 1 as u128, 2 as u128) == (1 as u128)
        assert lerp_half_even(0 as u128, 1 as u128, 1 as u128, 2 as u128) == (0 as u128)

        assert abs_diff_lte(105 as u128, 100 as u128, 5 as u128)
        assert abs_diff_lte(106 as u128, 100 as u128, 5 as u128) == false
        assert within_bps(10050 as u128, 10000 as u128, 60 as u128, 10000 as u128)
        assert within_bps(10061 as u128, 10000 as u128, 60 as u128, 10000 as u128) == false
        assert rpow_half_up(105 as u128, 2 as u128, 100 as u128) == (110 as u128)

        return 1 as u64
    }
}
"#
    .to_string()
}

pub fn calculation_opcode_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CalculationOpcodeTest {
    function external ircode test_operator_calculations() -> u64 {
        assert ((1 as u64) + (2 as u64)) == (3 as u64)
        assert ((5 as u64) - (3 as u64)) == (2 as u64)
        assert ((3 as u64) * (4 as u64)) == (12 as u64)
        assert ((10 as u64) / (3 as u64)) == (3 as u64)
        assert div_up(10 as u64, 3 as u64) == (4 as u64)
        assert div_exact_op(12 as u64, 3 as u64) == (4 as u64)
        assert ((10 as u64) % (3 as u64)) == (1 as u64)
        assert ((2 as u32) ** (5 as u32)) == (32 as u32)

        assert ((8 as u64) >> (2 as u64)) == (2 as u64)
        assert ((2 as u64) << (3 as u64)) == (16 as u64)
        assert ((5 as u64) ^ (3 as u64)) == (6 as u64)
        assert ((5 as u64) | (2 as u64)) == (7 as u64)
        assert ((5 as u64) & (3 as u64)) == (1 as u64)

        assert true && !false
        assert true || false
        assert ((1 as u64) == (1 as u64))
        assert ((1 as u64) != (2 as u64))
        assert ((1 as u64) < (2 as u64))
        assert ((2 as u64) > (1 as u64))
        assert ((2 as u64) <= (2 as u64))
        assert ((2 as u64) >= (2 as u64))
        return 1 as u64
    }

    function external ircode test_helper_calculations() -> u64 {
        assert max(9 as u64, 7 as u64) == (9 as u64)
        assert min(9 as u64, 7 as u64) == (7 as u64)
        assert clamp(12 as u64, 5 as u64, 10 as u64) == (10 as u64)
        assert abs_diff(7 as u64, 13 as u64) == (6 as u64)
        assert sat_add(250 as u8, 10 as u8) == (255 as u8)
        assert sat_sub(5 as u8, 10 as u8) == (0 as u8)
        assert increase(3, 10 as u64) == (13 as u64)
        assert decrease(2, 10 as u64) == (8 as u64)

        assert add_mod(8 as u64, 6 as u64, 5 as u64) == (4 as u64)
        assert mul_mod(7 as u64, 8 as u64, 5 as u64) == (1 as u64)
        assert mul_add(7 as u64, 8 as u64, 9 as u64) == (65 as u64)
        assert mul_sub(7 as u64, 8 as u64, 9 as u64) == (47 as u64)
        assert mul_div(7 as u64, 8 as u64, 5 as u64) == (11 as u64)
        assert mul_div_up(7 as u64, 8 as u64, 5 as u64) == (12 as u64)
        assert mul_shr_floor(7 as u64, 8 as u64, 3 as u64) == (7 as u64)
        return 1 as u64
    }

    // Raw-bytecode functions use the current-generation form (`ircode`
    // function with a `bytecode {}` body; the function-level `bytecode`
    // modifier of the old generation no longer parses). The constant-folded
    // operators (shifts, bitwise, base arithmetic, pow) never appear in the
    // folded ircode functions, so they are emitted here.
    function external ircode test_sqrt_floor() -> u8 {
        bytecode { PU8 17 SQRT RET }
    }

    function external ircode test_sqrt_up() -> u8 {
        bytecode { PU8 17 SQRTUP RET }
    }

    function external ircode test_calc_raw_ops(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 BSHR GET 0 GET 1 BSHL GET 0 GET 1 BXOR GET 0 GET 1 BOR GET 0 GET 1 BAND GET 0 GET 1 ADD GET 0 GET 1 SUB GET 0 GET 1 MUL GET 0 GET 1 DIV GET 0 GET 1 MOD GET 0 GET 1 POW RET }
    }
}
"#
    .to_string()
}

#[cfg(test)]
mod fin_opcode_contract_tests {
    use super::*;

    #[test]
    fn fin_opcode_contract_compiles() {
        crate::testing::compile_fitsh_contract(&fin_opcode_contract())
            .expect("FIN opcode contract should compile");
    }

    #[test]
    fn fin_opcode_assertions_execute_locally() {
        let source = fin_opcode_contract();
        let start_marker = "function external ircode test_fin_source_names() -> u64 {";
        let start = source.find(start_marker).expect("FIN function start") + start_marker.len();
        let end = source[start..]
            .find("\n    }\n}")
            .map(|offset| start + offset)
            .expect("FIN function end");
        let script = &source[start..end];
        let value = crate::testing::vm_exec::execute_lang_with_params(script, "0:u64")
            .expect("FIN assertions should execute");
        assert_eq!(value, vm::Value::U64(1));
    }

    #[test]
    fn fin_opcode_contract_emits_all_fin_families() {
        let (contract, _, _) = crate::testing::compile_fitsh_contract(&fin_opcode_contract())
            .expect("FIN opcode contract should compile");
        let sto = contract.into_sto();
        let bytes = sto
            .userfuncs
            .as_list()
            .iter()
            .flat_map(|func| vm::CodePkg::try_from(&func.code_stuff).unwrap().data)
            .collect::<Vec<_>>();
        for inst in [
            vm::Bytecode::FIN2,
            vm::Bytecode::FIN3,
            vm::Bytecode::FIN4,
            vm::Bytecode::FINP3,
            vm::Bytecode::FINP4,
            vm::Bytecode::FINPOW3,
        ] {
            assert!(
                bytes.contains(&(inst as u8)),
                "FIN contract did not emit {:?}",
                inst
            );
        }
    }
}

#[cfg(test)]
mod calculation_opcode_contract_tests {
    use super::*;

    fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source.find(signature).expect("function start") + signature.len();
        let end = source[start..]
            .find("\n    }\n")
            .map(|offset| start + offset)
            .expect("function end");
        &source[start..end]
    }

    #[test]
    fn calculation_opcode_contract_compiles() {
        crate::testing::compile_fitsh_contract(&calculation_opcode_contract())
            .expect("calculation opcode contract should compile");
    }

    #[test]
    fn calculation_opcode_assertions_execute_locally() {
        let source = calculation_opcode_contract();
        for signature in [
            "function external ircode test_operator_calculations() -> u64 {",
            "function external ircode test_helper_calculations() -> u64 {",
        ] {
            let value = crate::testing::vm_exec::execute_lang_with_params(
                function_body(&source, signature),
                "0:u64",
            )
            .expect("calculation assertions should execute");
            assert_eq!(value, vm::Value::U64(1));
        }
    }

    #[test]
    fn calculation_contract_emits_expected_calc_opcodes() {
        let (contract, _, _) =
            crate::testing::compile_fitsh_contract(&calculation_opcode_contract())
                .expect("calculation opcode contract should compile");
        let sto = contract.into_sto();
        let bytes = sto
            .userfuncs
            .as_list()
            .iter()
            .flat_map(|func| vm::CodePkg::try_from(&func.code_stuff).unwrap().data)
            .collect::<Vec<_>>();

        for inst in [
            vm::Bytecode::AND,
            vm::Bytecode::OR,
            vm::Bytecode::EQ,
            vm::Bytecode::NEQ,
            vm::Bytecode::LT,
            vm::Bytecode::GT,
            vm::Bytecode::LE,
            vm::Bytecode::GE,
            vm::Bytecode::NOT,
            vm::Bytecode::BSHR,
            vm::Bytecode::BSHL,
            vm::Bytecode::BXOR,
            vm::Bytecode::BOR,
            vm::Bytecode::BAND,
            vm::Bytecode::ADD,
            vm::Bytecode::SUB,
            vm::Bytecode::MUL,
            vm::Bytecode::DIV,
            vm::Bytecode::DIVUP,
            vm::Bytecode::DIVEXACT,
            vm::Bytecode::MOD,
            vm::Bytecode::POW,
            vm::Bytecode::SQRT,
            vm::Bytecode::SQRTUP,
            vm::Bytecode::MAX,
            vm::Bytecode::MIN,
            vm::Bytecode::CLAMP,
            vm::Bytecode::ABSDIFF,
            vm::Bytecode::INC,
            vm::Bytecode::DEC,
            vm::Bytecode::ADDMOD,
            vm::Bytecode::MULMOD,
            vm::Bytecode::MULADD,
            vm::Bytecode::MULSUB,
            vm::Bytecode::MULDIV,
            vm::Bytecode::MULDIVUP,
            vm::Bytecode::FIN2,
            vm::Bytecode::FIN3,
        ] {
            assert!(
                bytes.contains(&(inst as u8)),
                "calculation contract did not emit {:?}",
                inst
            );
        }
    }
}

pub fn logic_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract LogicTest {
    function external ircode test_and(a: u64, b: u64) -> u64 {
        if a > 0 && b > 0 {
            return 1
        }
        return 0
    }
    
    function external ircode test_or(a: u64, b: u64) -> u64 {
        if a > 0 || b > 0 {
            return 1
        }
        return 0
    }

    // Short-circuit probe for AND: a != b makes the left false, yet the
    // right `5 / z` is STILL evaluated (faults when z == 0), proving the VM
    // does NOT short-circuit &&. A short-circuiting VM would return 0 here.
    function external ircode and_full_eval(a: u64, b: u64, z: u64) -> u64 {
        var r = a == b && 5 / z == 1
        return r as u64
    }

    // Short-circuit probe for OR: a == b makes the left true, yet the right
    // `5 / z` is STILL evaluated (faults when z == 0), proving no || skip.
    function external ircode or_full_eval(a: u64, b: u64, z: u64) -> u64 {
        var r = a == b || 5 / z == 1
        return r as u64
    }

    function external ircode test_not(a: u64) -> u64 {
        if !(a > 0) {
            return 1
        }
        return 0
    }
    
    function external ircode test_eq(a: u64, b: u64) -> u64 {
        if a == b {
            return 1
        }
        return 0
    }
    
    function external ircode test_neq(a: u64, b: u64) -> u64 {
        if a != b {
            return 1
        }
        return 0
    }
    
    function external ircode test_lt(a: u64, b: u64) -> u64 {
        if a < b {
            return 1
        }
        return 0
    }
    
    function external ircode test_gt(a: u64, b: u64) -> u64 {
        if a > b {
            return 1
        }
        return 0
    }
    
    function external ircode test_le(a: u64, b: u64) -> u64 {
        if a <= b {
            return 1
        }
        return 0
    }
    
    function external ircode test_ge(a: u64, b: u64) -> u64 {
        if a >= b {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn bitwise_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract BitwiseTest {
    function external ircode test_shl(a: u64, b: u64) -> u64 {
        return a << b
    }
    
    function external ircode test_shr(a: u64, b: u64) -> u64 {
        return a >> b
    }
    
    function external ircode test_band(a: u64, b: u64) -> u64 {
        return a & b
    }
    
    function external ircode test_bor(a: u64, b: u64) -> u64 {
        return a | b
    }
    
    function external ircode test_bxor(a: u64, b: u64) -> u64 {
        return a ^ b
    }
}
"#
    .to_string()
}

pub fn type_cast_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract TypeCastTest {
    function external ircode test_u8(a: u64) -> u8 {
        return a as u8
    }
    
    function external ircode test_u16(a: u64) -> u16 {
        return a as u16
    }
    
    function external ircode test_u32(a: u64) -> u32 {
        return a as u32
    }
    
    function external ircode test_u128(a: u64) -> u128 {
        return a as u128
    }
    
    function external ircode test_bytes(a: u64) -> bytes {
        return a as bytes
    }
    
    function external ircode test_is_nil(v: bytes) -> u64 {
        if v is nil {
            return 1
        }
        return 0
    }
    
    function external ircode test_is_u64(v: u64) -> u64 {
        if (v is u64) {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn control_flow_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ControlFlowTest {
    function external ircode test_if_true(a: u64) -> u64 {
        var result = 0 as u64
        if a > 0 {
            result = 1
        }
        return result
    }
    
    function external ircode test_if_else(a: u64) -> u64 {
        var result = 1 as u64
        if a > 10 {
            result = 2
        }
        return result
    }
    
    function external ircode test_if_expr(a: u64) -> u64 {
        var result = 0 as u64
        if a > 0 {
            result = 100
        }
        return result
    }
    
    function external ircode test_while_loop(n: u64) -> u64 {
        var sum = 0 as u64
        var i = 0 as u64
        while i < n {
            sum += i
            i += 1
        }
        return sum
    }
    
    function external ircode test_nested_if(a: u64, b: u64) -> u64 {
        var result = 1 as u64
        if a > 0 {
            if b > 0 {
                result = 3
            } else {
                result = 2
            }
        }
        return result
    }
    
    function external ircode test_early_return(a: u64) -> u64 {
        var result = a * 2
        if a == 0 {
            result = 0
        } else if a == 1 {
            result = 1
        }
        return result
    }
}
"#
    .to_string()
}

pub fn stack_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract StackTest {
    function external ircode test_dup() -> u64 {
        var a = 10 as u64
        var b = a
        return a + b
    }
    
    function external ircode test_swap() -> u64 {
        var a = 1 as u64
        var b = 2 as u64
        var temp = a
        a = b
        b = temp
        return a * 10 + b
    }
    
    function external ircode test_local_vars(a: u64, b: u64, c: u64) -> u64 {
        var x = a + b
        var y = b + c
        var z = x + y
        return z
    }

    function external ircode stack_over_limit(n: u64) -> u64 {
        if n == 0 { return 0 }
        return this.stack_over_limit(n - 1)
    }
}
"#
    .to_string()
}

pub fn container_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ContainerTest {
    function external ircode test_list_create() -> u64 {
        var li = [1, 2, 3]
        assert li is list
        return 1
    }
    
    function external ircode test_list_empty() -> u64 {
        var li = []
        assert li is list
        return 1
    }
    
    function external ircode test_map_create() -> u64 {
        var mp = map { "key": "value" }
        assert mp is map
        return 1
    }
    
    function external ircode test_map_empty() -> u64 {
        var mp = map {}
        assert mp is map
        return 1
    }
    
    function external ircode test_list_index(idx: u64) -> u64 {
        var li = [10, 20, 30, 40, 50]
        return li[idx]
    }

    function external ircode list_over_limit() -> u64 {
        var li = []
        var i = 0 as u64
        while i < 129 {
            append(li, i)
            i = i + 1
        }
        return length(li)
    }
    
    function external ircode test_map_access() -> u64 {
        var mp = map { "name": "test", "value": "123" }
        return choose(mp["name"] == "test", 0, 1)
    }
}
"#
    .to_string()
}

pub fn bytes_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract BytesTest {
    function external ircode test_concat() -> bytes {
        return "hello" ++ "world"
    }
    
    function external ircode test_size() -> u64 {
        return size("hello world") as u64
    }
    
    // Fixed size check without params - avoids bytes param format issues in sandbox
    function external ircode test_size_fixed() -> u64 {
        return size("hello") as u64
    }
    
    // buf_left/buf_right take their slice width as an immediate u8, so the width
    // has to be a literal rather than a parameter.
    function external ircode test_left() -> bytes {
        return buf_left(3, "hello")
    }
    
    function external ircode test_right() -> bytes {
        return buf_right(2, "hello")
    }
}
"#
    .to_string()
}

pub fn hash_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract HashTest {
    function external ircode test_sha2(data: bytes) -> bytes {
        return sha2(data)
    }
    
    function external ircode test_sha3(data: bytes) -> bytes {
        return sha3(data)
    }
    
    function external ircode test_ripemd160(data: bytes) -> bytes {
        return ripemd160(data)
    }
}
"#
    .to_string()
}

pub fn nested_boundary_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract NestedBoundary {
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var to = memory_get("reentry_to")
        if to is not nil {
            var __sv_re_k = "reentry_marker"
            var __sv_re_v = "attempt"
            var __sv_re_old = storage_load(__sv_re_k)
            if __sv_re_old is nil {
                storage_new(__sv_re_k, __sv_re_v, 100)
            } else {
                storage_edit(__sv_re_k, __sv_re_v)
            }
            transfer_hac_to(to, zhu_to_hac(1))
        }
        return 0
    }

    function external ircode probe_view() -> u64 {
        return 7
    }

    function external ircode mark_main() -> u64 {
        var __sv_4_k = "main_marker"
        var __sv_4_v = "ok"
        var __sv_4_old = storage_load(__sv_4_k)
        if __sv_4_old is nil {
            storage_new(__sv_4_k, __sv_4_v, 100)
        } else {
            storage_edit(__sv_4_k, __sv_4_v)
        }
        return 0
    }

    function external ircode main_marker_is_empty() -> u64 {
        var v = storage_load("main_marker")
        if v is nil {
            return 1
        }
        return 0
    }

    function external ircode reentry_marker_is_empty() -> u64 {
        var v = storage_load("reentry_marker")
        if v is nil {
            return 1
        }
        return 0
    }

    function external ircode ext_body() -> u64 {
        transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(1))
        return 0
    }

    function ext_body_cc() {
        transfer_hac_to(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, zhu_to_hac(1))
        end
    }

    function external ircode set_reentry_target(to: address) -> u64 {
        memory_put("reentry_to", to)
        return 0
    }
}
"#
    .to_string()
}

pub fn ast_action_probe_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AstActionProbe {
    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        return 0
    }

    abstract PayableHAC(from_addr: address, amount: bytes) {
        if amount == zhu_to_hac(42) {
            var h = intent_new("v5_ast_intent_defer")
            intent_use(h)
            intent_put("mode", "ast_child")
            var __sv_ast_k = "ast_intent_before_fail"
            var __sv_ast_v = "written"
            var __sv_ast_old = storage_load(__sv_ast_k)
            if __sv_ast_old is nil {
                storage_new(__sv_ast_k, __sv_ast_v, 100)
            } else {
                storage_edit(__sv_ast_k, __sv_ast_v)
            }
            defer(nil)
            return 0
        }

        var c = storage_load("cb_count")
        if c is nil {
            c = 0 as u64
        } else {
            c = c as u64
        }
        c += 1
        var __sv_5_k = "cb_count"
        var __sv_5_v = c as bytes
        var __sv_5_old = storage_load(__sv_5_k)
        if __sv_5_old is nil {
            storage_new(__sv_5_k, __sv_5_v, 100)
        } else {
            storage_edit(__sv_5_k, __sv_5_v)
        }

        var one = 1 as u64
        var zero = 0 as u64
        if memory_get("ast_m") is nil {
            var __sv_6_k = "cb_mem_nil"
            var __sv_6_v = one as bytes
            var __sv_6_old = storage_load(__sv_6_k)
            if __sv_6_old is nil {
                storage_new(__sv_6_k, __sv_6_v, 100)
            } else {
                storage_edit(__sv_6_k, __sv_6_v)
            }
        } else {
            var __sv_7_k = "cb_mem_nil"
            var __sv_7_v = zero as bytes
            var __sv_7_old = storage_load(__sv_7_k)
            if __sv_7_old is nil {
                storage_new(__sv_7_k, __sv_7_v, 100)
            } else {
                storage_edit(__sv_7_k, __sv_7_v)
            }
        }
        if global_get("ast_g") is nil {
            var __sv_8_k = "cb_glb_nil"
            var __sv_8_v = one as bytes
            var __sv_8_old = storage_load(__sv_8_k)
            if __sv_8_old is nil {
                storage_new(__sv_8_k, __sv_8_v, 100)
            } else {
                storage_edit(__sv_8_k, __sv_8_v)
            }
        } else {
            var __sv_9_k = "cb_glb_nil"
            var __sv_9_v = zero as bytes
            var __sv_9_old = storage_load(__sv_9_k)
            if __sv_9_old is nil {
                storage_new(__sv_9_k, __sv_9_v, 100)
            } else {
                storage_edit(__sv_9_k, __sv_9_v)
            }
        }
        return 0
    }

    abstract Deferred() {
        var __sv_defer_k = "ast_defer_seen"
        var __sv_defer_v = "1"
        var __sv_defer_old = storage_load(__sv_defer_k)
        if __sv_defer_old is nil {
            storage_new(__sv_defer_k, __sv_defer_v, 100)
        } else {
            storage_edit(__sv_defer_k, __sv_defer_v)
        }
        return 0
    }

    function external ircode set_s1(v: u64) -> u64 {
        var __sv_10_k = "s1"
        var __sv_10_v = v as bytes
        var __sv_10_old = storage_load(__sv_10_k)
        if __sv_10_old is nil {
            storage_new(__sv_10_k, __sv_10_v, 100)
        } else {
            storage_edit(__sv_10_k, __sv_10_v)
        }
        return 0
    }

    function external ircode mark_main() -> u64 {
        var __sv_main_k = "main_marker"
        var __sv_main_v = "ok"
        var __sv_main_old = storage_load(__sv_main_k)
        if __sv_main_old is nil {
            storage_new(__sv_main_k, __sv_main_v, 100)
        } else {
            storage_edit(__sv_main_k, __sv_main_v)
        }
        return 0
    }

    function external ircode set_s2(v: u64) -> u64 {
        var __sv_11_k = "s2"
        var __sv_11_v = v as bytes
        var __sv_11_old = storage_load(__sv_11_k)
        if __sv_11_old is nil {
            storage_new(__sv_11_k, __sv_11_v, 100)
        } else {
            storage_edit(__sv_11_k, __sv_11_v)
        }
        return 0
    }

    function external ircode set_s3(v: u64) -> u64 {
        var __sv_12_k = "s3"
        var __sv_12_v = v as bytes
        var __sv_12_old = storage_load(__sv_12_k)
        if __sv_12_old is nil {
            storage_new(__sv_12_k, __sv_12_v, 100)
        } else {
            storage_edit(__sv_12_k, __sv_12_v)
        }
        return 0
    }

    function external ircode set_s4(v: u64) -> u64 {
        var __sv_13_k = "s4"
        var __sv_13_v = v as bytes
        var __sv_13_old = storage_load(__sv_13_k)
        if __sv_13_old is nil {
            storage_new(__sv_13_k, __sv_13_v, 100)
        } else {
            storage_edit(__sv_13_k, __sv_13_v)
        }
        return 0
    }

    function external ircode set_s5(v: u64) -> u64 {
        var __sv_14_k = "s5"
        var __sv_14_v = v as bytes
        var __sv_14_old = storage_load(__sv_14_k)
        if __sv_14_old is nil {
            storage_new(__sv_14_k, __sv_14_v, 100)
        } else {
            storage_edit(__sv_14_k, __sv_14_v)
        }
        return 0
    }

    function external ircode set_s6(v: u64) -> u64 {
        var __sv_15_k = "s6"
        var __sv_15_v = v as bytes
        var __sv_15_old = storage_load(__sv_15_k)
        if __sv_15_old is nil {
            storage_new(__sv_15_k, __sv_15_v, 100)
        } else {
            storage_edit(__sv_15_k, __sv_15_v)
        }
        return 0
    }

    function external ircode get_s1() -> u64 {
        var v = storage_load("s1")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode get_s2() -> u64 {
        var v = storage_load("s2")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode get_s3() -> u64 {
        var v = storage_load("s3")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode get_s4() -> u64 {
        var v = storage_load("s4")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode get_s5() -> u64 {
        var v = storage_load("s5")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode get_s6() -> u64 {
        var v = storage_load("s6")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode read_bytes(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode bump_s6() -> u64 {
        var v = storage_load("s6")
        if v is nil {
            v = 0 as u64
        } else {
            v = v as u64
        }
        v += 1
        var __sv_16_k = "s6"
        var __sv_16_v = v as bytes
        var __sv_16_old = storage_load(__sv_16_k)
        if __sv_16_old is nil {
            storage_new(__sv_16_k, __sv_16_v, 100)
        } else {
            storage_edit(__sv_16_k, __sv_16_v)
        }
        return v
    }

    function external ircode cb_count() -> u64 {
        var v = storage_load("cb_count")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode cb_mem_nil() -> u64 {
        var v = storage_load("cb_mem_nil")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode cb_glb_nil() -> u64 {
        var v = storage_load("cb_glb_nil")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode probe_view() -> u64 {
        return 7
    }
}
"#
    .to_string()
}

pub fn base_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract BaseContract {
    function external ircode base_func() -> u64 {
        return 100
    }
    
    function external ircode virtual_func() -> u64 {
        return 1
    }
}
"#
    .to_string()
}

pub fn child_contract(base_addr: &str) -> String {
    format!(
        r#"
pragma fitsh 1.0.0

contract ChildContract {{
    inherit [
        Base: {}
    ]
    
    function external ircode call_base() -> u64 {{
        return super.base_func()
    }}
    
    function external ircode virtual_func() -> u64 {{
        return 2
    }}
}}
"#,
        base_addr
    )
}

pub fn constructor_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ConstructorTest {
    // (the `deploy { .. }` production is gone from the language; deploy
    // options live in fitsh.toml [deploy] — see BUILD-TEST-PLAN WP/T notes)
    
    abstract Construct(argv: bytes) {
        // Initialize storage
        var __sv_17_k = "initialized"
        var __sv_17_v = "true"
        var __sv_17_old = storage_load(__sv_17_k)
        if __sv_17_old is nil {
            storage_new(__sv_17_k, __sv_17_v, 100)
        } else {
            storage_edit(__sv_17_k, __sv_17_v)
        }
        var __sv_18_k = "creator"
        var __sv_18_v = tx_main_addr() as bytes
        var __sv_18_old = storage_load(__sv_18_k)
        if __sv_18_old is nil {
            storage_new(__sv_18_k, __sv_18_v, 100)
        } else {
            storage_edit(__sv_18_k, __sv_18_v)
        }
        return 0
    }
    
    function external ircode is_initialized() -> bytes {
        var v = storage_load("initialized")
        if v is nil {
            return "false"
        }
        return v
    }
    
    function external ircode get_creator() -> bytes {
        var v = storage_load("creator")
        if v is nil {
            return ""
        }
        return v
    }
}
"#
    .to_string()
}

pub fn gas_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract GasTest {
    // Simple operation, consumes little Gas
    function external ircode simple_op() -> u64 {
        return 1 + 2
    }
    
    // Loop operation, consumes more Gas
    function external ircode loop_op(n: u64) -> u64 {
        var sum = 0 as u64
        var i = 0 as u64
        while i < n {
            sum += i
            i += 1
        }
        return sum
    }
    
    // Storage operation, consumes considerable Gas
    function external ircode storage_op(key: bytes, value: bytes) -> u64 {
        var __sv_19_k = key
        var __sv_19_v = value
        var __sv_19_old = storage_load(__sv_19_k)
        if __sv_19_old is nil {
            storage_new(__sv_19_k, __sv_19_v, 100)
        } else {
            storage_edit(__sv_19_k, __sv_19_v)
        }
        return 0
    }
    
    // Complex operation, consumes large amount of Gas
    function external ircode complex_op(n: u64) -> u64 {
        var li = []
        var i = 0 as u64
        while i < n {
            li = [i] ++ li
            i += 1
        }
        return i
    }
}
"#
    .to_string()
}

pub fn edge_case_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract EdgeCaseTest {
    // Test division by zero
    function external ircode div_zero(a: u64) -> u64 {
        return a / 0
    }
    
    // Test modulo zero
    function external ircode mod_zero(a: u64) -> u64 {
        return a % 0
    }
    
    // Test overflow addition
    function external ircode overflow_add() -> u64 {
        var max = 18446744073709551615 as u64
        return max + 1
    }
    
    // Test underflow subtraction
    function external ircode underflow_sub() -> u64 {
        var zero = 0 as u64
        return zero - 1
    }
    
    // Test empty list access
    function external ircode empty_list_access() -> u64 {
        var li = []
        return li[0]
    }
    
    // Test assertion failure
    function external ircode assert_fail() -> u64 {
        assert 1 == 2
        return 0
    }
    
    // Test explicit error throw
    function external ircode throw_error() -> u64 {
        throw 123
    }
    
    // Test execution abort
    function external ircode abort_exec() -> u64 {
        abort
    }
}
"#
    .to_string()
}

pub fn type_cast_arithmetic_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract TypeCastArithmeticTest {
    // ========== Addition type cast tests ==========
    
    // u8 + u16 = u16
    function external ircode add_u8_u16(a: u8, b: u16) -> u16 {
        return a + b
    }
    
    // u8 + u32 = u32
    function external ircode add_u8_u32(a: u8, b: u32) -> u32 {
        return a + b
    }
    
    // u8 + u64 = u64
    function external ircode add_u8_u64(a: u8, b: u64) -> u64 {
        return a + b
    }
    
    // u16 + u32 = u32
    function external ircode add_u16_u32(a: u16, b: u32) -> u32 {
        return a + b
    }
    
    // u16 + u64 = u64
    function external ircode add_u16_u64(a: u16, b: u64) -> u64 {
        return a + b
    }
    
    // u32 + u64 = u64
    function external ircode add_u32_u64(a: u32, b: u64) -> u64 {
        return a + b
    }
    
    // u64 + u128 = u128
    function external ircode add_u64_u128(a: u64, b: u128) -> u128 {
        return a + b
    }
    
    // ========== Subtraction type cast tests ==========
    
    // u16 - u8 = u16 (minuend type > subtrahend)
    function external ircode sub_u16_u8(a: u16, b: u8) -> u16 {
        return a - b
    }
    
    // u32 - u16 = u32
    function external ircode sub_u32_u16(a: u32, b: u16) -> u32 {
        return a - b
    }
    
    // u64 - u32 = u64
    function external ircode sub_u64_u32(a: u64, b: u32) -> u64 {
        return a - b
    }
    
    // ========== Multiplication type cast tests ==========
    
    // u8 * u16 = u16
    function external ircode mul_u8_u16(a: u8, b: u16) -> u16 {
        return a * b
    }
    
    // u16 * u32 = u32
    function external ircode mul_u16_u32(a: u16, b: u32) -> u32 {
        return a * b
    }
    
    // u32 * u64 = u64
    function external ircode mul_u32_u64(a: u32, b: u64) -> u64 {
        return a * b
    }
    
    // ========== Division type cast tests ==========
    
    // u32 / u16 = u32
    function external ircode div_u32_u16(a: u32, b: u16) -> u32 {
        return a / b
    }
    
    // u64 / u32 = u64
    function external ircode div_u64_u32(a: u64, b: u32) -> u64 {
        return a / b
    }
    
    // ========== Modulo type cast tests ==========
    
    // u32 % u16 = u32
    function external ircode mod_u32_u16(a: u32, b: u16) -> u32 {
        return a % b
    }
    
    // u64 % u32 = u64
    function external ircode mod_u64_u32(a: u64, b: u32) -> u64 {
        return a % b
    }
}
"#
    .to_string()
}

pub fn overflow_boundary_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract OverflowBoundaryTest {
    // ========== u8 overflow tests (max 255) ==========
    
    // u8 addition overflow: 255 + 1
    function external ircode u8_add_overflow(a: u8, b: u8) -> u8 {
        return a + b
    }
    
    // u8 addition boundary: 254 + 1 = 255 (no overflow) - use literals to avoid var parse issues
    function external ircode u8_add_boundary() -> u8 {
        return 254 + 1
    }
    
    // u8 subtraction underflow: 0 - 1
    function external ircode u8_sub_underflow(a: u8, b: u8) -> u8 {
        return a - b
    }
    
    // u8 subtraction boundary: 1 - 1 = 0 (no underflow)
    function external ircode u8_sub_boundary(a: u8, b: u8) -> u8 {
        return a - b
    }
    
    // u8 multiplication overflow: 16 * 16 = 256 > 255
    function external ircode u8_mul_overflow(a: u8, b: u8) -> u8 {
        return a * b
    }
    
    // u8 multiplication boundary: 15 * 17 = 255 (no overflow) - use literals
    function external ircode u8_mul_boundary() -> u8 {
        return 15 * 17
    }
    
    // ========== u16 overflow tests (max 65535) ==========
    
    // u16 addition overflow: 65535 + 1
    function external ircode u16_add_overflow(a: u16, b: u16) -> u16 {
        return a + b
    }
    
    // u16 subtraction underflow: 0 - 1
    function external ircode u16_sub_underflow(a: u16, b: u16) -> u16 {
        return a - b
    }
    
    // u16 multiplication overflow: 256 * 257 = 65792 > 65535
    function external ircode u16_mul_overflow(a: u16, b: u16) -> u16 {
        return a * b
    }
    
    // ========== u32 overflow tests (max 4294967295) ==========
    
    // u32 addition overflow: 4294967295 + 1
    function external ircode u32_add_overflow(a: u32, b: u32) -> u32 {
        return a + b
    }
    
    // u32 subtraction underflow: 0 - 1
    function external ircode u32_sub_underflow(a: u32, b: u32) -> u32 {
        return a - b
    }
    
    // u32 multiplication overflow: 65536 * 65537 > u32::MAX
    function external ircode u32_mul_overflow(a: u32, b: u32) -> u32 {
        return a * b
    }
    
    // ========== u64 overflow tests ==========
    
    // u64 addition overflow: u64::MAX + 1
    function external ircode u64_add_overflow(a: u64, b: u64) -> u64 {
        return a + b
    }
    
    // u64 subtraction underflow: 0 - 1
    function external ircode u64_sub_underflow(a: u64, b: u64) -> u64 {
        return a - b
    }
    
    // u64 multiplication overflow
    function external ircode u64_mul_overflow(a: u64, b: u64) -> u64 {
        return a * b
    }
    
    // ========== Mixed type overflow tests ==========
    
    // u8 + u8 exceeds u8 range, but converting to u16 avoids overflow - use literals
    function external ircode mixed_add_no_overflow() -> u16 {
        return (200 as u16) + 100
    }
    
    // u8 * u8 exceeds u8 range, casting to u16 first avoids overflow
    function external ircode mixed_mul_no_overflow() -> u16 {
        return (100 as u16) * 100
    }
    
    // ========== Power operation overflow tests ==========
    
    // u8 power overflow: 2 ** 8 = 256 > 255.
    // Operands come from the caller: a literal expression is folded at compile
    // time (see u8_pow_folded_constant), which bypasses the runtime pow check.
    function external ircode u8_pow_overflow(a: u8, b: u8) -> u8 {
        return a ** b
    }

    // The same overflow written as constants. C3 folds a typed literal
    // operation at the widest operand width, so the fold is spelled in u16
    // (256) and the declared u8 return type is what rejects the call at
    // runtime — the same face this probe pinned before the C3 width law made
    // a u8-typed 256 a compile error.
    function external ircode u8_pow_folded_constant() -> u8 {
        return (2 as u16) ** (8 as u16)
    }
    
    // u16 power overflow: 2 ** 16 = 65536 > 65535
    function external ircode u16_pow_overflow(a: u16, b: u16) -> u16 {
        return a ** b
    }
    
    // u32 power overflow: 2 ** 32 > u32::MAX
    function external ircode u32_pow_overflow(a: u32, b: u32) -> u32 {
        return a ** b
    }
    
    // ========== Increment/decrement overflow tests (avoid +=/-= CompoOpNotMatch) ==========
    
    // u8 increment overflow: 255 + 1. Operands come from the caller for the same
    // reason as u8_pow_overflow.
    function external ircode u8_inc_overflow(a: u8, b: u8) -> u8 {
        return a + b
    }

    // Constant form of the same sum. C3 folds typed literal ops at the widest
    // operand width, so the fold is spelled in u16 (256) and the declared u8
    // return type is what rejects the call at runtime.
    function external ircode u8_inc_folded_constant() -> u8 {
        return (255 as u16) + (1 as u16)
    }
    
    // u8 decrement underflow: 0 - 1. C3 turns a folded unsigned underflow
    // into a compile error, so the face stays a runtime check with the
    // operands supplied by the caller (same U8(0)/U8(1) receipt).
    function external ircode u8_dec_underflow(a: u8, b: u8) -> u8 {
        return a - b
    }
    
    // u16 increment overflow. C3 folds typed literal ops at the widest
    // operand width, so the fold is spelled in u32 (65536) and the declared
    // u16 return type is what rejects the call at runtime.
    function external ircode u16_inc_overflow() -> u16 {
        return (65535 as u32) + (1 as u32)
    }
    
    // u16 decrement underflow. Like u8_dec_underflow the operands come from
    // the caller: a folded unsigned underflow is a C3 compile error.
    function external ircode u16_dec_underflow(a: u16, b: u16) -> u16 {
        return a - b
    }
}
"#
    .to_string()
}

pub fn language_features_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract LanguageFeaturesTest {
    // list { } alternative form (space-separated)
    function external ircode test_list_keyword() -> u64 {
        var li = list { 1, 2, 3 }
        if length(li) == 3 {
            return 1
        }
        return 0
    }
    
    // Keep this helper in the shared contract without using param-unpack sugar.
    function external ircode test_param_unpack(a: u64, b: u64) -> u64 {
        return a + b
    }
    
    // bind macro
    function external ircode test_bind() -> u64 {
        bind prefix = "key_"
        var k = prefix ++ "1"
        if k == "key_1" {
            return 1
        }
        return 0
    }
    
    // Compound assignment *= and /=
    function external ircode test_mul_assign(a: u64) -> u64 {
        var x = a
        x *= 2
        return x
    }
    
    function external ircode test_div_assign(a: u64) -> u64 {
        var x = a
        x /= 2
        return x
    }
    
    // Boolean literals true/false
    function external ircode test_bool_true() -> u64 {
        if true {
            return 1
        }
        return 0
    }
    
    function external ircode test_bool_false() -> u64 {
        if false {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn language_block_expr_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract LanguageBlockExprTest {
    function external ircode test_block_expr() -> u64 {
        var result = {
            var inner_val = 10
            inner_val + 1
        }
        return result
    }
}
"#
    .to_string()
}

pub fn data_structure_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract DataStructureTest {
    function external ircode test_length() -> u64 {
        var li = [1, 2, 3, 4, 5]
        return length(li) as u64
    }
    
    function external ircode test_head() -> u64 {
        var li = [10, 20, 30]
        return take_first(li) as u64
    }
    
    function external ircode test_back() -> u64 {
        var li = [10, 20, 30]
        var last = take_last(li)
        return last as u64
    }
    
    function external ircode test_append() -> u64 {
        var li = [1, 2, 3]
        append(li, 4)
        return length(li) as u64
    }

    function external ircode test_tuple_item_get() -> u64 {
        var t = tuple { 11 as u64, 22 as u64, 33 as u64 }
        return item_get(t, 1) as u64
    }
    
    function external ircode test_has_key() -> u64 {
        var mp = map { "a": 1, "b": 2 }
        if has_key(mp, "a") {
            return 1
        }
        return 0
    }
    
    function external ircode test_keys_count() -> u64 {
        var mp = map { "x": 1, "y": 2, "z": 3 }
        return length(keys(mp)) as u64
    }
    
    function external ircode test_values_count() -> u64 {
        var mp = map { "a": 1, "b": 2 }
        return length(values(mp)) as u64
    }
    
    function external ircode test_clone() -> u64 {
        var li = [1, 2, 3]
        var c = clone(li)
        if length(c) == length(li) {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn heap_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract HeapTest {
    function external ircode test_heap_basic() -> u64 {
        heap_grow(1)
        heap_write(0, "abcd")
        var data = heap_read(0, 4)
        if size(data) == 4 {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn native_conversion_contract() -> String {
    r#"
pragma fitsh 1.0.0

// One HAC read back at each unit. The amounts are canonical Amount wire bytes,
// so every entry point starts from mei_to_hac(1) instead of an integer: an
// integer argument is not Amount wire and does not decode.
contract NativeConversionTest {
    function external ircode test_hac_to_mei() -> u64 {
        var mei = hac_to_mei(mei_to_hac(1))
        assert mei == 1
        return mei
    }

    function external ircode test_hac_to_zhu() -> u64 {
        var zhu = hac_to_zhu(mei_to_hac(1))
        assert zhu == 100000000
        return zhu
    }

    // The writer side: a whole HAC comes back as the 1 HAC encoding, and the
    // reader folds the same value straight back out.
    function external ircode test_mei_to_hac() -> u64 {
        var hac = mei_to_hac(7)
        assert hac == "\xF8\x01\x07"
        assert hac_to_mei(hac) == 7
        return hac_to_mei(hac)
    }

    function external ircode test_zhu_to_hac() -> u64 {
        var hac = zhu_to_hac(100000000)
        assert hac == mei_to_hac(1)
        assert hac_to_zhu(hac) == 100000000
        return hac_to_zhu(hac)
    }
}
"#
    .to_string()
}

pub fn bytes_extended_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract BytesExtendedTest {
    function external ircode test_buf_cut() -> bytes {
        return buf_cut("hello", 1, 3)
    }
    
    function external ircode test_buf_left_drop() -> bytes {
        return buf_left_drop(2, "hello")
    }
    
    function external ircode test_buf_right_drop() -> bytes {
        return buf_right_drop(2, "hello")
    }
    
    function external ircode test_byte() -> u64 {
        return byte("ABC", 1) as u64
    }
}
"#
    .to_string()
}

pub fn comparison_type_cast_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ComparisonTypeCastTest {
    // Compare u8 with u16
    function external ircode cmp_u8_u16(a: u8, b: u16) -> u8 {
        if a < b {
            return 1
        }
        if a == b {
            return 2
        }
        return 3
    }
    
    // Compare u16 with u32
    function external ircode cmp_u16_u32(a: u16, b: u32) -> u8 {
        if a < b {
            return 1
        }
        if a == b {
            return 2
        }
        return 3
    }
    
    // Compare u32 with u64
    function external ircode cmp_u32_u64(a: u32, b: u64) -> u8 {
        if a < b {
            return 1
        }
        if a == b {
            return 2
        }
        return 3
    }
    
    // Mixed type max/min value comparison
    function external ircode cmp_u8_max_u16(b: u16) -> u8 {
        var a = 255 as u8
        if a < b {
            return 1
        }
        if a == b {
            return 2
        }
        return 3
    }
}
"#
    .to_string()
}

pub fn fin_math_contract() -> String {
    r#"
use pragma 0.1.0

contract FinMathTest {
    // ---- FIN2 division policies ----
    function external ircode fin2_div_policies() -> u64 {
        assert div_exact(10 as u128, 2 as u128) == 5 as u128
        assert div_floor(10 as u128, 3 as u128) == 3 as u128
        assert div_ceil(10 as u128, 3 as u128) == 4 as u128
        assert div_ceil(10 as u128, 5 as u128) == 2 as u128
        assert div_half_up(7 as u128, 2 as u128) == 4 as u128
        assert div_half_up(5 as u128, 3 as u128) == 2 as u128
        assert div_half_even(7 as u128, 2 as u128) == 4 as u128
        assert div_half_even(5 as u128, 2 as u128) == 2 as u128
        assert div_half_even(9 as u128, 2 as u128) == 4 as u128
        return 1
    }

    function external ircode fin2_div_boundaries() -> u64 {
        assert div_floor(340282366920938463463374607431768211455 as u128, 1 as u128) == 340282366920938463463374607431768211455 as u128
        assert div_half_up(3 as u128, 6 as u128) == 1 as u128
        assert div_half_up(1 as u128, 2 as u128) == 1 as u128
        assert div_half_even(3 as u128, 2 as u128) == 2 as u128
        assert div_half_even(1 as u128, 2 as u128) == 0 as u128
        return 1
    }

    // ---- FIN2 sqrt(x*y) over the 256-bit product ----
    function external ircode fin2_sqrt_mul() -> u64 {
        assert sqrt_mul_floor(16 as u128, 25 as u128) == 20 as u128
        assert sqrt_mul_floor(2 as u128, 3 as u128) == 2 as u128
        assert sqrt_mul_ceil(2 as u128, 3 as u128) == 3 as u128
        assert sqrt_mul_ceil(16 as u128, 25 as u128) == 20 as u128
        assert sqrt_mul_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128) == 340282366920938463463374607431768211455 as u128
        assert sqrt_mul_ceil(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128) == 340282366920938463463374607431768211455 as u128
        return 1
    }

    // ---- FIN2 quantize to a step multiple ----
    function external ircode fin2_quantize() -> u64 {
        assert quantize_floor(17 as u128, 5 as u128) == 15 as u128
        assert quantize_floor(15 as u128, 5 as u128) == 15 as u128
        assert quantize_ceil(17 as u128, 5 as u128) == 20 as u128
        assert quantize_ceil(15 as u128, 5 as u128) == 15 as u128
        assert quantize_floor(340282366920938463463374607431768211455 as u128, 3 as u128) == 340282366920938463463374607431768211455 as u128
        assert quantize_floor(340282366920938463463374607431768211455 as u128, 7 as u128) == 340282366920938463463374607431768211452 as u128
        return 1
    }

    // ---- FIN2 saturating arithmetic (result keeps the first operand width) ----
    function external ircode fin2_sat() -> u64 {
        assert sat_add(200 as u8, 100 as u8) == 255 as u8
        assert sat_add(340282366920938463463374607431768211455 as u128, 1 as u128) == 340282366920938463463374607431768211455 as u128
        assert sat_sub(3 as u8, 5 as u8) == 0 as u8
        assert sat_sub(10 as u8, 4 as u8) == 6 as u8
        assert sat_sub(0 as u128, 1 as u128) == 0 as u128
        return 1
    }

    function external ircode fin2_err_div_zero() -> u64 {
        var r = div_floor(7 as u128, 0 as u128)
        return r as u64
    }

    function external ircode fin2_err_div_exact_remainder() -> u64 {
        var r = div_exact(10 as u128, 3 as u128)
        return r as u64
    }

    function external ircode fin2_err_quantize_zero_step() -> u64 {
        var r = quantize_floor(17 as u128, 0 as u128)
        return r as u64
    }

    // ceil result no longer fits the u8 first operand
    function external ircode fin2_err_quantize_ceil_width() -> u64 {
        var r = quantize_ceil(253 as u8, 7 as u8)
        return r as u64
    }

    // ---- FIN3 mul_div family over the 256-bit product ----
    function external ircode fin3_mul_div_policies() -> u64 {
        assert mul_div_exact(12 as u128, 3 as u128, 4 as u128) == 9 as u128
        assert mul_div_floor(7 as u128, 7 as u128, 3 as u128) == 16 as u128
        assert mul_div_ceil(7 as u128, 7 as u128, 3 as u128) == 17 as u128
        assert mul_div_half_up(3 as u128, 3 as u128, 6 as u128) == 2 as u128
        assert mul_div_half_even(3 as u128, 3 as u128, 6 as u128) == 2 as u128
        assert mul_div_half_even(15 as u128, 1 as u128, 6 as u128) == 2 as u128
        assert mul_div_half_even(9 as u128, 1 as u128, 6 as u128) == 2 as u128
        return 1
    }

    function external ircode fin3_mul_div_wide() -> u64 {
        assert mul_div_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128) == 340282366920938463463374607431768211455 as u128
        return 1
    }

    function external ircode fin3_scaled_div() -> u64 {
        assert scaled_div_floor(10 as u128, 10 as u128, 3 as u128) == 33 as u128
        assert scaled_div_ceil(10 as u128, 10 as u128, 3 as u128) == 34 as u128
        assert scaled_div_half_up(3 as u128, 3 as u128, 6 as u128) == 2 as u128
        assert scaled_div_half_even(3 as u128, 3 as u128, 6 as u128) == 2 as u128
        return 1
    }

    // dev_scaled: |x - ref| * scale / ref, rounded against `ref`
    function external ircode fin3_dev_scaled() -> u64 {
        assert dev_scaled_floor(120 as u128, 100 as u128, 100 as u128) == 20 as u128
        assert dev_scaled_floor(120 as u128, 100 as u128, 3 as u128) == 0 as u128
        assert dev_scaled_ceil(120 as u128, 100 as u128, 3 as u128) == 1 as u128
        assert dev_scaled_half_even(120 as u128, 100 as u128, 3 as u128) == 1 as u128
        assert dev_scaled_half_even(125 as u128, 100 as u128, 2 as u128) == 0 as u128
        return 1
    }

    function external ircode fin3_mul_shr() -> u64 {
        assert mul_shr_floor(9 as u128, 9 as u128, 3 as u128) == 10 as u128
        assert mul_shr_ceil(9 as u128, 9 as u128, 3 as u128) == 11 as u128
        assert mul_shr_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 128 as u128) == 340282366920938463463374607431768211454 as u128
        assert mul_shr_ceil(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 128 as u128) == 340282366920938463463374607431768211455 as u128
        assert mul_shr_floor(9 as u128, 9 as u128, 256 as u128) == 0 as u128
        assert mul_shr_ceil(9 as u128, 9 as u128, 256 as u128) == 1 as u128
        assert mul_shr_ceil(0 as u128, 9 as u128, 256 as u128) == 0 as u128
        return 1
    }

    function external ircode fin3_scaled_add_sub() -> u64 {
        assert scaled_add_floor(100 as u128, 5 as u128, 100 as u128) == 105 as u128
        assert scaled_add_ceil(100 as u128, 5 as u128, 100 as u128) == 105 as u128
        assert scaled_add_floor(101 as u128, 5 as u128, 100 as u128) == 106 as u128
        assert scaled_add_ceil(101 as u128, 5 as u128, 100 as u128) == 107 as u128
        assert scaled_sub_floor(100 as u128, 5 as u128, 100 as u128) == 95 as u128
        assert scaled_sub_floor(101 as u128, 5 as u128, 100 as u128) == 96 as u128
        assert scaled_sub_ceil(101 as u128, 5 as u128, 100 as u128) == 95 as u128
        return 1
    }

    // denominator = z ± y
    function external ircode fin3_den_add_sub() -> u64 {
        assert mul_div_den_add_floor(10 as u128, 10 as u128, 5 as u128) == 6 as u128
        assert mul_div_den_add_ceil(10 as u128, 10 as u128, 5 as u128) == 7 as u128
        assert mul_div_den_sub_floor(10 as u128, 2 as u128, 7 as u128) == 4 as u128
        assert mul_div_den_sub_ceil(10 as u128, 2 as u128, 8 as u128) == 4 as u128
        return 1
    }

    function external ircode fin3_u64_mad() -> u64 {
        assert u64_mad(100 as u128, 3 as u128, 7 as u128) == 121 as u128
        assert u64_mad(0 as u128, 0 as u128, 0 as u128) == 0 as u128
        assert u64_mad(340282366920938463463374607431768211455 as u128, 0 as u128, 0 as u128) == 340282366920938463463374607431768211455 as u128
        return 1
    }

    function external ircode fin3_err_mul_div_zero() -> u64 {
        var r = mul_div_floor(7 as u128, 7 as u128, 0 as u128)
        return r as u64
    }

    function external ircode fin3_err_mul_div_exact_remainder() -> u64 {
        var r = mul_div_exact(10 as u128, 3 as u128, 4 as u128)
        return r as u64
    }

    // quotient of u128max * u128max / 2 exceeds u128
    function external ircode fin3_err_mul_div_quotient_wide() -> u64 {
        var r = mul_div_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 2 as u128)
        return r as u64
    }

    function external ircode fin3_err_dev_scaled_zero_ref() -> u64 {
        var r = dev_scaled_floor(120 as u128, 0 as u128, 100 as u128)
        return r as u64
    }

    function external ircode fin3_err_dev_scaled_zero_scale() -> u64 {
        var r = dev_scaled_floor(120 as u128, 100 as u128, 0 as u128)
        return r as u64
    }

    function external ircode fin3_err_scaled_add_width_overflow() -> u64 {
        var r = scaled_add_floor(18446744073709551615 as u64, 2 as u64, 1 as u64)
        return r as u64
    }

    function external ircode fin3_err_scaled_sub_underflow() -> u64 {
        var r = scaled_sub_floor(3 as u128, 10 as u128, 1 as u128)
        return r as u64
    }

    function external ircode fin3_err_den_sub_zero() -> u64 {
        var r = mul_div_den_sub_floor(10 as u128, 5 as u128, 5 as u128)
        return r as u64
    }

    function external ircode fin3_err_den_sub_inverted() -> u64 {
        var r = mul_div_den_sub_floor(10 as u128, 8 as u128, 5 as u128)
        return r as u64
    }

    function external ircode fin3_err_u64_mad_product_wide() -> u64 {
        var r = u64_mad(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 2 as u128)
        return r as u64
    }

    function external ircode fin3_err_u64_mad_sum_width() -> u64 {
        var r = u64_mad(18446744073709551615 as u64, 1 as u64, 1 as u64)
        return r as u64
    }

    // ---- FIN4 (x*y ± z)/w, x*y*z/w, weighted average, lerp ----
    function external ircode fin4_mul_add_div_policies() -> u64 {
        assert mul_add_div_exact(10 as u128, 10 as u128, 4 as u128, 8 as u128) == 13 as u128
        assert mul_add_div_floor(10 as u128, 10 as u128, 5 as u128, 8 as u128) == 13 as u128
        assert mul_add_div_ceil(10 as u128, 10 as u128, 5 as u128, 8 as u128) == 14 as u128
        assert mul_add_div_half_up(3 as u128, 3 as u128, 0 as u128, 6 as u128) == 2 as u128
        assert mul_add_div_half_even(3 as u128, 3 as u128, 0 as u128, 6 as u128) == 2 as u128
        return 1
    }

    function external ircode fin4_mul_sub_div_policies() -> u64 {
        assert mul_sub_div_exact(10 as u128, 10 as u128, 4 as u128, 8 as u128) == 12 as u128
        assert mul_sub_div_floor(10 as u128, 10 as u128, 5 as u128, 8 as u128) == 11 as u128
        assert mul_sub_div_ceil(10 as u128, 10 as u128, 5 as u128, 8 as u128) == 12 as u128
        return 1
    }

    function external ircode fin4_mul3_div_policies() -> u64 {
        assert mul3_div_exact(2 as u128, 3 as u128, 5 as u128, 6 as u128) == 5 as u128
        assert mul3_div_floor(2 as u128, 3 as u128, 5 as u128, 7 as u128) == 4 as u128
        assert mul3_div_ceil(2 as u128, 3 as u128, 5 as u128, 7 as u128) == 5 as u128
        assert mul3_div_half_up(3 as u128, 3 as u128, 1 as u128, 6 as u128) == 2 as u128
        assert mul3_div_half_even(3 as u128, 3 as u128, 1 as u128, 6 as u128) == 2 as u128
        assert mul3_div_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 1 as u128, 340282366920938463463374607431768211455 as u128) == 340282366920938463463374607431768211455 as u128
        return 1
    }

    function external ircode fin4_wavg2() -> u64 {
        assert wavg2_exact(100 as u128, 1 as u128, 200 as u128, 1 as u128) == 150 as u128
        assert wavg2_floor(100 as u128, 1 as u128, 201 as u128, 1 as u128) == 150 as u128
        assert wavg2_ceil(100 as u128, 1 as u128, 201 as u128, 1 as u128) == 151 as u128
        assert wavg2_half_up(100 as u128, 1 as u128, 201 as u128, 1 as u128) == 151 as u128
        assert wavg2_half_even(100 as u128, 1 as u128, 201 as u128, 1 as u128) == 150 as u128
        assert wavg2_floor(100 as u128, 3 as u128, 202 as u128, 1 as u128) == 125 as u128
        assert wavg2_half_even(100 as u128, 3 as u128, 202 as u128, 1 as u128) == 126 as u128
        assert wavg2_exact(150 as u128, 1 as u128, 150 as u128, 1 as u128) == 150 as u128
        return 1
    }

    function external ircode fin4_lerp() -> u64 {
        assert lerp_exact(100 as u128, 200 as u128, 50 as u128, 100 as u128) == 150 as u128
        assert lerp_floor(100 as u128, 201 as u128, 50 as u128, 100 as u128) == 150 as u128
        assert lerp_ceil(100 as u128, 201 as u128, 50 as u128, 100 as u128) == 151 as u128
        assert lerp_half_up(100 as u128, 201 as u128, 50 as u128, 100 as u128) == 151 as u128
        assert lerp_half_even(100 as u128, 201 as u128, 50 as u128, 100 as u128) == 150 as u128
        assert lerp_floor(0 as u128, 5 as u128, 1 as u128, 2 as u128) == 2 as u128
        assert lerp_ceil(0 as u128, 5 as u128, 1 as u128, 2 as u128) == 3 as u128
        assert lerp_half_up(0 as u128, 5 as u128, 1 as u128, 2 as u128) == 3 as u128
        assert lerp_half_even(0 as u128, 5 as u128, 1 as u128, 2 as u128) == 2 as u128
        assert lerp_exact(100 as u128, 200 as u128, 0 as u128, 100 as u128) == 100 as u128
        assert lerp_exact(100 as u128, 200 as u128, 100 as u128, 100 as u128) == 200 as u128
        return 1
    }

    function external ircode fin4_err_mul_add_div_remainder() -> u64 {
        var r = mul_add_div_exact(10 as u128, 10 as u128, 5 as u128, 8 as u128)
        return r as u64
    }

    function external ircode fin4_err_mul_sub_div_underflow() -> u64 {
        var r = mul_sub_div_floor(3 as u128, 3 as u128, 20 as u128, 6 as u128)
        return r as u64
    }

    function external ircode fin4_err_mul3_div_remainder() -> u64 {
        var r = mul3_div_exact(1 as u128, 1 as u128, 1 as u128, 2 as u128)
        return r as u64
    }

    // x*y*z exceeds 256 bits
    function external ircode fin4_err_mul3_div_wide() -> u64 {
        var r = mul3_div_floor(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 1 as u128)
        return r as u64
    }

    function external ircode fin4_err_wavg2_zero_weights() -> u64 {
        var r = wavg2_floor(100 as u128, 0 as u128, 200 as u128, 0 as u128)
        return r as u64
    }

    function external ircode fin4_err_lerp_zero_base() -> u64 {
        var r = lerp_floor(100 as u128, 200 as u128, 1 as u128, 0 as u128)
        return r as u64
    }

    function external ircode fin4_err_lerp_weight_gt_base() -> u64 {
        var r = lerp_floor(100 as u128, 200 as u128, 3 as u128, 2 as u128)
        return r as u64
    }

    // ---- predicates ----
    function external ircode finp_abs_diff_lte() -> u64 {
        assert abs_diff_lte(105 as u128, 100 as u128, 5 as u128)
        assert !abs_diff_lte(106 as u128, 100 as u128, 5 as u128)
        assert abs_diff_lte(0 as u128, 340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128)
        return 1
    }

    function external ircode finp_within_bps() -> u64 {
        assert within_bps(105 as u128, 100 as u128, 500 as u128, 10000 as u128)
        assert within_bps(95 as u128, 100 as u128, 500 as u128, 10000 as u128)
        assert !within_bps(106 as u128, 100 as u128, 500 as u128, 10000 as u128)
        return 1
    }

    function external ircode finp_cross_mul() -> u64 {
        assert cross_lte(340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128, 340282366920938463463374607431768211455 as u128)
        assert !cross_lte(3 as u128, 4 as u128, 5 as u128, 2 as u128)
        assert cross_gte(3 as u128, 4 as u128, 5 as u128, 2 as u128)
        assert cross_eq(3 as u128, 4 as u128, 12 as u128, 1 as u128)
        assert !cross_eq(3 as u128, 4 as u128, 12 as u128, 2 as u128)
        return 1
    }

    function external ircode finp_err_within_bps_zero_ref() -> u64 {
        assert within_bps(105 as u128, 0 as u128, 500 as u128, 10000 as u128)
        return 1
    }

    function external ircode finp_err_within_bps_zero_scale() -> u64 {
        assert within_bps(105 as u128, 100 as u128, 500 as u128, 0 as u128)
        return 1
    }

    function external ircode finp_err_within_bps_tolerance_gt_scale() -> u64 {
        assert within_bps(105 as u128, 100 as u128, 20000 as u128, 10000 as u128)
        return 1
    }

    // ---- rpow: x^n / base^(n-1) in base-scaled fixed point ----
    function external ircode finp_rpow() -> u64 {
        assert rpow_half_up(1100000000000000000 as u128, 2 as u128, 1000000000000000000 as u128) == 1210000000000000000 as u128
        assert rpow_half_up(1100000000000000000 as u128, 1 as u128, 1000000000000000000 as u128) == 1100000000000000000 as u128
        assert rpow_half_up(1100000000000000000 as u128, 0 as u128, 1000000000000000000 as u128) == 1000000000000000000 as u128
        assert rpow_half_up(12 as u128, 2 as u128, 4 as u128) == 36 as u128
        assert rpow_half_up(8 as u128, 3 as u128, 2 as u128) == 128 as u128
        return 1
    }

    function external ircode finp_err_rpow_zero_base() -> u64 {
        var r = rpow_half_up(5 as u128, 2 as u128, 0 as u128)
        return r as u64
    }
}
"#
    .to_string()
}

pub fn bitwise_boundary_contract() -> String {
    r#"
use pragma 0.1.0

contract BitwiseEdgeTest {
    function external ircode shl_u64(a: u64, s: u64) -> u64 {
        return a << s
    }

    function external ircode shr_u64(a: u64, s: u64) -> u64 {
        return a >> s
    }

    function external ircode shl_u128(a: u128, s: u128) -> u128 {
        return a << s
    }

    function external ircode shr_u128(a: u128, s: u128) -> u128 {
        return a >> s
    }

    // shift by zero is the identity on both sides
    function external ircode shift_zero(a: u64, s: u64) -> u64 {
        return (a << s) + (a >> s)
    }

    // the top bit survives, and bits shifted past the width are dropped in place
    function external ircode shl_high_bit(a: u64, s: u64) -> u64 {
        return a << s
    }

    function external ircode bxor_self(a: u128) -> u128 {
        return a ^ a
    }

    function external ircode bor_zero(a: u128, z: u128) -> u64 {
        var r = a | z
        if r == a {
            return 1
        }
        return 0
    }

    function external ircode band_max(a: u128, b: u128) -> u64 {
        var r = a & b
        if r == a {
            return 1
        }
        return 0
    }

}
"#
    .to_string()
}

pub fn comparison_boundary_contract() -> String {
    r#"
use pragma 0.1.0

contract CmpEdgeTest {
    function external ircode cmp_false_branches() -> u64 {
        assert !((5 as u64) == 3)
        assert (5 as u64) != 5 == false
        assert !((3 as u64) > 5)
        assert !((6 as u64) <= 5)
        assert !((4 as u64) >= 5)
        assert !((5 as u64) < 3)
        return 1
    }

    // MAX comparisons at the exact boundary, via runtime params (no folding)
    function external ircode cmp_max_boundary(a: u64, b: u64) -> u64 {
        var eq = a == b
        var lt = a < b
        var ge = a >= b
        if eq {
            if lt {
                return 0
            }
            if ge {
                return 1
            }
            return 2
        }
        if lt {
            return 3
        }
        return 4
    }

    // u64 max against 0: GT true, LE false
    function external ircode cmp_extremes(a: u64, z: u64) -> u64 {
        var gt = a > z
        var le = a <= z
        if gt {
            if !le {
                return 1
            }
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn type_cast_boundary_contract() -> String {
    r#"
use pragma 0.1.0

contract CastEdgeTest {
    // narrow at the exact boundary value: still succeeds
    function external ircode cast_boundary_successes() -> u64 {
        assert (65535 as u32) as u16 == 65535 as u16
        assert (255 as u32) as u8 == 255 as u8
        assert (18446744073709551615 as u128) as u64 == 18446744073709551615 as u64
        assert (18446744073709551615 as u64) as u128 == 18446744073709551615 as u128
        return 1
    }

    function external ircode narrow_u64_u16(a: u64) -> u16 {
        return a as u16
    }

    function external ircode narrow_u64_u32(a: u64) -> u32 {
        return a as u32
    }

    function external ircode narrow_u128_u64(a: u128) -> u64 {
        return a as u64
    }

    function external ircode narrow_u128_u8(a: u128) -> u8 {
        return a as u8
    }

    function external ircode narrow_u32_u8(a: u32) -> u8 {
        return a as u8
    }

    // `is u8` on a u64 value must answer false, not fault.
    // Parenthesised conditions: the source-stripping pass reads `is <scalar
    // type>` as a pending operand, so the bare form trips up the `{` scan
    // (see PENDING-DECISIONS 2026-11-26). Same expression, same result.
    function external ircode tis_false_branch(a: u64) -> u64 {
        if (a is u8) {
            return 1
        }
        return 0
    }

    function external ircode tis_true_branch(a: u64) -> u64 {
        if (a is u64) {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn container_edge_contract() -> String {
    r#"
use pragma 0.1.0

contract ContainerEdgeTest {
    function external ircode has_key_false_branch() -> u64 {
        var mp = map { "present": "yes" }
        assert has_key(mp, "present")
        assert !has_key(mp, "absent")
        return 1
    }

    function external ircode values_count() -> u64 {
        var mp = map { "a": "1", "b": "2", "c": "3" }
        var vs = values(mp)
        assert vs is list
        assert length(vs) == 3
        var ks = keys(mp)
        assert length(ks) == 3
        return 1
    }

    function external ircode take_first_empty() -> u64 {
        var li = []
        return take_first(li) as u64
    }

    function external ircode take_last_empty() -> u64 {
        var li = []
        return take_last(li) as u64
    }

    function external ircode append_to_map() -> u64 {
        var mp = map { "a": "1" }
        append(mp, "x")
        return 1
    }

    function external ircode tuple_to_list_roundtrip() -> u64 {
        var t = tuple { 10, 20, 30 }
        var li = tuple_to_list(t)
        assert li is list
        assert length(li) == 3
        assert li[0] == 10
        assert li[2] == 30
        return 1
    }

    // removing a present key returns the map minus that entry
    function external ircode remove_present_key() -> u64 {
        var mp = map { "a": "1", "b": "2" }
        var out = remove(mp, "a")
        assert out is map
        assert length(out) == 1
        assert !has_key(out, "a")
        assert has_key(out, "b")
        return 1
    }

    // deleting a missing storage key is a silent no-op, not a fault
    function external ircode storage_del_missing() -> u64 {
        storage_del("never-written-key")
        return 1
    }

    // memory_get on a missing key yields nil
    function external ircode memory_get_missing() -> u64 {
        var v = memory_get("missing-memory-key")
        assert v is nil
        return 1
    }
}
"#
    .to_string()
}

pub fn heap_edge_contract() -> String {
    r#"
use pragma 0.1.0

contract HeapEdgeTest {
    // 4 bytes ending exactly at the 256-byte segment boundary
    function external ircode heap_read_boundary_ok() -> u64 {
        heap_grow(1)
        heap_write(252, "abcd")
        var data = heap_read(252, 4)
        assert size(data) == 4
        return 1
    }

    // read window crossing the segment end faults
    function external ircode heap_read_overflow() -> u64 {
        heap_grow(1)
        heap_write(0, "abcd")
        var data = heap_read(253, 4)
        return size(data) as u64
    }

    // typed read on an empty heap faults (mark 0 = u8 at byte 0)
    function external ircode heap_read_uint_empty() -> u64 {
        var v = heap_read_uint(0)
        return v as u64
    }

    // mark 223 = uty 3 (u64), seg 31 -> byte offset 248, the last full slot of
    // one grown segment; the written 42 reads back
    function external ircode heap_read_uint_ok() -> u64 {
        heap_grow(1)
        heap_write(248, "\x00\x00\x00\x00\x00\x00\x00\x2A")
        var v = heap_read_uint(223)
        assert v == 42 as u64
        return 1
    }

    // mark 255 = uty 3 (u64), seg 63 -> byte offset 504, past the grown segment
    function external ircode heap_read_uint_overflow() -> u64 {
        heap_grow(1)
        var v = heap_read_uint(255)
        return v as u64
    }

    function external ircode heap_grow_over_max() -> u64 {
        heap_grow(17)
        return 1
    }

    function external ircode heap_grow_zero() -> u64 {
        heap_grow(0)
        return 1
    }

    // write ending exactly at the segment boundary succeeds
    function external ircode heap_write_boundary_ok() -> u64 {
        heap_grow(1)
        heap_write_x(254, "ab")
        var data = heap_read(254, 2)
        assert data == "ab"
        return 1
    }

    // u8-offset write crossing the segment end faults
    function external ircode heap_write_x_overflow() -> u64 {
        heap_grow(1)
        heap_write_x(255, "ab")
        return 1
    }

    // u16-offset write far past the grown heap faults (300 = 0x012C)
    function external ircode heap_write_xl_overflow() -> u64 {
        heap_grow(1)
        heap_write_xl(1, 44, "ab")
        return 1
    }
}
"#
    .to_string()
}

pub fn stack_raw_contract() -> String {
    r#"
use pragma 0.1.0

contract StackRawTest {
    function external ircode op_sqrt(n: u128) -> u128 {
        bytecode { GET 0 SQRT RET }
    }

    function external ircode op_sqrt_up(n: u128) -> u128 {
        bytecode { GET 0 SQRTUP RET }
    }

    // the u128max boundary value itself would not survive the u64 JSON
    // return channel, so the wrapper asserts it in-contract and returns a flag
    function external ircode sqrt_up_max_checked() -> u64 {
        assert this.op_sqrt_up(340282366920938463463374607431768211455 as u128) == 18446744073709551616 as u128
        return 1
    }

    // DUP duplicates the top, so a - a folds to zero
    function external ircode op_dup(a: u64) -> u64 {
        bytecode { GET 0 DUP SUB RET }
    }

    // DUPN 2 duplicates the top two items: [a, b] -> [a, b, a, b], and the
    // MUL MUL chain returns a * b * b = 12 for (3, 2)
    function external ircode op_dupn(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 DUPN 2 MUL MUL RET }
    }

    // INC adds an immediate in place on the stack top
    function external ircode op_inc(a: u64) -> u64 {
        bytecode { GET 0 INC 1 RET }
    }

    // DEC subtracts an immediate in place
    function external ircode op_dec(a: u64) -> u64 {
        bytecode { GET 0 DEC 1 RET }
    }

    // same immediates against u8 operands to pin the width-boundary faults
    function external ircode op_inc_u8(a: u8) -> u8 {
        bytecode { GET 0 INC 1 RET }
    }

    function external ircode op_dec_u8(a: u8) -> u8 {
        bytecode { GET 0 DEC 1 RET }
    }

    // BURN burns a fixed amount of gas then continues
    function external ircode op_burn(a: u64) -> u64 {
        bytecode { GET 0 BURN 0 10 RET }
    }

    // NOP does nothing between pushes
    function external ircode op_nop(a: u64) -> u64 {
        bytecode { GET 0 NOP RET }
    }

    // POP discards b and returns a
    function external ircode op_pop(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 POP RET }
    }

    // POPN 1 discards exactly one item
    function external ircode op_popn(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 POPN 1 RET }
    }

    // SWAP makes the subtraction b - a survive; without it a - b underflows
    function external ircode op_swap(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 SWAP SUB RET }
    }

    // ROLL0 rolls the top item to the top (a no-op), so [a, b] SUB is a - b;
    // (10, 3) -> 7. A swapping ROLL0 would underflow instead.
    function external ircode op_roll0_noop(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 ROLL0 SUB RET }
    }

    // XLG Eq on local[0] vs rhs b, folded to 1/0 through CHOOSE
    function external ircode op_xlg_eq(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XLG 64 P1 P0 CHOOSE RET }
    }

    // XLG Lt on local[0] vs rhs b (mark 6<<5 | 0)
    function external ircode op_xlg_lt(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XLG 192 P1 P0 CHOOSE RET }
    }

    // XLG Ge on local[0] vs rhs b (mark 5<<5 | 0)
    function external ircode op_xlg_ge(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XLG 160 P1 P0 CHOOSE RET }
    }

    // REV 3 reverses the top three; MUL then ADD pins the new order:
    // [c, b, a] -> b*a -> c + b*a = 11 for (1, 2, 9); unreversed would be 19
    function external ircode op_rev3(a: u64, b: u64, c: u64) -> u64 {
        bytecode { GET 0 GET 1 GET 2 REV 3 MUL ADD RET }
    }

    // ROLL 2 pulls the third item to the top: [a, b, c] -> [b, c, a]
    // SUB SUB = b - c + a = 16 for (10, 9, 3); unreversed would underflow
    function external ircode op_roll(a: u64, b: u64, c: u64) -> u64 {
        bytecode { GET 0 GET 1 GET 2 ROLL 2 SUB SUB RET }
    }

    // UNPACK as an explicit body op: a packed list overwrites locals 0..2 and
    // the ADD chain proves the layout (1+2+3 = 6 regardless of the arguments)
    function external ircode op_unpack_sum3(a: u64, b: u64, c: u64) -> u64 {
        bytecode { P1 P2 P3 P3 PACKLIST P0 UNPACK GET 0 GET 1 ADD GET 2 ADD RET }
    }
}
"#
    .to_string()
}

pub fn compound_assign_contract() -> String {
    r#"
use pragma 0.1.0

contract CompoundAssignTest {
    function external ircode compound_sub(a: u64, b: u64) -> u64 {
        var x = a
        x -= b
        return x
    }

    function external ircode compound_add_u8(a: u8, b: u8) -> u8 {
        var x = a
        x += b
        return x
    }

    function external ircode compound_sub_u8(a: u8, b: u8) -> u8 {
        var x = a
        x -= b
        return x
    }

    // runtime boundary the constant folder cannot pre-compute: 254 + 1
    function external ircode add_u8_runtime(a: u8, b: u8) -> u8 {
        return a + b
    }

    // runtime boundary the constant folder cannot pre-compute: 15 * 17
    function external ircode mul_u8_runtime(a: u8, b: u8) -> u8 {
        return a * b
    }

    function external ircode mul_u64_overflow(a: u64, b: u64) -> u64 {
        return a * b
    }

    function external ircode pow_u16_overflow(a: u16, b: u16) -> u16 {
        return a ** b
    }

    function external ircode pow_u32_overflow(a: u32, b: u32) -> u32 {
        return a ** b
    }

    function external ircode pow_u64_overflow(a: u64, b: u64) -> u64 {
        return a ** b
    }

    function external ircode sub_u16_underflow(a: u16, b: u16) -> u16 {
        return a - b
    }

    function external ircode add_u128_overflow(a: u128, b: u128) -> u128 {
        return a + b
    }

    function external ircode mul_u128_overflow(a: u128, b: u128) -> u128 {
        return a * b
    }
}
"#
    .to_string()
}

pub fn compo_deep_contract() -> String {
    r#"
use pragma 0.1.0

contract CompoDeepTest {
    // INSERT at idx == len appends at the end
    function external ircode insert_at_end_ok() -> u64 {
        var li = [10, 20]
        insert(li, 2, 30)
        assert li[2] == 30
        return 1
    }

    // INSERT at idx == len + 1 faults (off-by-one vs the == len success)
    function external ircode insert_past_end() -> u64 {
        var li = []
        insert(li, 1, 7)
        return 1
    }

    // REMOVE at idx == len faults (INSERT takes idx == len, REMOVE does not)
    function external ircode remove_at_len() -> u64 {
        var li = [1, 2, 3]
        remove(li, 3)
        return 1
    }

    // list ITEMGET at idx == len faults
    function external ircode itemget_at_len() -> u64 {
        var li = [1, 2, 3]
        var v = li[3]
        return v as u64
    }

    // map ITEMGET with a missing key faults
    function external ircode itemget_map_missing() -> u64 {
        var mp = map { "a": 1 }
        var v = mp["zz"]
        return v as u64
    }

    // list HASKEY out of range returns false instead of faulting
    function external ircode haskey_list_oor() -> u64 {
        var li = [1, 2, 3]
        if has_key(li, 5) {
            return 0
        }
        if !has_key(li, 2) {
            return 0
        }
        return 1
    }

    // KEYS / VALUES only accept maps
    function external ircode keys_on_list() -> u64 {
        var li = [1, 2]
        var ks = keys(li)
        return 1
    }

    function external ircode values_on_list() -> u64 {
        var li = [1, 2]
        var vs = values(li)
        return 1
    }

    function external ircode keys_on_tuple() -> u64 {
        var t = tuple { 1, 2 }
        var ks = keys(t)
        return 1
    }

    // MERGE with the same container object faults (self-alias)
    function external ircode merge_self_alias() -> u64 {
        var li = [1]
        merge(li, li)
        return 1
    }

    // MERGE across container kinds faults
    function external ircode merge_list_from_map() -> u64 {
        var li = [1]
        var mp = map { "a": 1 }
        merge(li, mp)
        return 1
    }

    // MERGE with a duplicate map key faults
    function external ircode merge_map_dup_key() -> u64 {
        var m1 = map { "a": 1 }
        var m2 = map { "a": 2 }
        merge(m1, m2)
        return 1
    }

    // merge doubling reaches exactly 128 items; one more append faults
    function external ircode merge_list_cap() -> u64 {
        var li = [0]
        var i = 0 as u64
        while i < 7 {
            merge(li, clone(li))
            i = i + 1
        }
        assert length(li) == 128
        append(li, 1)
        return 1
    }

    // a 128-key map rejects a new key but still overwrites present keys
    function external ircode map_cap_insert() -> u64 {
        var mp = map { }
        var i = 0 as u64
        while i < 128 {
            insert(mp, i, i)
            i = i + 1
        }
        insert(mp, 200, 1)
        return 1
    }

    function external ircode map_cap_overwrite_ok() -> u64 {
        var mp = map { }
        var i = 0 as u64
        while i < 128 {
            insert(mp, i, i)
            i = i + 1
        }
        insert(mp, 5, 99)
        assert mp[5] == 99
        return 1
    }

    function external ircode clear_ok() -> u64 {
        var li = [1, 2, 3]
        clear(li)
        assert length(li) == 0
        return 1
    }

    function external ircode clear_scalar() -> u64 {
        clear(5 as u64)
        return 1
    }

    // CLONE breaks aliasing: the copy mutates, the original does not
    function external ircode clone_alias_ok() -> u64 {
        var a = [1]
        var b = clone(a)
        append(b, 2)
        assert length(a) == 1
        assert length(b) == 2
        return 1
    }

    function external ircode clone_scalar() -> u64 {
        clone(5 as u64)
        return 1
    }

    function external ircode clone_tuple() -> u64 {
        clone(tuple { 1, 2 })
        return 1
    }

    // container equality is deep content equality
    function external ircode eq_content_ok() -> u64 {
        var l1 = [1, 2]
        var l2 = [1, 2]
        var ok = 0 as u64
        if l1 == l2 {
            ok = ok + 1
        }
        var m1 = map { "a": 1 }
        var m2 = map { "a": 1 }
        if m1 == m2 {
            ok = ok + 1
        }
        assert l1 != [1, 3]
        if ok == 2 {
            return 1
        }
        return 0
    }

    function external ircode take_first_map() -> u64 {
        var mp = map { "a": 1 }
        return take_first(mp) as u64
    }

    function external ircode length_scalar() -> u64 {
        return length(5 as u64) as u64
    }

    // UNPACK of a map passes the length check then faults on list access
    function external ircode unpack_map() -> u64 {
        var mp = map { "a": 1 }
        unpack(mp, 0)
        return 1
    }

    // UNPACK with fewer local slots than items faults (1 param = 1 slot)
    function external ircode unpack_locals_overflow(a: u64) -> u64 {
        unpack([1, 2, 3], 0)
        return 1
    }

    // a tuple holding a container item passes call boundaries
    function external ircode tuple_container_item_ok() -> u64 {
        var li = [7, 8]
        var t = tuple { li, 9 }
        assert length(t) == 2
        return 1
    }

    // a 33-item tuple exceeds the tuple cap
    function external ircode tuple_over_cap() -> u64 {
        var t = tuple { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33 }
        return length(t) as u64
    }

    // an empty bytes map key fails the key cast
    function external ircode map_key_empty() -> u64 {
        var mp = map { }
        insert(mp, "", 1)
        return 1
    }

    // ---- raw bytecode section: pack* count faults and type probes ----

    // The three dynamic-count probes exercise the bytecode VM at runtime.
    // VmIR requires a provable PACK arity, so spell out the original parameter
    // prelude and the instruction stream in a bytecode function.
    function external bytecode op_packlist_zero(a: u64) -> u64 {
        ALLOC 1 ROLL0 PUT 0 GET 0 PACKLIST RET
    }

    // PACKMAP with an odd item count faults
    function external ircode op_packmap_odd(a: u64) -> u64 {
        bytecode { P1 P2 P3 P3 PACKMAP RET }
    }

    // PACKMAP with a duplicate key faults (items a,b,a,c, count d)
    function external bytecode op_packmap_dup_key(a: u64, b: u64, c: u64, d: u64) -> u64 {
        ALLOC 4 ROLL0 P0 UNPACK GET 0 GET 1 GET 0 GET 2 GET 3 PACKMAP RET
    }

    function external bytecode op_packtuple_zero(a: u64) -> u64 {
        ALLOC 1 ROLL0 PUT 0 GET 0 PACKTUPLE RET
    }

    // SIZE on a container faults (scalars only)
    function external ircode op_size_on_list(a: u64) -> u64 {
        bytecode { NEWLIST SIZE RET }
    }

    // TLIST / TMAP type probes
    function external ircode op_tlist_true(a: u64) -> u64 {
        bytecode { NEWLIST TLIST P1 P0 CHOOSE RET }
    }

    function external ircode op_tlist_false(a: u64) -> u64 {
        bytecode { GET 0 TLIST P1 P0 CHOOSE RET }
    }

    function external ircode op_tmap_true(a: u64) -> u64 {
        bytecode { NEWMAP TMAP P1 P0 CHOOSE RET }
    }

    function external ircode op_tmap_false(a: u64) -> u64 {
        bytecode { GET 0 TMAP P1 P0 CHOOSE RET }
    }

    // a tuple is neither list nor map
    function external ircode op_tlist_on_tuple(a: u64) -> u64 {
        bytecode { P1 P2 P2 PACKTUPLE TLIST P1 P0 CHOOSE RET }
    }

    function external ircode op_tmap_on_tuple(a: u64) -> u64 {
        bytecode { P1 P2 P2 PACKTUPLE TMAP P1 P0 CHOOSE RET }
    }

    // INSERT with a Bool key fails the key cast
    function external ircode op_map_key_bool(a: u64) -> u64 {
        bytecode { NEWMAP P1 P1 EQ P1 INSERT RET }
    }
}
"#
    .to_string()
}

pub fn kv_deep_contract() -> String {
    let key129 = "k".repeat(129);
    let val63 = "v".repeat(63);
    r#"
use pragma 0.1.0

contract KvDeepTest {
    // ---- volatile tx-scope globals (GPUT/GGET) ----

    // uint keys share one slot across widths (minimal-width big-endian)
    function external ircode gkey_width_collision() -> u64 {
        global_put(1 as u8, 50 as u64)
        var v = global_get(1 as u64)
        assert v == 50
        return 1
    }

    // a uint key and a bytes key with identical bytes share a slot
    function external ircode gkey_bytes_uint_same_slot() -> u64 {
        global_put(97 as u8, 11 as u64)
        var v = global_get("a")
        assert v == 11
        return 1
    }

    // putting nil deletes the key
    function external ircode gdel_nil() -> u64 {
        global_put("gk", 1)
        global_put("gk", nil)
        assert global_get("gk") is nil
        return 1
    }

    function external ircode gkey_bool() -> u64 {
        global_put(true, 1)
        return 1
    }

    function external ircode gkey_nil() -> u64 {
        global_put(nil, 1)
        return 1
    }

    function external ircode gkey_empty() -> u64 {
        global_put("", 1)
        return 1
    }

    function external ircode gkey_too_long() -> u64 {
        global_put("__K129__", 1)
        return 1
    }

    function external ircode gval_compo() -> u64 {
        var li = [1, 2]
        global_put("gv2", li)
        return 1
    }

    // the 41st distinct key exceeds the 40-entry global cap
    function external ircode gcap_over() -> u64 {
        var i = 0 as u64
        while i < 41 {
            global_put(i, i)
            i = i + 1
        }
        return 1
    }

    // overwriting an existing key succeeds even with the map full
    function external ircode gcap_overwrite_ok() -> u64 {
        var i = 0 as u64
        while i < 40 {
            global_put(i, i)
            i = i + 1
        }
        global_put(0, 99)
        assert global_get(0) == 99
        return 1
    }

    // ---- per-contract memory (MPUT/MGET/MONCE/MTAKE/MPATCH) ----

    function external ircode monce_ok() -> u64 {
        memory_once("mk", 5)
        assert memory_get("mk") == 5
        return 1
    }

    function external ircode monce_twice() -> u64 {
        memory_once("mk2", 1)
        memory_once("mk2", 2)
        return 1
    }

    function external ircode mtake_ok() -> u64 {
        memory_put("tk", 7)
        var v = memory_take("tk")
        assert v == 7
        assert memory_get("tk") is nil
        return 1
    }

    function external ircode mtake_missing() -> u64 {
        var v = memory_take("nope-take")
        return 1
    }

    function external ircode mkey_bool() -> u64 {
        memory_put(true, 1)
        return 1
    }

    function external ircode mkey_nil() -> u64 {
        memory_put(nil, 1)
        return 1
    }

    function external ircode mkey_empty() -> u64 {
        memory_put("", 1)
        return 1
    }

    function external ircode mkey_too_long() -> u64 {
        memory_put("__K129__", 1)
        return 1
    }

    function external ircode mcap_over() -> u64 {
        var i = 0 as u64
        while i < 25 {
            memory_put(i, i)
            i = i + 1
        }
        return 1
    }

    function external ircode mcap_overwrite_ok() -> u64 {
        var i = 0 as u64
        while i < 24 {
            memory_put(i, i)
            i = i + 1
        }
        memory_put(0, 99)
        assert memory_get(0) == 99
        return 1
    }

    function external ircode mdel_nil() -> u64 {
        memory_put("dk", 1)
        memory_put("dk", nil)
        assert memory_get("dk") is nil
        return 1
    }

    // patches are (offset, delete_len, insert) triples: swap the first byte
    function external ircode mpatch_ok() -> u64 {
        memory_put("pk", "abcdef")
        memory_patch("pk", "abcdef", patches([0, 1, 88 as u8]))
        assert memory_get("pk") == "Xbcdef"
        return 1
    }

    function external ircode mpatch_mismatch() -> u64 {
        memory_put("pk2", "abcdef")
        memory_patch("pk2", "zzz", patches([0, 1, 88 as u8]))
        return 1
    }

    function external ircode mpatch_missing_key() -> u64 {
        memory_patch("nope-patch", "abc", patches([0, 1, 65 as u8]))
        return 1
    }

    function external ircode mpatch_expected_nonbytes() -> u64 {
        memory_put("ek", "abc")
        memory_patch("ek", 3 as u64, patches([0, 1, 65 as u8]))
        return 1
    }

    function external ircode mpatch_value_nonbytes() -> u64 {
        memory_put("nk", 7 as u64)
        memory_patch("nk", "x", patches([0, 1, 65 as u8]))
        return 1
    }

    // patches() list validation: length must be a multiple of 3
    function external ircode patches_len_not_mult3() -> u64 {
        var ps = patches([0, 1])
        return 1
    }

    // patches() offsets must be strictly increasing and non-overlapping
    function external ircode patches_overlap() -> u64 {
        var ps = patches([0, 1, 65 as u8, 0, 1, 66 as u8])
        return 1
    }

    // ---- status KV (SPUT/SGET) ----

    function external ircode status_roundtrip() -> u64 {
        status_put("sk", 7)
        var v = status_get("sk")
        assert v == 7
        return 1
    }

    function external ircode status_del_nil() -> u64 {
        status_put("sk2", 1)
        status_put("sk2", nil)
        assert status_get("sk2") is nil
        return 1
    }

    function external ircode status_key_too_long() -> u64 {
        status_put("__K129__", 1)
        return 1
    }

    // payload = keys + values over the whole status map; 64 + 64 == the cap
    function external ircode status_payload_at_cap() -> u64 {
        status_put("a", "__V63__")
        status_put("b", "__V63__")
        assert status_get("a") == "__V63__"
        return 1
    }

    function external ircode status_payload_over() -> u64 {
        status_put("a", "__V63__")
        status_put("b", "__V63__")
        status_put("c", "__V63__")
        return 1
    }

    // ---- rented storage (SNEW/SEDIT/SDEL/SRENT/SRECV/SLOAD/SSTAT/SPATCH) ----

    function external ircode snew_load_roundtrip() -> u64 {
        storage_new("rk", "rv", 100)
        var v = storage_load("rk")
        assert v == "rv"
        return 1
    }

    function external ircode snew_period_zero() -> u64 {
        storage_new("rz", 1, 0)
        return 1
    }

    function external ircode snew_period_over() -> u64 {
        storage_new("rm", 1, 30001)
        return 1
    }

    // SRENT and SRECV extend a live key's rent credits; the 30000-period max
    // success path is out of sandbox gas reach (documented in the test file)
    function external ircode srent_recv_ok() -> u64 {
        storage_new("rrk", "rv", 100)
        storage_rent("rrk", 100)
        storage_recv("rrk", 100)
        assert storage_load("rrk") == "rv"
        return 1
    }

    function external ircode snew_key_exists() -> u64 {
        storage_new("dup", 1, 100)
        storage_new("dup", 2, 100)
        return 1
    }

    function external ircode snew_nil_value() -> u64 {
        storage_new("rnil", nil, 100)
        return 1
    }

    function external ircode storage_key_too_long() -> u64 {
        storage_new("__K129__", 1, 100)
        return 1
    }

    function external ircode sedit_missing() -> u64 {
        storage_edit("never-edited", "v")
        return 1
    }

    function external ircode sedit_ok() -> u64 {
        storage_new("redt", "v1", 100)
        storage_edit("redt", "v2")
        assert storage_load("redt") == "v2"
        return 1
    }

    function external ircode srent_missing() -> u64 {
        storage_rent("never-rented", 100)
        return 1
    }

    function external ircode srecv_missing() -> u64 {
        storage_recv("never-received", 100)
        return 1
    }

    function external ircode sstat_absent() -> u64 {
        var st = storage_stat("nope-stat")
        assert st is nil
        return 1
    }

    function external ircode spatch_ok() -> u64 {
        storage_new("spk", "abcdef", 100)
        storage_patch("spk", "abcdef", patches([0, 1, 88 as u8]))
        assert storage_load("spk") == "Xbcdef"
        return 1
    }

    function external ircode spatch_mismatch() -> u64 {
        storage_new("spm", "abcdef", 100)
        storage_patch("spm", "zzz", patches([0, 1, 88 as u8]))
        return 1
    }
}
"#
    .replace("__K129__", &key129)
    .replace("__V63__", &val63)
}

pub fn local_raw_contract() -> String {
    r#"
use pragma 0.1.0

contract LocalRawTest {
    // GET past the allocated locals faults (1 param = 1 slot)
    function external ircode op_get_beyond(a: u64) -> u64 {
        bytecode { GET 1 RET }
    }

    // reading an allocated-but-unwritten slot yields nil, which fails the
    // declared u64 output cast
    function external ircode op_get_uninit_rettype(a: u64) -> u64 {
        bytecode { ALLOC 2 GET 1 RET }
    }

    // 1 param + 255 ALLOC == the 256-slot limit exactly
    function external ircode op_alloc_255_ok(a: u64) -> u64 {
        bytecode { ALLOC 255 PU8 9 RET }
    }

    function external ircode op_alloc_overflow(a: u64) -> u64 {
        bytecode { ALLOC 255 ALLOC 1 PU8 9 RET }
    }

    // PUTX pops value then idx (idx sits below the value on the stack)
    function external ircode op_putx_roundtrip(a: u64) -> u64 {
        bytecode { P0 GET 0 PUTX GET 0 RET }
    }

    function external ircode op_getx(a: u64) -> u64 {
        bytecode { P0 GETX RET }
    }

    function external ircode op_getx_unallocated(a: u64) -> u64 {
        bytecode { P3 GETX RET }
    }

    function external ircode op_putx_unallocated(a: u64) -> u64 {
        bytecode { P3 PU8 5 PUTX GET 0 RET }
    }

    // XOP: in-place local op= (op in the mark's high bits, idx in the low 6)
    function external ircode op_xop_add(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 0 GET 0 RET }
    }

    function external ircode op_xop_sub(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 64 GET 0 RET }
    }

    function external ircode op_xop_sub_underflow(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 64 GET 0 RET }
    }

    function external ircode op_xop_mul(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 128 GET 0 RET }
    }

    function external ircode op_xop_div(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 192 GET 0 RET }
    }

    function external ircode op_xop_div_zero(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XOP 192 GET 0 RET }
    }

    // u8 slot stays u8 in place: 250 + 10 overflows the slot's own width
    function external ircode op_xop_u8_overflow(a: u8, b: u8) -> u8 {
        bytecode { GET 1 XOP 0 GET 0 RET }
    }

    // XLG: local op rhs with the result replacing the rhs (op << 5 | idx).
    // And/Or are logical (truthiness) and produce a Bool, so the result goes
    // through CHOOSE to become a 0/1 uint.
    function external ircode op_xlg_and_true(a: u64) -> u64 {
        bytecode { GET 0 XLG 0 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_and_false(a: u64) -> u64 {
        bytecode { GET 0 XLG 0 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_or_true(a: u64) -> u64 {
        bytecode { GET 0 XLG 32 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_or_false(a: u64) -> u64 {
        bytecode { GET 0 XLG 32 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_eq_flag(a: u64) -> u64 {
        bytecode { GET 0 XLG 64 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_ge_flag(a: u64) -> u64 {
        bytecode { GET 0 XLG 160 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_lt_flag(a: u64) -> u64 {
        bytecode { GET 0 XLG 192 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_le_flag(a: u64) -> u64 {
        bytecode { GET 0 XLG 224 P1 P0 CHOOSE RET }
    }

    // ordered compare on a bytes local faults
    function external ircode op_xlg_ordered_bytes(a: bytes) -> u64 {
        bytecode { GET 0 XLG 128 P1 P0 CHOOSE RET }
    }

    // fixed GET0..GET3 opcodes read the first three slots
    function external ircode op_get_fixed3(a: u64, b: u64, c: u64) -> u64 {
        bytecode { GET0 GET1 ADD GET2 ADD RET }
    }
}
"#
    .to_string()
}

pub fn heap_deep_contract() -> String {
    r#"
use pragma 0.1.0

contract HeapDeepTest {
    // per-width typed reads round-trip the written bytes
    function external ircode heap_read_u8_ok() -> u64 {
        heap_grow(1)
        heap_write_x(5, "\xAB")
        var v = heap_read_uint(5)
        assert v == 171
        return 1
    }

    function external ircode heap_read_u16_ok() -> u64 {
        heap_grow(1)
        heap_write_x(10, "\x12\x34")
        var v = heap_read_uint(69)
        assert v == 4660
        return 1
    }

    function external ircode heap_read_u32_ok() -> u64 {
        heap_grow(1)
        heap_write_x(20, "\x11\x22\x33\x44")
        var v = heap_read_uint(133)
        assert v == 287454020
        return 1
    }

    // u128 read via the long form (uty 4 in the 3-bit type field)
    function external ircode heap_read_u128_ok() -> u64 {
        heap_grow(1)
        heap_write_x(0, "\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x2A")
        var v = heap_read_uint_long(128, 0)
        assert v == 42 as u128
        return 1
    }

    // uty 5..7 in the long mark is not a valid uint type
    function external ircode heap_read_ulong_bad_uty() -> u64 {
        heap_grow(1)
        var v = heap_read_uint_long(160, 0)
        return 1
    }

    // the last byte of a segment is readable one byte at a time
    function external ircode heap_read_last_byte_ok() -> u64 {
        heap_grow(1)
        heap_write_x(255, "\x2A")
        var data = heap_read(255, 1)
        assert data == "\x2A"
        return 1
    }

    // grow accumulates across calls: 16 + 8 segments = 6144 bytes, and the
    // top bytes of the grown heap round-trip (the full 64-segment heap and
    // its "out of heap" fault need ~15k resource gas, beyond the chain's
    // 6100-unit sandbox/tx budget, so they are unreachable under current
    // chain gas parameters)
    function external ircode heap_multi_grow_ok() -> u64 {
        heap_grow(16)
        heap_grow(8)
        heap_write_xl(23, 252, "abcd")
        var data = heap_read(6140, 4)
        assert data == "abcd"
        return 1
    }

    // heap_read extracts its window length as u16: non-uint operands fault
    function external ircode heap_read_len_non_uint() -> u64 {
        heap_grow(1)
        var data = heap_read(0, "ab")
        return 1
    }

    function external ircode heap_write_non_scalar() -> u64 {
        heap_grow(1)
        var li = [1, 2]
        heap_write_x(0, li)
        return 1
    }
}
"#
    .to_string()
}

pub fn log_edge_contract() -> String {
    r#"
use pragma 0.1.0

contract LogEdgeTest {
    // doubles "L" up to 1280 bytes; tail lands on 632 bytes (512+64+32+16+8)
    function external ircode log_cap_exact() -> u64 {
        var s1 = "L"
        var s2 = s1 ++ s1
        var s4 = s2 ++ s2
        var s8 = s4 ++ s4
        var s16 = s8 ++ s8
        var s32 = s16 ++ s16
        var s64 = s32 ++ s32
        var s128 = s64 ++ s64
        var s256 = s128 ++ s128
        var s512 = s256 ++ s256
        var s1024 = s512 ++ s512
        var big = s1024 ++ s256
        var tail = s512 ++ s64 ++ s32 ++ s16 ++ s8
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", tail)
        return 0
    }

    // the 8th 1281-byte log exceeds the 9600-byte context budget
    function external ircode log_cap_over() -> u64 {
        var s1 = "L"
        var s2 = s1 ++ s1
        var s4 = s2 ++ s2
        var s8 = s4 ++ s4
        var s16 = s8 ++ s8
        var s32 = s16 ++ s16
        var s64 = s32 ++ s32
        var s128 = s64 ++ s64
        var s256 = s128 ++ s128
        var s512 = s256 ++ s256
        var s1024 = s512 ++ s512
        var big = s1024 ++ s256
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        log("t", big)
        return 0
    }

    // LOG1 items must be scalars
    function external ircode op_log_nonscalar(a: u64) -> u64 {
        bytecode { NEWLIST P1 LOG1 PU8 9 RET }
    }
}
"#
    .to_string()
}

pub fn math_edge_contract() -> String {
    r#"
use pragma 0.1.0

contract MathEdgeTest {
    function external ircode add_mod_ok() -> u64 {
        return add_mod(10 as u64, 7 as u64, 12 as u64)
    }

    // (m-1 % m + 5) % m wraps without overflow: lhs 5, rhs 5, gap 5 -> 0
    function external ircode add_mod_wrap() -> u64 {
        return add_mod(18446744073709551615 as u64, 5 as u64, 10 as u64)
    }

    function external ircode mul_mod_ok() -> u64 {
        return mul_mod(7 as u64, 8 as u64, 6 as u64)
    }

    // (2^64) % 1000 through the u128 intermediate: 18446744073709551616 -> 616
    function external ircode mul_mod_big() -> u64 {
        return mul_mod(4294967296 as u64, 4294967296 as u64, 1000 as u64)
    }

    function external ircode mul_add_ok() -> u64 {
        return mul_add(6 as u64, 7 as u64, 5 as u64)
    }

    function external ircode mul_sub_ok() -> u64 {
        return mul_sub(6 as u64, 7 as u64, 5 as u64)
    }

    function external ircode div_up_ok() -> u64 {
        assert div_up(10 as u64, 3 as u64) == 4
        assert div_up(9 as u64, 3 as u64) == 3
        return 1
    }

    function external ircode div_exact_ok() -> u64 {
        return div_exact_op(10 as u64, 2 as u64)
    }

    function external ircode max_min_ok() -> u64 {
        assert max(3 as u64, 9 as u64) == 9
        assert min(3 as u64, 9 as u64) == 3
        assert max(5 as u64, 5 as u64) == 5
        return 1
    }

    // max/min extract to u128, so cross-width operands compare numerically
    function external ircode max_cross_width() -> u64 {
        return max(5 as u8, 7 as u64)
    }

    function external ircode clamp_ok() -> u64 {
        assert clamp(5 as u64, 1 as u64, 10 as u64) == 5
        assert clamp(0 as u64, 1 as u64, 10 as u64) == 1
        assert clamp(99 as u64, 1 as u64, 10 as u64) == 10
        assert clamp(1 as u64, 1 as u64, 10 as u64) == 1
        assert clamp(10 as u64, 1 as u64, 10 as u64) == 10
        return 1
    }

    function external ircode abs_diff_ok() -> u64 {
        assert abs_diff(3 as u64, 10 as u64) == 7
        assert abs_diff(10 as u64, 3 as u64) == 7
        assert abs_diff(0 as u8, 255 as u8) == 255
        return 1
    }

    // increase/decrease take the u8 immediate FIRST: increase(imm, value)
    function external ircode increase_ok() -> u64 {
        return increase(3, 5 as u64)
    }

    function external ircode decrease_ok() -> u64 {
        return decrease(3, 5 as u64)
    }

    function external ircode pow_zero_ok() -> u64 {
        assert 0 as u64 ** 0 as u64 == 1
        assert 5 as u64 ** 0 as u64 == 1
        return 1
    }

    function external ircode add_mod_zero_mod(a: u64, b: u64, m: u64) -> u64 {
        return add_mod(a, b, m)
    }

    function external ircode mul_add_wide(a: u64, b: u64, c: u64) -> u64 {
        return mul_add(a, b, c)
    }

    function external ircode mul_sub_underflow(a: u64, b: u64, c: u64) -> u64 {
        return mul_sub(a, b, c)
    }

    function external ircode div_up_zero(a: u64, b: u64) -> u64 {
        return div_up(a, b)
    }

    function external ircode div_exact_rem(a: u64, b: u64) -> u64 {
        return div_exact_op(a, b)
    }

    function external ircode clamp_inverted(x: u64, lo: u64, hi: u64) -> u64 {
        return clamp(x, lo, hi)
    }

    function external ircode increase_u64max(a: u64) -> u64 {
        return increase(1, a)
    }

    function external ircode increase_u8ovf(a: u8) -> u64 {
        return increase(10, a)
    }
}
"#
    .to_string()
}

pub fn ascii_edge_contract() -> String {
    r#"
use pragma 0.1.0

contract AsciiEdgeTest {
    // classes: 1 alnum, 2 ident, 3 dec, 4 hex, 5 base58, 6 lower, 7 upper
    // text flags: 1 trim, 2 allow empty, 4 dash as empty, 8 lower, 16 upper

    function external ircode validate_ok() -> u64 {
        var r = ascii_validate_transform(3, 0, "123")
        assert r[0] == 0
        assert r[1] == "123"
        return 1
    }

    function external ircode validate_invalid_char() -> u64 {
        var r = ascii_validate_transform(3, 0, "12a")
        assert r[0] == 2
        assert r[1] == ""
        return 1
    }

    function external ircode validate_to_upper() -> u64 {
        var r = ascii_validate_transform(6, 16, "abc")
        assert r[0] == 0
        assert r[1] == "ABC"
        return 1
    }

    function external ircode validate_trim() -> u64 {
        var r = ascii_validate_transform(3, 1, " 42 ")
        assert r[0] == 0
        assert r[1] == "42"
        return 1
    }

    function external ircode validate_empty_allow() -> u64 {
        var r = ascii_validate_transform(3, 2, "")
        assert r[0] == 0
        assert r[1] == ""
        return 1
    }

    function external ircode validate_empty_reject() -> u64 {
        var r = ascii_validate_transform(3, 0, "")
        assert r[0] == 3
        return 1
    }

    function external ircode validate_dash_allow() -> u64 {
        var r = ascii_validate_transform(3, 4, "-")
        assert r[0] == 0
        return 1
    }

    function external ircode validate_dash_reject() -> u64 {
        var r = ascii_validate_transform(3, 0, "-")
        assert r[0] == 2
        return 1
    }

    // dec unit masks: 1 x100, 2 x1e3, 4 x1e6, 8 x1e9, 16 x1e12
    // dec flags: 1 trim, 2 empty as zero, 4 dash as zero, 8 case fold

    function external ircode dec_unit_plain() -> u64 {
        var r = ascii_u128_dec_unit(0, 0, "12345")
        assert r[0] == 0
        assert r[1] == 12345 as u128
        return 1
    }

    function external ircode dec_unit_k() -> u64 {
        var r = ascii_u128_dec_unit(2, 0, "5k")
        assert r[0] == 0
        assert r[1] == 5000 as u128
        return 1
    }

    function external ircode dec_unit_k_upper() -> u64 {
        var r = ascii_u128_dec_unit(2, 8, "5K")
        assert r[0] == 0
        assert r[1] == 5000 as u128
        return 1
    }

    function external ircode dec_unit_h() -> u64 {
        var r = ascii_u128_dec_unit(1, 0, "3h")
        assert r[1] == 300 as u128
        return 1
    }

    function external ircode dec_unit_trim() -> u64 {
        var r = ascii_u128_dec_unit(0, 1, " 99 ")
        assert r[1] == 99 as u128
        return 1
    }

    function external ircode dec_unit_format_err() -> u64 {
        var r = ascii_u128_dec_unit(0, 0, "12x")
        assert r[0] == 1
        return 1
    }

    function external ircode dec_unit_empty_reject() -> u64 {
        var r = ascii_u128_dec_unit(0, 0, "")
        assert r[0] == 3
        return 1
    }

    function external ircode hex_ok() -> u64 {
        var r = ascii_hex_lower("ABC123")
        assert r[0] == 0
        assert r[1] == "abc123"
        return 1
    }

    function external ircode hex_odd_len() -> u64 {
        var r = ascii_hex_lower("ABC")
        assert r[0] == 6
        return 1
    }

    function external ircode hex_invalid_char() -> u64 {
        var r = ascii_hex_lower("GH")
        assert r[0] == 2
        return 1
    }

    function external ircode base58_ok() -> u64 {
        var r = ascii_base58_validate_or_echo("rStUVw")
        assert r[0] == 0
        assert r[1] == "rStUVw"
        return 1
    }

    // base58 excludes 0, O, I and l
    function external ircode base58_invalid_char() -> u64 {
        var r = ascii_base58_validate_or_echo("abc0")
        assert r[0] == 2
        return 1
    }

    // kv parse: (open, kv_sep, pair_sep, close, key_class, value_class, flags, doc)
    // kv flags: 1 outer ws, 2 inner ws, 4 empty doc, 8 quoted value, 16 lower keys, 32 lower values

    function external ircode kv_ok() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 0, "[a=1&b=2]")
        assert r[0] == 0
        var m = r[1]
        assert m["a"] == "1"
        assert m["b"] == "2"
        return 1
    }

    function external ircode kv_lower_keys() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 16, "[A=1]")
        assert r[0] == 0
        var m = r[1]
        assert m["a"] == "1"
        return 1
    }

    function external ircode kv_format_err() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 0, "[a=1")
        assert r[0] == 1
        return 1
    }

    function external ircode kv_dup_key() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 0, "[a=1&a=2]")
        assert r[0] == 4
        return 1
    }

    function external ircode kv_empty_doc_reject() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 0, "[]")
        assert r[0] == 3
        return 1
    }

    function external ircode kv_empty_doc_allow() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 93, 2, 3, 4, "[]")
        assert r[0] == 0
        return 1
    }

    // ---- policy mistakes are hard faults ----

    function external ircode dec_unit_unknown_mask() -> u64 {
        var r = ascii_u128_dec_unit(32, 0, "1")
        return 1
    }

    function external ircode kv_zero_delim() -> u64 {
        var r = ascii_parse_flat_kv(0, 61, 44, 93, 2, 3, 0, "[a=1]")
        return 1
    }

    function external ircode kv_same_delim() -> u64 {
        var r = ascii_parse_flat_kv(91, 61, 38, 91, 2, 3, 0, "[a=1)")
        return 1
    }

    // open delimiter '1' matches the decimal key class
    function external ircode kv_delim_in_class() -> u64 {
        var r = ascii_parse_flat_kv(49, 61, 44, 93, 3, 3, 0, "x")
        return 1
    }
}
"#
    .to_string()
}

pub fn raw_misc_contract() -> String {
    r#"
use pragma 0.1.0

contract RawMiscTest {
    function external ircode op_pnil_isnil(a: u64) -> u64 {
        bytecode { PNIL TNIL P1 P0 CHOOSE RET }
    }

    function external ircode op_pnbuf_size(a: u64) -> u64 {
        bytecode { PNBUF SIZE RET }
    }

    function external ircode op_ptrue(a: u64) -> u64 {
        bytecode { PTRUE P1 P0 CHOOSE RET }
    }

    function external ircode op_pfalse(a: u64) -> u64 {
        bytecode { PFALSE P1 P0 CHOOSE RET }
    }

    function external ircode op_bool_eq(a: u64) -> u64 {
        bytecode { PTRUE PTRUE EQ P1 P0 CHOOSE RET }
    }

    function external ircode op_bool_neq(a: u64) -> u64 {
        bytecode { PTRUE PFALSE NEQ P1 P0 CHOOSE RET }
    }

    // JOIN of three empty buffers is an empty buffer (string literals cannot
    // appear in bytecode bodies, so the empty case pins the join path)
    function external ircode op_join3_empty(a: u64) -> u64 {
        bytecode { PNBUF PNBUF PNBUF JOIN 3 SIZE RET }
    }

    // REV 2 swaps the top two: stack [a, b] becomes [b, a], top returns a
    function external ircode op_rev2(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 REV 2 RET }
    }

    function external ircode op_rev4(a: u64, b: u64, c: u64, d: u64) -> u64 {
        bytecode { GET 0 GET 1 GET 2 GET 3 REV 4 RET }
    }

    // XLG not-equal (mark 96 = op 3 << 5)
    function external ircode op_xlg_ne_true(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XLG 96 P1 P0 CHOOSE RET }
    }

    function external ircode op_xlg_ne_false(a: u64, b: u64) -> u64 {
        bytecode { GET 1 XLG 96 P1 P0 CHOOSE RET }
    }

    // CHOOSE accepts a uint condition via truthiness
    function external ircode op_choose_uint_cond(a: u64, b: u64) -> u64 {
        bytecode { GET 0 GET 1 P0 CHOOSE RET }
    }

    // NOT on a uint is truthiness negation yielding a Bool
    function external ircode op_not_uint(a: u64) -> u64 {
        bytecode { GET 0 NOT P1 P0 CHOOSE RET }
    }

    // type_id numbering: Nil 0, Bool 1, U8 2, U16 3, U32 4, U64 5, U128 6
    function external ircode tid_uints() -> u64 {
        assert type_id(1 as u8) == 2
        assert type_id(1 as u16) == 3
        assert type_id(1 as u32) == 4
        assert type_id(1 as u64) == 5
        assert type_id(1 as u128) == 6
        return 1
    }

    // Bytes 8, Address 9, Tuple 13, Compo 14 (list and map share the id)
    function external ircode tid_others() -> u64 {
        assert type_id(nil) == 0
        assert type_id(1 as u64 == 1 as u64) == 1
        assert type_id("ab") == 8
        assert type_id(context_address()) == 9
        assert type_id(tuple { 1, 2 }) == 13
        assert type_id([1]) == 14
        assert type_id(map { 1: 2 }) == 14
        return 1
    }

    function external ircode choose_fitsh() -> u64 {
        assert choose(5, 1, 0) == 1
        assert choose(0, 1, 0) == 0
        assert choose(1, 7 as u8, 9 as u64) == 7
        return 1
    }

    function external ircode not_fitsh() -> u64 {
        var b = !5 as u64
        assert !b
        var c = !(0 as u64)
        assert c
        return 1
    }
}
"#
    .to_string()
}

// --- moved verbatim from contracts/log_api.rs

pub fn log_api_contract() -> String {
    include_str!("log_api.fitsh").to_string()
}

// --- moved verbatim from contracts/string_map_parser.rs

pub fn string_map_parser_contract() -> String {
    include_str!("string_map_parser.fitsh").to_string()
}

pub fn string_map_parser_harness_contract() -> String {
    r#"pragma fitsh 1.0.0

contract StringMapParserHarness {
    library [
        Parser: {{StringMapParser}}
    ]

    function external ircode parse_single_ok(data: bytes) -> u64 {
        var doc = Parser::parse(data)
        assert doc["1"] == "idkey123"
        assert length(keys(doc)) == 1
        return 0
    }

    function external ircode parse_multi_ok(data: bytes) -> u64 {
        var doc = Parser::parse(data)
        assert doc["1"] == "idkey123"
        assert doc["user_2"] == "abc_123"
        assert doc["Z9"] == "k_0"
        assert length(keys(doc)) == 3
        return 0
    }

    function external ircode parse_empty_ok(data: bytes) -> u64 {
        var doc = Parser::parse(data)
        assert length(keys(doc)) == 0
        return 0
    }

    function external ircode parse_errno(data: bytes) -> u64 {
        var doc = Parser::parse(data)
        if has_key(doc, "errno") {
            return doc["errno"] as u64
        }
        return 0
    }
}
"#
    .to_string()
}

// --- moved verbatim from contracts/vm_recent.rs

pub fn vm_recent_contract() -> String {
    include_str!("vm_recent.fitsh").to_string()
}

// --- moved verbatim from contracts/vm_surface.rs

pub fn vm_amount_unit_contract() -> String {
    include_str!("vm_amount_unit.fitsh").to_string()
}

pub fn vm_volatile_contract() -> String {
    include_str!("vm_volatile.fitsh").to_string()
}

pub fn vm_ir_ops_contract() -> String {
    include_str!("vm_ir_ops.fitsh").to_string()
}

pub fn vm_tx_meta_contract(main: &str, outsider: &str, stranger: &str, author: &str) -> String {
    include_str!("vm_tx_meta.fitsh")
        .replace("{outsider}", outsider)
        .replace("{stranger}", stranger)
        .replace("{author}", author)
        .replace("{main}", main)
}

pub fn vm_hash_buf_contract() -> String {
    include_str!("vm_hash_buf.fitsh").to_string()
}

pub fn vm_guards_contract() -> String {
    include_str!("vm_guards.fitsh").to_string()
}

pub fn vm_fungible_view_contract(fresh: &str) -> String {
    include_str!("vm_fungible_view.fitsh").replace("{fresh}", fresh)
}

pub fn vm_intent_flat_contract() -> String {
    include_str!("vm_intent_flat.fitsh").to_string()
}

pub fn vm_intent_ops_contract() -> String {
    include_str!("vm_intent_ops.fitsh").to_string()
}
