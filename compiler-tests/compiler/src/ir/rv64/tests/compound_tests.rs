//! A typed compound assignment and its serialized representation must produce
//! the same kernel, including read/write ordering in the register allocator.
use super::super::*;
use super::helpers::{compile, exec_ir_mode};
use crate::ir::{FitExt, lower_body as lower_vm};
use crate::rt::LxOp;

fn compare(source: &str, expected: &[u8], local: bool) {
    let (typed, _) = compile(source);
    let mut assignments = Vec::new();
    for node in typed.iter() {
        let op = match node.as_ref() {
            FitIR::Ext(FitExt::LocalUpdate(update)) => {
                assert!(local);
                assert_eq!(update.slot, 64);
                update.op
            }
            FitIR::Ext(FitExt::ItemUpdate(update)) => {
                assert!(!local);
                update.op
            }
            _ => continue,
        };
        assert!(!node.return_value());
        assignments.push(op);
    }
    assert_eq!(assignments, [LxOp::Add, LxOp::Mul, LxOp::Sub, LxOp::Div]);
    let wire = lower_vm(&typed).unwrap();
    let lifted = wire.lift().into_array().expect("expected program block");
    assert_eq!(lifted.len(), typed.len());
    for (before, after) in typed.iter().zip(lifted.iter()) {
        assert_eq!(
            stmt_walk_count(before, &crate::test_address_policy()),
            stmt_walk_count(after, &crate::test_address_policy())
        );
    }
    for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let native = lower_body_mode(&typed, false, mode, &crate::test_address_policy()).unwrap();
        let reconstructed =
            lower_body_mode(&lifted, false, mode, &crate::test_address_policy()).unwrap();
        assert_eq!(native.code, reconstructed.code, "{mode:?}");
        assert_eq!(native.pool, reconstructed.pool);
        assert_eq!(exec_ir_mode(&typed, None, mode).result.unwrap(), expected);
    }
}

#[test]
fn indexed_assignment_matches_lifted_vm_ir() {
    compare(
        "var l = [10u64, 20u64]
             var i = 1
             var n = 7u64
             l[i] += n
             l[i] *= 3u64
             l[i] -= 1u64
             l[i] /= 4u64
             return (l[i] + n) as bytes",
        &27u64.to_be_bytes(),
        false,
    );
}

#[test]
fn high_slot_assignment_matches_lifted_vm_ir() {
    let mut source = (0..64)
        .map(|i| format!("var v{i} = {i}u64\n"))
        .collect::<String>();
    source.push_str(
        "var x = 18446744073709551615u128
                     x += 7u128
                     x *= 6u128
                     x -= 3u128
                     x /= 3u128
                     return x as bytes",
    );
    let expected = ((u128::from(u64::MAX) + 7) * 6 - 3) / 3;
    compare(&source, &expected.to_be_bytes(), true);
}

#[test]
fn invalid_assignment_opcodes_cannot_enter_typed_updates_or_raw_fragments() {
    use crate::lang::compound::*;
    // Typed updates only store LxOp. Check the conversion boundary and both
    // fragment readers, including malformed inputs from lifted VM code.
    for byte in 0..=u8::MAX {
        let expected = match Bytecode::try_from_u8(byte) {
            Ok(Bytecode::ADD) => Some(LxOp::Add),
            Ok(Bytecode::SUB) => Some(LxOp::Sub),
            Ok(Bytecode::MUL) => Some(LxOp::Mul),
            Ok(Bytecode::DIV) => Some(LxOp::Div),
            _ => None,
        };
        if let Ok(op) = Bytecode::try_from_u8(byte) {
            assert_eq!(assignment_op(op), expected);
            assert!(local_compound_raw(op, 63).is_none());
            assert_eq!(local_compound_raw(op, 64).is_some(), expected.is_some());
            assert_eq!(item_compound_raw(op).is_some(), expected.is_some());
        }
        let mut local = local_compound_raw(Bytecode::ADD, 64).unwrap();
        local[3] = byte;
        assert_eq!(
            local_compound_parts(&local),
            expected.map(|op| (64, op.bytecode()))
        );
        let mut item = item_compound_raw(Bytecode::ADD).unwrap();
        item[5] = byte;
        assert_eq!(item_compound_op(&item), expected.map(LxOp::bytecode));
    }
}

