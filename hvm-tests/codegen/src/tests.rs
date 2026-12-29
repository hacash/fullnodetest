use super::*;
use vmwire::rt::ir::{IRNodeArray, IRNodeLeaf, IRNodeSingle, IRNodeTopStackValue};
use vmwire::rt::{Bytecode::*, ItrErrCode::*};

#[test]
fn void_exit_discards_a_value_before_skipping_the_remainder() {
    // { 99; leave 0; abort }; end
    let ir = [0xf2, 0, 3, 0x20, 99, 0xf9, 0, 0xed, 0xef];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(bytes, [0x20, 99, 0x42, 0xe2, 0, 1, 0xed, 0xef]);
}

#[test]
fn result_exit_keeps_the_value_and_outer_operands() {
    // return 1 + { leave 0, 42; 7 }
    let ir = [0xee, 0xb0, 0x25, 0xf3, 0, 2, 0xf9, 0, 0x20, 42, 0x20, 7];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(
        bytes,
        [0x25, 0x20, 42, 0xe2, 0, 3, 0x42, 0x20, 7, 0xb0, 0xee]
    );
}

#[test]
fn slot_exit_targets_the_load_not_the_end_of_the_result_block() {
    // result = { { slot0 = 42; leave 0; slot0 = 7 }; slot0 }
    let ir = [
        0xee, 0xf3, 0, 2, 0xf2, 0, 3, 0x7c, 0, 0x20, 42, 0xf9, 0, 0x7c, 0, 0x20, 7, 0x7b, 0,
    ];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(
        bytes,
        [0x20, 42, 0x7c, 0, 0xe2, 0, 4, 0x20, 7, 0x7c, 0, 0x7b, 0, 0xee]
    );
}

#[test]
fn else_local_leave_keeps_the_skip_over_then() {
    // if 0 { abort } else { leave 0; abort }; end
    let ir = [0xf4, 0x24, 0xed, 0xf2, 0, 2, 0xf9, 0, 0xed, 0xef];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(
        bytes,
        [0x24, 0xe5, 0, 7, 0xe2, 0, 1, 0xed, 0xe2, 0, 1, 0xed, 0xef]
    );
}

#[test]
fn condition_trace_is_in_tree_order_with_absolute_ranges() {
    // return if 1 { 2 } else { 0 }
    let ir = [0xee, 0xf5, 0x25, 0x26, 0x24];
    let tree = VmIR::Array(parse_ir_block(&ir, &mut 0).unwrap());
    let (bytes, trace) = codegen_traced(&tree).unwrap();
    assert_eq!(codegen(&tree).unwrap(), bytes);
    assert_eq!(bytes, [0x25, 0xe5, 0, 4, 0x24, 0xe2, 0, 1, 0x26, 0xee]);
    assert_eq!(trace, [0..10, 0..10, 0..9, 0..1, 8..9, 4..5]);
}

#[test]
fn reject_imbalance_in_exit_value_and_fallthrough_paths() {
    // Extra push before a void exit, then a pop below the entry height.
    for op in [P0, POP] {
        let ir = [0xf2, 0, 2, 0xf0, 0, 1, op as u8, 0xf9, 0, 0xef];
        assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
    }
    // Both paths must match even when the condition is a literal.
    let ir = [
        0xf2, 0, 2, 0xf4, 0x25, 0xf9, 0, 0xfe, 0xf0, 0, 1, 0x24, 0xef,
    ];
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
    // A value expression that actually leaves two results on the stack.
    let ir = [0xee, 0xf3, 0, 2, 0xf9, 0, 0xf1, 0, 2, 0x25, 0x26, 0x24];
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
}

#[test]
fn reject_jump_into_an_exit_scope() {
    // The raw jump from outside would skip initialization inside the block.
    let ir = [0xf0, 0, 2, 0xe1, 1, 0xf2, 0, 2, 0xfe, 0xf9, 0, 0xef];
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
}

#[test]
fn raw_branch_inside_block_requires_a_consistent_join() {
    // The two paths to LEAVE have different stack heights.
    let ir = [0xf2, 0, 2, 0xf0, 0, 4, 0x24, 0xe4, 1, 0x25, 0xf9, 0, 0xef];
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
    // Same shape with NOP instead of the unpaired push.
    let mut balanced = ir;
    balanced[9] = NOP as u8;
    convert_ir_to_runtime_bytecode(&balanced).unwrap();
}

#[test]
fn reject_excessive_jump_distance() {
    let mut ir = vec![0xf2, 0, 2, 0xf9, 0, 0xf0, 0x80, 0];
    ir.extend(std::iter::repeat_n(NOP as u8, 0x8000));
    ir.push(END as u8);
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, CompileError);
}

