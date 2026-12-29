//! A failed encoding must never emit a shorter, ambiguous program.
use super::*;
use crate::rt::Bytecode::*;
use crate::rt::ItrErrCode::*;

#[test]
fn block_count_only_includes_visible_operands_and_rejects_overflow() {
    let mut body: IRNodeArray = IRNodeArray::new_block();
    body.push(push_empty());
    body.push(push_inst_noret(END));
    assert_eq!(body.serialize().unwrap(), [IRBLOCK as u8, 0, 1, END as u8]);
    assert_eq!(body.serialize_body().unwrap(), [END as u8]);
    body.resize(u16::MAX as usize + 1, push_inst_noret(NOP));
    assert_eq!(body.serialize().unwrap()[1..=2], [0xff, 0xff]);
    body.push(push_inst_noret(NOP));
    assert_eq!(body.serialize().unwrap_err().0, CompileError);
}

#[test]
fn fragment_size_and_opcode_are_checked_on_encode_too() {
    let fragment = |codes| VmIR::Bytecodes(IRNodeBytecodes { codes });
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
        IR::Leave {
            depth: 0,
            value: None,
        }
        .boxed(),
    );
    expr.push(push_num(9));
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    expr[0] = IR::Leave {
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
    expr[0] = IR::Leave {
        depth: 0,
        value: Some(push_inst_noret(END)),
    }
    .boxed();
    assert_eq!(expr.serialize().unwrap_err().0, InstInvalid);
    assert_eq!(
        push_inst_noret::<std::convert::Infallible>(IRLEAVE)
            .serialize()
            .unwrap_err()
            .0,
        InstInvalid
    );
}

#[test]
fn leave_requires_statement_position_on_encode_and_decode() {
    let leave = || {
        IR::Leave {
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
    list.push(push_empty());
    body[0] = list.boxed();
    assert_eq!(body.serialize().unwrap_err().0, InstInvalid);

    let mut result: IRNodeArray = IRNodeArray::new_block_expr();
    result.push(
        IR::Leave {
            depth: 0,
            value: Some(push_num(1)),
        }
        .boxed(),
    );
    result.push(push_empty());
    assert_eq!(result.serialize().unwrap_err().0, InstInvalid);

    body[0] = IRNodeTriple {
        inst: IRIF,
        hrtv: false,
        subx: push_num(1),
        suby: leave(),
        subz: leave(),
    }
    .boxed();
    let bytes = body.serialize().unwrap();
    let parsed = parse_ir_node_one(&bytes, &mut 0).unwrap();
    assert_eq!(parsed.serialize().unwrap(), bytes);
    body[0].as_triple_mut().unwrap().subx = leave();
    assert_eq!(body.serialize().unwrap_err().0, InstInvalid);
}

#[test]
fn implicit_stack_results_are_never_serialized_or_silently_elided() {
    let marker = VmIR::TopStackValue(IRNodeTopStackValue {});
    assert!(marker.hasretval());
    assert!(!marker.is_serialization_elided());
    assert_eq!(marker.serialize().unwrap_err().0, CompileError);
    let list = IRNodeArray {
        inst: IRLIST,
        subs: vec![push_inst(P0), marker.boxed()],
    };
    assert_eq!(list.serialize().unwrap_err().0, CompileError);
    assert_eq!(list.serialize_body().unwrap_err().0, CompileError);
}
