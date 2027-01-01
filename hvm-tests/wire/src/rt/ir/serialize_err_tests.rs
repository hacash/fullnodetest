//! A failed encoding must never emit a shorter, ambiguous program.
use super::*;
use crate::rt::Bytecode::*;
use crate::rt::ItrErrCode::*;

#[test]
fn block_length_counts_each_child_and_rejects_overflow() {
    let mut body: IRNodeArray = IRNodeArray::new_block();
    assert_eq!(body.serialize().unwrap(), [IRBLOCK as u8, 0, 0]);
    body.push(push_inst(END));
    assert_eq!(body.serialize().unwrap(), [IRBLOCK as u8, 0, 1, END as u8]);
    assert_eq!(body.serialize_body().unwrap(), [END as u8]);
    body.resize(u16::MAX as usize, push_inst(NOP));
    assert_eq!(body.serialize().unwrap()[1..=2], [0xff, 0xff]);
    body.push(push_inst(NOP));
    assert_eq!(body.serialize().unwrap_err().0, CompileError);
}

#[test]
fn fragment_size_and_opcode_are_checked_on_encode_too() {
    let fragment = |codes| VmIR::IRBYTECODE(IRNodeBytecodes { codes });
    assert_eq!(
        fragment(vec![1; 1 << 16]).serialize().unwrap_err().0,
        CompileError
    );
    assert_eq!(
        fragment(vec![IRLEAVE as u8, 0]).serialize().unwrap_err().0,
        InstInvalid
    );
    let payload = vec![PBUF as u8, 1, IRLEAVE as u8];
    let bytes = fragment(payload.clone()).serialize().unwrap();
    assert_eq!(bytes, [[IRBYTECODE as u8, 0, 3].to_vec(), payload].concat());
}

#[test]
fn leave_must_match_its_target_without_reinterpreting_the_next_sibling() {
    let mut expr: IRNodeArray = IRNodeArray::new_block_expr();
    expr.push(
        IR::IRLEAVE {
            depth: 0,
            value: None,
        }
        .boxed(),
    );
    expr.push(push_num(9));
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    expr[0] = IR::IRLEAVE {
        depth: 0,
        value: Some(push_num(1)),
    }
    .boxed();
    let code = expr.serialize().unwrap();
    assert_eq!(
        parse_ir_node_one(&code, &mut 0)
            .unwrap()
            .serialize()
            .unwrap(),
        code
    );
    // Stripping this root would make the leave target inaccessible.
    assert_eq!(expr.serialize_body().unwrap_err().0, InstInvalid);
    expr.inst = IRBLOCK;
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    expr.inst = IRBLOCKR;
    expr[0] = IR::IRLEAVE {
        depth: 0,
        value: Some(push_inst(END)),
    }
    .boxed();
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    assert_eq!(
        IRNodeLeaf::notext(IRLEAVE)
            .try_into_ir::<std::convert::Infallible>()
            .unwrap_err()
            .0,
        InstInvalid
    );
}

#[test]
fn leave_requires_statement_position_on_encode_and_decode() {
    let leave = || {
        IR::IRLEAVE {
            depth: 0,
            value: None,
        }
        .boxed()
    };
    let mut body: IRNodeArray = IRNodeArray::new_block();
    body.push(push_single(RET, leave()));
    assert_eq!(body.serialize().unwrap_err().0, InstInvalid);

    let mut list = IRNodeArray::new_list();
    list.push(leave());
    body[0] = list.boxed();
    assert_eq!(body.serialize().unwrap_err().0, InstInvalid);

    let mut result: IRNodeArray = IRNodeArray::new_block_expr();
    result.push(
        IR::IRLEAVE {
            depth: 0,
            value: Some(push_num(1)),
        }
        .boxed(),
    );
    assert_eq!(result.serialize().unwrap_err().0, InstInvalid);

    body[0] = IRNodeTriple {
        inst: IRIF,
        subx: push_num(1),
        suby: leave(),
        subz: leave(),
    }
    .boxed();
    let bytes = body.serialize().unwrap();
    let parsed = parse_ir_node_one(&bytes, &mut 0).unwrap();
    assert_eq!(parsed.serialize().unwrap(), bytes);
    body[0] = IRNodeTriple {
        inst: IRIF,
        subx: leave(),
        suby: leave(),
        subz: leave(),
    }
    .boxed();
    assert_eq!(body.serialize().unwrap_err().0, InstInvalid);
}

#[test]
fn a_raw_stack_result_cannot_satisfy_an_explicit_operand() {
    let bytes = [
        RET as u8,
        IRLIST as u8,
        0,
        2,
        P1 as u8,
        IRBYTECODE as u8,
        0,
        2,
        DUP as u8,
        AST as u8,
    ];
    assert_eq!(
        parse_ir_node_one(&bytes, &mut 0).unwrap_err().0,
        InstInvalid
    );
    let list = parse_ir_node_one(&bytes[1..], &mut 0).unwrap();
    assert!(!list.return_value());
    assert_eq!(list.serialize().unwrap(), &bytes[1..]);
}

#[test]
fn encoding_checks_operands_and_value_block_tails() {
    let raw = IRNodeBytecodes::new(vec![P1 as u8]).unwrap().boxed();
    for operand in [raw, push_inst(DUP), push_inst(NOP)] {
        let ret: Box<VmIR> = push_single(RET, operand);
        assert_eq!(ret.serialize().unwrap_err().0, InstInvalid);
    }
    let mut expr: IRNodeArray = IRNodeArray::new_block_expr();
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    expr.push(push_inst(NOP));
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    expr.push(push_num(1));
    assert_eq!(
        expr.serialize().unwrap(),
        [IRBLOCKR as u8, 0, 2, NOP as u8, P1 as u8]
    );
}

#[test]
fn encoding_checks_stack_value_and_pack_positions() {
    let roll: Box<VmIR> = push_inst(ROLL0);
    assert_eq!(roll.serialize().unwrap_err().0, InstInvalid);
    let put = push_single_p1(PUT, 7, roll);
    assert_eq!(put.serialize().unwrap(), [PUT as u8, 7, ROLL0 as u8]);
    for pack in [PACKLIST, PACKMAP, PACKTUPLE] {
        let mut list: IRNodeArray = IRNodeArray::new_list_expr();
        list.extend([push_num(0), push_num(1), push_num(1), push_inst(pack)]);
        assert_eq!(list.serialize().unwrap_err().0, InstInvalid);
        list[2] = push_num(2);
        let bytes = list.serialize().unwrap();
        assert_eq!(
            parse_ir_node_one(&bytes, &mut 0)
                .unwrap()
                .serialize()
                .unwrap(),
            bytes
        );
        assert_eq!(list.serialize_body().unwrap_err().0, InstInvalid);
        list.push(push_inst(NOP));
        assert_eq!(list.serialize().unwrap_err().0, InstInvalid);
    }
}

#[test]
fn checked_payloads_reject_truncated_and_surplus_immediates() {
    for (inst, para) in [
        (PBUF, vec![]),
        (PBUF, vec![2, 0]),
        (PBUFL, vec![0]),
        (PBUFL, vec![0, 0, 1]),
    ] {
        let result: crate::rt::VmrtRes<VmIR> = IRNodeParams { inst, para }.try_into_ir();
        assert_eq!(result.unwrap_err().0, InstParamsErr);
    }
    for width in [5, 7] {
        let call = IRNodeParamsSingle::<std::convert::Infallible> {
            inst: CALL,
            para: vec![0; width],
            subx: push_num(1),
        };
        assert_eq!(call.try_into_ir().unwrap_err().0, InstParamsErr);
    }
}