#[test]
fn in_memory_exit_shape_checks_do_not_require_the_decoder() {
    let leave = || {
        VmIR::Leave {
            depth: 0,
            value: None,
        }
        .boxed()
    };
    let root = |item| {
        VmIR::Array(IRNodeArray {
            inst: IRBLOCK,
            subs: vec![item],
        })
    };
    assert_eq!(codegen(&root(leave())).unwrap_err().0, InstInvalid);
    let operand = IRNodeSingle {
        inst: RET,
        hrtv: false,
        subx: leave(),
    };
    let bad = [
        operand.boxed(),
        VmIR::Leave {
            depth: 0,
            value: Some(IRNodeLeaf::notext(true, P0).boxed()),
        }
        .boxed(),
        IRNodeLeaf::notext(false, IRLEAVE).boxed(),
    ];
    for item in bad {
        let nested = IRNodeArray {
            inst: IRBLOCK,
            subs: vec![item],
        };
        assert_eq!(codegen(&root(nested.boxed())).unwrap_err().0, InstInvalid);
    }
}

#[test]
fn malformed_memory_trees_cannot_fabricate_results_or_operands() {
    let bad = [
        IRNodeLeaf::notext(true, ADD).boxed(),
        IRNodeLeaf::notext(true, END).boxed(),
        IRNodeLeaf::notext(false, P0).boxed(),
        IRNodeSingle {
            inst: P1,
            hrtv: true,
            subx: IRNodeLeaf::notext(true, P0).boxed(),
        }
        .boxed(),
        IRNodeSingle {
            inst: RET,
            hrtv: false,
            subx: IRNodeLeaf::notext(false, END).boxed(),
        }
        .boxed(),
    ];
    for node in bad {
        assert_eq!(codegen(&node).unwrap_err().0, InstInvalid);
    }
}

#[test]
fn implicit_stack_operands_preserve_guarded_results() {
    use vmwire::rt::ir::{push_empty, push_inst, push_single_noret};
    let list = IRNodeArray {
        inst: IRLIST,
        subs: vec![
            push_inst(P1),
            push_inst(DUP),
            push_single_noret(AST, push_empty()),
            IRNodeTopStackValue {}.boxed(),
        ],
    };
    let ret = push_single_noret(RET, list.boxed());
    let bytes = codegen(&ret).unwrap();
    assert_eq!(bytes, [P1 as u8, DUP as u8, AST as u8, RET as u8]);
    verify::verify_bytecodes(&bytes).unwrap();
}

#[test]
fn nested_result_block_at_loop_tail_keeps_enclosing_loop_labels() {
    // while 1 { { break; 0 } }; end
    let ir = [0xf6, 0x25, 0xf3, 0, 1, 0xf3, 0, 2, 0xf7, 0x24, 0xef];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(
        bytes,
        [
            0x25,
            BRSLN as u8,
            0,
            8,
            0xe2,
            0,
            5,
            0x24,
            0x42,
            0xe2,
            0xff,
            0xf4,
            0xef
        ]
    );
}

#[test]
fn leave_accepts_the_largest_signed_displacement() {
    let mut ir = vec![0xf2, 0, 2, 0xf9, 0, 0xf0, 0x7f, 0xff];
    ir.extend(std::iter::repeat_n(NOP as u8, i16::MAX as usize));
    ir.push(END as u8);
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(&bytes[..3], &[JMPSL as u8, 0x7f, 0xff]);
}

#[test]
fn branch_accepts_a_condition_preserved_under_a_consuming_guard() {
    use vmwire::rt::ir::{push_empty, push_inst, push_inst_noret, push_single_noret, IRNodeTriple};
    let condition = IRNodeArray {
        inst: IRLIST,
        subs: vec![
            push_inst(P1),
            push_inst(DUP),
            push_single_noret(AST, push_empty()),
            IRNodeTopStackValue {}.boxed(),
        ],
    };
    let branch = VmIR::Triple(IRNodeTriple {
        inst: IRIF,
        hrtv: false,
        subx: condition.boxed(),
        suby: push_inst_noret(END),
        subz: push_inst_noret(ABT),
    });
    let bytes = codegen(&branch).unwrap();
    assert_eq!(
        bytes,
        [P1 as u8, DUP as u8, AST as u8, BRSL as u8, 0, 1, ABT as u8, END as u8]
    );
    verify::verify_bytecodes(&bytes).unwrap();
}

#[test]
fn implicit_result_is_only_legal_at_the_end_of_a_nonempty_stack_program() {
    use vmwire::rt::ir::{push_inst, push_single_noret};
    let marker = || IRNodeTopStackValue {}.boxed();
    let list = |inst, subs| VmIR::Array(IRNodeArray { inst, subs }).boxed();
    for invalid in [
        marker(),
        list(IRLIST, vec![marker()]),
        list(IRLIST, vec![marker(), push_inst(P0)]),
        list(IRBLOCK, vec![push_inst(P0), marker()]),
        list(IRBLOCKR, vec![push_inst(P0), marker()]),
        push_single_noret(RET, marker()),
    ] {
        assert_eq!(codegen(&invalid).unwrap_err().0, InstInvalid);
    }
    let ok = list(IRLIST, vec![push_inst(P0), marker()]);
    let (bytes, trace) = codegen_traced(&ok).unwrap();
    assert_eq!(bytes, [P0 as u8]);
    assert_eq!(trace, [0..1, 0..1, 1..1]);
}
