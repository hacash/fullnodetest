#![cfg(feature = "program")]
use vmwire::rt::{
    bytecode::decode_instruction,
    verify::{verify_bytecodes, verify_ir_bytecodes_with_actions, StackShape, VerifyEntryStack},
    Bytecode::*,
};

#[test]
fn only_vmir_preserves_pack_counts_across_nop_and_roll0() {
    for op in [NOP, ROLL0] {
        let bytes = [P2 as u8, P1 as u8, op as u8, PACKTUPLE as u8];
        let mut raw = StackShape::new(VerifyEntryStack::Empty);
        let mut ir = StackShape::exact(0).unwrap();
        for pc in 0..bytes.len() {
            let ins = decode_instruction(&bytes, pc).unwrap();
            assert_eq!(raw.step(ins).unwrap(), pc != 3);
            assert!(ir.step_ir(ins).unwrap());
        }
        assert_eq!(ir.height(), Some(1));
    }
}

#[test]
fn widening_is_checked_before_shared_height_arithmetic() {
    assert!(StackShape::exact(usize::MAX).is_err());
    let dupn = decode_instruction(&[0x41, 255], 0).unwrap();
    let mut state = StackShape::exact(255).unwrap();
    assert!(state.step_ir(dupn).unwrap());
    assert_eq!(state.height(), Some(510));
    let mut high = StackShape::exact(i32::MAX as usize).unwrap();
    assert!(high.step_ir(dupn).is_err());
}

#[test]
fn emitted_ir_checks_static_constraints_without_reusing_the_linear_prefix() {
    let check = |bytes: &[u8]| verify_ir_bytecodes_with_actions(bytes, 1, &mut |_, _| Ok(()));
    let unreachable = [0xef, 0x42, 0x42, 0xef];
    assert!(verify_bytecodes(&unreachable).is_err());
    assert_eq!(check(&unreachable).unwrap(), [1, 1, 1, 1]);
    let absolute = [0xe0, 0, 3, 0xef];
    assert!(verify_bytecodes(&absolute).is_ok());
    assert!(check(&absolute).is_err());
    for invalid in [
        &[0xef, 0x41, 1, 0xef][..],
        &[0xef, 0x47, 1, 0xef],
        &[0xef, 0x49, 2, 0xef],
        &[0xef, 0x22, 2, 0, 0, 0xef],
        &[0xef, 0x08, 0xff, 0xef],
        &[0xe1, 1, 0x20, 0, 0xef],
        &[0xe1, 1, 0xef],
        &[0xff],
    ] {
        assert!(check(invalid).is_err(), "{invalid:02x?}");
    }
    let mut seen = Vec::new();
    let bytes = [0xef, 0x07, 0xff, 0x22, 1, 0x07, 0xef];
    let table = verify_ir_bytecodes_with_actions(&bytes, 1, &mut |op, id| {
        seen.push((op, id));
        Ok(())
    })
    .unwrap();
    assert_eq!(table, [1, 1, 0, 1, 0, 0, 1]);
    assert_eq!(seen, [(ACTENV, 255)]);
}
