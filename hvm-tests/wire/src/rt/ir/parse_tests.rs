//! Cursor and context rules shared by the three public parser entry points.
use super::{parse_ir_block, parse_ir_list, parse_ir_node_one};
use crate::rt::Bytecode::*;
use crate::rt::ItrErrCode::{CodeOverflow, InstInvalid};

#[test]
fn cursor_stops_before_an_unread_opcode_or_parameter() {
    // An invalid opcode is never consumed.
    let mut seek = 1;
    assert_eq!(
        parse_ir_node_one(&[0, 0x01], &mut seek).unwrap_err().0,
        InstInvalid
    );
    assert_eq!(seek, 1);

    // Read the opcode and length, leaving a truncated payload untouched.
    let mut seek = 0;
    let bytes = [PBUFL as u8, 0, 2, 0xaa];
    assert_eq!(
        parse_ir_node_one(&bytes, &mut seek).unwrap_err().0,
        CodeOverflow
    );
    assert_eq!(seek, 3);

    // An empty sequence is valid. A request for a single node requires input.
    let mut seek = 0;
    assert!(parse_ir_list(&[], &mut seek).unwrap().is_empty());
    assert!(parse_ir_block(&[], &mut seek).unwrap().is_empty());
    assert_eq!(
        parse_ir_node_one(&[], &mut seek).unwrap_err().0,
        CodeOverflow
    );
}

#[test]
fn loop_control_belongs_to_the_body() {
    for control in [IRBREAK, IRCONTINUE] {
        let body = [IRWHILE as u8, P1 as u8, control as u8];
        let condition = [IRWHILE as u8, control as u8, P1 as u8];
        let mut seek = 0;
        let parsed = parse_ir_node_one(&body, &mut seek).unwrap();
        assert_eq!(seek, body.len());
        assert_eq!(parsed.serialize().unwrap(), body);
        let mut seek = 0;
        assert_eq!(
            parse_ir_node_one(&condition, &mut seek).unwrap_err().0,
            InstInvalid
        );
        assert_eq!(seek, 1);
    }
}

#[test]
fn block_expression_requires_a_value_only_from_its_tail() {
    let valid = [IRBLOCKR as u8, 0, 2, NOP as u8, P1 as u8];
    let invalid = [IRBLOCKR as u8, 0, 2, P1 as u8, NOP as u8];
    let node = parse_ir_node_one(&valid, &mut 0).unwrap();
    assert!(node.hasretval());
    assert_eq!(
        parse_ir_node_one(&invalid, &mut 0).unwrap_err().0,
        InstInvalid
    );
}

#[test]
fn leave_depth_counts_explicit_blocks_only() {
    // IF / WHILE / IRLIST do not add block targets. The first leave
    // targets the result block through an inner statement block, while
    // the second exits the nearest statement block without an operand.
    let bytes = [
        IRBLOCKR as u8,
        0,
        2,
        IRWHILE as u8,
        P1 as u8,
        IRBLOCK as u8,
        0,
        1,
        IRIF as u8,
        PTRUE as u8,
        IRLIST as u8,
        0,
        2,
        IRLEAVE as u8,
        1,
        P3 as u8,
        NOP as u8,
        IRLEAVE as u8,
        0,
        P2 as u8,
    ];
    let mut seek = 0;
    let body = parse_ir_block(&bytes, &mut seek).unwrap();
    assert_eq!(seek, bytes.len());
    assert_eq!(body.serialize_body().unwrap(), bytes);
    assert_eq!(
        body[0].as_array().unwrap().print(),
        "IRBLOCKR 2:\nIRWHILE P1 IRBLOCK 1:\nIRIF PTRUE IRLIST 2:\nIRLEAVE 1 P3\nNOP IRLEAVE 0\nP2"
    );
    let mut too_deep = bytes;
    too_deep[15] = 2;
    assert_eq!(
        parse_ir_block(&too_deep, &mut 0).unwrap_err().0,
        InstInvalid
    );
}

#[test]
fn leave_rejects_bad_depth_position_and_missing_or_nonvalue_expression() {
    for (bytes, expected) in [
        (vec![IRLEAVE as u8, 0], InstInvalid),
        (vec![IRBLOCK as u8, 0, 1, IRLEAVE as u8], CodeOverflow),
        (vec![IRBLOCK as u8, 0, 1, IRLEAVE as u8, 1], InstInvalid),
        (
            vec![IRBLOCK as u8, 0, 1, RET as u8, IRLEAVE as u8, 0],
            InstInvalid,
        ),
        (
            vec![IRBLOCKR as u8, 0, 1, IRLEAVE as u8, 0, P1 as u8],
            InstInvalid,
        ),
        (vec![IRBLOCKR as u8, 0, 2, IRLEAVE as u8, 0], CodeOverflow),
        (
            vec![IRBLOCKR as u8, 0, 2, IRLEAVE as u8, 0, NOP as u8, P1 as u8],
            InstInvalid,
        ),
        (vec![IRBLOCK as u8, 0, 0, IRLEAVE as u8, 0], InstInvalid),
    ] {
        assert_eq!(
            parse_ir_block(&bytes, &mut 0).unwrap_err().0,
            expected,
            "{bytes:?}"
        );
    }
}

#[test]
fn generic_lift_and_lower_preserve_operands_and_order() {
    use super::{VmIR, IR};
    let bytes = [
        IRBLOCKR as u8,
        0,
        2,
        IRLEAVE as u8,
        0,
        PU8 as u8,
        42,
        ADD as u8,
        P1 as u8,
        P2 as u8,
    ];
    let original = parse_ir_node_one(&bytes, &mut 0).unwrap();
    let mut lifted: IR<u8> = original.lift();
    let lower = |node: &IR<u8>| -> VmIR {
        node.try_map_ext(&mut |n| Ok::<_, ()>(*super::push_num(*n as u128)))
            .unwrap()
    };
    assert_eq!(lower(&lifted).serialize().unwrap(), bytes);
    let add = lifted.as_array_mut().unwrap()[1].as_double_mut().unwrap();
    add.suby = IR::Ext(3).boxed();
    assert_eq!(
        lower(&lifted).serialize().unwrap().last(),
        Some(&(P3 as u8))
    );
}

#[test]
fn every_operand_shape_roundtrips_through_generic_lift() {
    use super::{VmIR, IR};
    use crate::rt::Bytecode;
    let mut shapes = std::collections::BTreeSet::new();
    for opcode in (0..=255).filter_map(|op| Bytecode::try_from_u8(op).ok()) {
        let meta = opcode.metadata();
        if opcode.is_ir_node() || meta.input > 5 || meta.output > 1 || opcode.is_fin_family() {
            continue;
        }
        let mut bytes = vec![opcode as u8];
        bytes.resize(1 + meta.param as usize, 0);
        bytes.resize(bytes.len() + meta.input as usize, P1 as u8);
        let mut seek = 0;
        if let Ok(n) = parse_ir_node_one(&bytes, &mut seek) {
            shapes.insert((meta.param.min(3), meta.input));
            assert_eq!(seek, bytes.len());
            let lifted: IR<()> = n.lift();
            let closed: VmIR = lifted.try_map_ext(&mut |_| Err::<_, ()>(())).unwrap();
            assert_eq!(closed.serialize().unwrap(), bytes);
            assert_eq!(closed.print(), n.print());
            assert_eq!(closed.children().len(), meta.input as usize);
        }
    }
    assert!(shapes.len() >= 10);
}
