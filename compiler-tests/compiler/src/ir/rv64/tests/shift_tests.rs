use super::super::*;
use super::helpers::{compile_with_input, exec_ir_mode};
use crate::ir::{push_num, push_single};

fn check(body: &str, input: &[u8], expected: Result<&[u8], u64>) {
    let (ir, _) = compile_with_input(body);
    for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let exec = exec_ir_mode(&ir, Some(input), mode);
        let result = exec.result.as_deref().map_err(|_| exec.exit_code);
        assert_eq!(result, expected, "{mode:?} input={input:?}\n{body}");
    }
}

#[test]
fn dynamic_amount_never_changes_result_width() {
    for w in [8u8, 16, 32, 64, 128] {
        for amount_w in [8, 64, 128] {
            let vars =
                format!("var x = byte(data, 0) as u{w}\nvar n = byte(data, 1) as u{amount_w}");
            let left = format!("{vars}\nvar y = x << n\nreturn y as bytes");
            let right = format!("{vars}\nreturn (x >> n) as bytes");
            let start = 16 - usize::from(w / 8);
            let high_bit = (1u128 << (w - 1)).to_be_bytes();
            check(&left, &[3, w - 1], Ok(&high_bit[start..]));
            check(&right, &[255, 1], Ok(&127u128.to_be_bytes()[start..]));
            check(&left, &[0, w], Err(90));
            check(&right, &[255, w], Err(90));
        }
    }
}

#[test]
fn wide_immediates_keep_narrow_results_and_faults() {
    check("return (byte(data, 0) << 1u64) as bytes", &[129], Ok(&[2]));
    check(
        "return (byte(data, 0) >> 1u128) as bytes",
        &[129],
        Ok(&[64]),
    );
    check("return (byte(data, 0) << 8u128) as bytes", &[1], Err(90));
    check("return (byte(data, 0) >> 8u16) as bytes", &[1], Err(90));
}

// Exercise the backend fold directly. The parser normally folds these
// pairs before lowering. Widen the result so a final byte store cannot
// accidentally mask an incorrect fold.
#[test]
fn raw_ir_literal_pair_folds_at_the_left_width() {
    use Bytecode::*;
    for (subx, suby) in [
        (push_num(129), push_single(CU64, push_num(1))),
        (push_num(129), push_single(CU128, push_num(1))),
    ] {
        let shift = crate::ir::boxed(IRNodeDouble {
            inst: BSHL,
            subx,
            suby,
        });
        let mut ir = IRNodeArray::new_list();
        ir.subs.push(push_single(
            RET,
            push_single(CBYTES, push_single(CU64, shift)),
        ));
        for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            let exec = exec_ir_mode(&ir, None, mode);
            assert_eq!(exec.result.unwrap(), 2u64.to_be_bytes());
        }
    }
}

#[test]
fn named_shift_operands_use_the_left_width_after_source_finalization() {
    for source in [
        "const VALUE = 129 return ((VALUE << 1u64) as u64) as bytes",
        "const VALUE = 1u128 return ((129 << VALUE) as u64) as bytes",
    ] {
        let (body, _) = super::helpers::compile(source);
        let lifted = crate::ir::lower_body(&body)
            .unwrap()
            .lift()
            .into_array()
            .unwrap();
        for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            for tree in [&body, &lifted] {
                let result = exec_ir_mode(tree, None, mode).result.unwrap();
                assert_eq!(result, 2u64.to_be_bytes(), "{mode:?}: {source}");
            }
        }
    }
}

#[test]
fn amount_high_word_must_be_zero() {
    for op in ["<<", ">>"] {
        let literal = format!("return (byte(data, 0) {op} 18446744073709551617u128) as bytes");
        check(&literal, &[1], Err(90));
        for w in [8, 64, 128] {
            let body = format!("return (3u{w} {op} (data as u128)) as bytes");
            check(&body, &((1u128 << 64) + 1).to_be_bytes(), Err(90));
        }
    }
}

#[test]
fn little_endian_fusion_requires_widening_before_the_shift() {
    let input = &[0x12, 0x34];
    check(
        "return (byte(data, 0) | (byte(data, 1) << 8u64)) as bytes",
        input,
        Err(90),
    );
    check(
        "var x = byte(data, 0)\nx = x | (byte(data, 1) << 8u64)\nreturn x as bytes",
        input,
        Err(90),
    );
    check(
        "return (byte(data, 0) | ((byte(data, 1) as u64) << 8u8)) as bytes",
        input,
        Ok(&0x3412u64.to_be_bytes()),
    );
}

#[test]
fn only_width_sensitive_reads_of_mixed_slots_reject() {
    let vars = "var x = byte(data, 0)\nif size(data) > 1 { x = 1u64 }";
    for expr in ["x << 1u64", "x >> 8u64", "y << 1u128"] {
        let body = format!("{vars}\nvar y = x\nreturn (({expr}) as u64) as bytes");
        let (ir, _) = compile_with_input(&body);
        let err = lower_body_with_input(&ir, true, &crate::test_address_policy())
            .err()
            .expect("mixed lhs");
        assert!(err.to_string().contains("mixes sub-128 static widths"));
    }
    for (expr, want) in [
        ("2u8 >> x", 1u64),
        ("x >> 1u64", 0),
        ("(x as u64) >> 1u64", 0),
    ] {
        let body = format!("{vars}\nreturn (({expr}) as u64) as bytes");
        check(&body, &[1], Ok(&want.to_be_bytes()));
    }
}