#[test]
fn compound_write_width_is_independent_of_slot_encoding() {
    for slot in [63, 64, 100] {
        for (body, expected) in [
            (
                "18446744073709551615u128
                 var rhs = 7u8
                 x += rhs
                 x *= 6u16
                 x -= 3u32
                 x /= 3u64
                 return x as bytes",
                (((u128::from(u64::MAX) + 7) * 6 - 3) / 3)
                    .to_be_bytes()
                    .to_vec(),
            ),
            // A narrow RHS does not land a second width on a wider slot.
            // The following shift observes that slot's width.
            (
                "129u64
                 x += 1u8
                 return (x << 8) as bytes",
                (130u64 << 8).to_be_bytes().to_vec(),
            ),
            // Compound growth updates the runtime width shadow once and
            // a later narrower operand cannot shrink it.
            (
                "1u8
                 x += 256u16
                 x *= 2u8
                 return x as bytes",
                514u16.to_be_bytes().to_vec(),
            ),
        ] {
            let typed = crate::lang::lang_to_irnode(
                &format!("var x ${slot} = {body}"),
                &crate::test_address_policy(),
            )
            .unwrap();
            let vm = lower_vm(&typed).unwrap();
            let code = hvm_codegen::codegen(&vm).unwrap();
            let crate::Value::Bytes(bytes) = crate::test_vm::sandbox(code, None).unwrap() else {
                panic!("expected HVM bytes");
            };
            assert_eq!(bytes, expected);
            let lifted = vm.lift().into_array().expect("expected program block");
            for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
                for ir in [&typed, &lifted] {
                    assert_eq!(
                        exec_ir_mode(ir, None, mode).result.unwrap(),
                        bytes,
                        "{mode:?} slot {slot}: {body}"
                    );
                }
            }
        }
    }
}

#[test]
fn ordinary_mixed_stores_still_reject_at_both_slot_widths() {
    for slot in [63, 64] {
        let (ir, _) = compile(&format!(
            "var x ${slot} = 1u128
             x += 1u8
             x = 3u64
             return x as bytes"
        ));
        for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            assert!(lower_body_mode(&ir, false, mode, &crate::test_address_policy()).is_err());
        }
    }
}

// A list held in an untyped local is an existing distinction between RV64
// encodings. Compact XOP evaluates an integer RHS and then faults on the old
// list. Wide GET/SWAP/op/PUT is rejected during planning. Both source and
// lifted instructions must retain that distinction, including fault order.
#[test]
fn local_list_compound_keeps_admission_and_runtime_fault_order() {
    for slot in [63, 64] {
        for (rhs, exit) in [("1u64", 71), ("10u64 / divisor", 90)] {
            let (typed, _) = compile(&format!(
                "var divisor = 0u64
                 var l ${slot} = [1u64]
                 l += {rhs}
                 return 0x00"
            ));
            let update = typed.iter().find_map(|n| n.as_local_update()).unwrap();
            assert_eq!(update.slot, slot);
            let lifted = lower_vm(&typed)
                .unwrap()
                .lift()
                .into_array()
                .expect("expected program block");
            for ir in [&typed, &lifted] {
                for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
                    if slot == 63 {
                        let exec = exec_ir_mode(ir, None, mode);
                        assert!(exec.result.is_err());
                        assert_eq!(exec.exit_code, exit);
                    } else {
                        let Err(err) =
                            lower_body_mode(ir, false, mode, &crate::test_address_policy())
                        else {
                            panic!("wide list update unexpectedly accepted")
                        };
                        assert!(err.to_string().contains("slot 64 holds a list"), "{err}");
                    }
                }
            }
        }
    }
}
