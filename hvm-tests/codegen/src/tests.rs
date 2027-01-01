use super::*;
use vmwire::rt::ir::{push_inst, push_single, IRNodeArray, IRNodeLeaf, IRNodeSingle};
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
    let tree = VmIR::from(parse_ir_body(&ir).unwrap());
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
        VmIR::IRLEAVE {
            depth: 0,
            value: None,
        }
        .boxed()
    };
    let root = |item| {
        VmIR::from(IRNodeArray {
            inst: IRBLOCK,
            subs: vec![item],
        })
    };
    assert_eq!(codegen(&root(leave())).unwrap_err().0, InstInvalid);
    let operand = IRNodeSingle {
        inst: RET,
        subx: leave(),
    };
    let bad = [
        operand.boxed(),
        VmIR::IRLEAVE {
            depth: 0,
            value: Some(push_inst(P0)),
        }
        .boxed(),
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
    use std::convert::Infallible;
    for op in [ADD, IRLEAVE, IRBLOCK, JOIN, REV, POPN, DUPN] {
        assert_eq!(
            IRNodeLeaf::notext(op)
                .try_into_ir::<Infallible>()
                .unwrap_err()
                .0,
            InstInvalid,
            "{op:?}"
        );
    }
    let invalid = IRNodeSingle::<Infallible> {
        inst: P1,
        subx: push_inst(P0),
    };
    assert_eq!(invalid.try_into_ir().unwrap_err().0, InstInvalid);
    let end: Box<VmIR> = push_inst(END);
    assert!(!end.return_value());
    assert!(push_inst::<Infallible>(P0).return_value());
    assert_eq!(codegen(&push_single(RET, end)).unwrap_err().0, InstInvalid);
}

#[test]
fn guarded_list_result_reaches_return_without_an_extra_pop() {
    let ir = [0xee, 0xf1, 0, 2, 0x25, 0xf0, 0, 2, 0x40, 0xeb];
    let bytes = convert_ir_to_runtime_bytecode(&ir).unwrap();
    assert_eq!(bytes, [P1 as u8, DUP as u8, AST as u8, RET as u8]);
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
    // The branch must not discard its condition before BRSL reads it.
    let ir = [
        IRLIST as u8,
        0,
        2,
        P1 as u8,
        IRBYTECODE as u8,
        0,
        5,
        DUP as u8,
        AST as u8,
        BRSL as u8,
        0,
        1,
        ABT as u8,
        END as u8,
    ];
    // With ABT outside the list the branch skips a sibling in the parent.
    assert_eq!(
        convert_ir_to_runtime_bytecode(&ir).unwrap_err().0,
        StackError
    );
    // Include ABT in the same list so BRSL reaches its legal normal exit.
    let mut local = ir;
    local[2] = 3;
    let bytes = convert_ir_to_runtime_bytecode(&local).unwrap();
    assert_eq!(
        bytes,
        [P1 as u8, DUP as u8, AST as u8, BRSL as u8, 0, 1, ABT as u8, END as u8]
    );
}

#[test]
fn guarded_list_is_a_declared_tree_operand() {
    use vmwire::rt::ir::parse_ir_node_one;
    let guard = [0xf1, 0, 2, 0x25, 0xf0, 0, 2, 0x40, 0xeb];
    let node = parse_ir_node_one(&guard, &mut 0).unwrap();
    let (bytes, trace) = codegen_traced(&node).unwrap();
    assert_eq!(bytes, [P1 as u8, DUP as u8, AST as u8]);
    assert_eq!(trace, [0..3, 0..1, 1..3]);
    assert_eq!(
        codegen(&push_single(RET, node)).unwrap(),
        [0x25, 0x40, 0xeb, 0xee]
    );
}

#[test]
fn implicit_block_discards_only_declared_results() {
    let raw = [0xf0, 0, 1, 0x25, 0xf0, 0, 1, 0xee];
    assert_eq!(convert_ir_to_runtime_bytecode(&raw).unwrap(), [0x25, 0xee]);
    let guard = [0xf1, 0, 2, 0x25, 0xf0, 0, 2, 0x40, 0xeb, 0xef];
    assert_eq!(
        convert_ir_to_runtime_bytecode(&guard).unwrap(),
        [0x25, 0x40, 0xeb, 0x42, 0xef]
    );
    let stmt = [0xfa, 0, 2, 0x25, 0x42, 0xef];
    assert_eq!(
        convert_ir_to_runtime_bytecode(&stmt).unwrap(),
        [0x25, 0x42, 0xef]
    );
}

#[test]
fn stack_operations_emit_the_same_bytes_before_and_after_wire_normalization() {
    use vmwire::rt::ir::IRNodeParam1;
    for op in [DUP, DUPN, POPN, SWAP, REV, JOIN] {
        let mut expected = vec![op as u8];
        let item: Box<VmIR> = match op {
            DUP | SWAP => push_inst(op),
            _ => {
                expected.push(3);
                IRNodeParam1 {
                    inst: op,
                    para: 3,
                    text: String::new(),
                }
                .boxed()
            }
        };
        let body = IRNodeArray {
            inst: IRBLOCK,
            subs: vec![item],
        };
        let encoded = body.serialize_body().unwrap();
        assert_eq!(convert_ir_to_bytecode(&encoded).unwrap(), expected);
        let (code, trace) = codegen_traced(&VmIR::from(body)).unwrap();
        assert_eq!(code, expected, "{op:?}");
        assert_eq!(trace, [0..expected.len(), 0..expected.len()]);
    }
}

#[test]
fn legacy_raw_ret_does_not_omit_the_conditional_skip() {
    // The false arm may not return a value borrowed from the parent.
    let outer = [0xf0, 0, 1, 0x26, 0xf4, 0x25, 0xef, 0xf0, 0, 1, 0xee, 0xef];
    assert_eq!(
        convert_ir_to_runtime_bytecode(&outer).unwrap_err().0,
        StackError
    );
    // A local P2 RET remains opaque to structured branch layout.
    let ir = [0xf4, 0x25, 0xef, 0xf0, 0, 2, 0x26, 0xee, 0xef];
    let expected = [0x25, 0xe5, 0, 5, 0x26, 0xee, 0xe2, 0, 1, 0xef, 0xef];
    assert_eq!(convert_ir_to_runtime_bytecode(&ir).unwrap(), expected);
}

#[test]
fn list_operands_require_one_local_result() {
    use vmwire::rt::ir::IRNodeBytecodes;
    let operand = |codes| {
        let mut list = IRNodeArray::new_list_expr();
        list.push(IRNodeBytecodes::new(codes).unwrap().boxed());
        push_single(RET, list.boxed())
    };
    let guarded = operand(vec![P1 as u8, DUP as u8, AST as u8]);
    let (bytes, ranges) = codegen_traced(&guarded).unwrap();
    assert_eq!(bytes, [P1 as u8, DUP as u8, AST as u8, RET as u8]);
    assert_eq!(ranges, [0..4, 0..3, 0..3]);
    for codes in [
        vec![],
        vec![P1 as u8, POP as u8],
        vec![P1 as u8, DUP as u8],
        vec![ROLL0 as u8],
        vec![GET0 as u8, PACKLIST as u8],
        // Only the fall-through path leaves a value.
        vec![P1 as u8, BRS as u8, 1, P2 as u8],
    ] {
        assert!(codegen(&operand(codes.clone())).is_err(), "{codes:?}");
    }
    // Both paths join with one result at the end of the fragment.
    let balanced = vec![P1 as u8, BRS as u8, 3, P2 as u8, JMPS as u8, 1, P3 as u8];
    let (emitted, _) = codegen_traced(&operand(balanced.clone())).unwrap();
    assert_eq!(emitted, [balanced, vec![RET as u8]].concat());
}

#[test]
fn list_results_are_checked_in_both_emission_modes() {
    use vmwire::rt::ir::parse_ir_node_one;
    // A value-producing final item cannot hide another surviving value.
    let bytes = [0xee, 0xf1, 0, 2, 0x25, 0x26];
    let tree = parse_ir_node_one(&bytes, &mut 0).unwrap();
    assert_eq!(tree.serialize().unwrap(), bytes);
    assert_eq!(codegen(&tree).unwrap_err().0, StackError);
    assert!(codegen_traced(&tree).is_err());

    // The same rule applies when a result block wraps the list.
    let wrapped = [0xee, 0xf3, 0, 1, 0xf1, 0, 2, 0x25, 0x26];
    let tree = parse_ir_node_one(&wrapped, &mut 0).unwrap();
    assert_eq!(codegen(&tree).unwrap_err().0, StackError);
    assert!(codegen_traced(&tree).is_err());
}

#[test]
fn list_stack_contract_includes_nested_sequences_and_branch_joins() {
    use vmwire::rt::ir::parse_ir_node_one;
    for ir in [
        vec![0xfa, 0, 1, 0x25],       // A statement cannot leave one value.
        vec![0xf1, 0, 1, 0xfe],       // A value list cannot leave zero.
        vec![0xf1, 0, 2, 0x42, 0x25], // Underflow.
        vec![0xf1, 0, 2, 0x25, 0xfa, 0, 1, 0x42], // Cannot use an outer value.
        vec![0xf1, 0, 1, 0xf0, 0, 2, GET0 as u8, PACKLIST as u8], // Unknown arity.
        vec![0xf1, 0, 1, 0xf0, 0, 4, 0x25, BRS as u8, 1, 0x26], // Mismatched join.
    ] {
        let tree = parse_ir_node_one(&ir, &mut 0).unwrap();
        assert_eq!(codegen(&tree).unwrap_err().0, StackError, "{ir:?}");
        assert_eq!(codegen_traced(&tree).unwrap_err().0, StackError, "{ir:?}");
    }
    let balanced = [
        0xf1, 0, 1, 0xf0, 0, 7, 0x25, BRS as u8, 3, 0x26, JMPS as u8, 1, 0x27,
    ];
    let tree = parse_ir_node_one(&balanced, &mut 0).unwrap();
    assert_eq!(codegen(&tree).unwrap(), &balanced[6..]);
    // A terminating path does not reach the normal exit.
    let terminal = [0xf1, 0, 1, ABT as u8];
    assert_eq!(
        codegen(&parse_ir_node_one(&terminal, &mut 0).unwrap()).unwrap(),
        [ABT as u8]
    );
}

#[test]
fn historical_pack_encoding_and_intermediate_stack_pack() {
    for pack in [PACKLIST, PACKMAP, PACKTUPLE] {
        let ir = [0xee, 0xf1, 0, 4, 0x24, 0x25, 0x26, pack as u8];
        assert_eq!(
            convert_ir_to_bytecode(&ir).unwrap(),
            [0x24, 0x25, 0x26, pack as u8, 0xee]
        );
    }
    let ir = [
        0xee,
        0xf1,
        0,
        4,
        0x25,
        0x25,
        0xf0,
        0,
        1,
        PACKLIST as u8,
        0xf0,
        0,
        1,
        ITEMCAT as u8,
    ];
    assert_eq!(
        convert_ir_to_bytecode(&ir).unwrap(),
        [0x25, 0x25, PACKLIST as u8, ITEMCAT as u8, 0xee]
    );
}

#[test]
fn outside_jumps_cannot_bypass_list_stack_setup() {
    let ir = [0xf0, 0, 2, JMPS as u8, 1, 0xfa, 0, 2, 0x25, 0x42, 0xef];
    assert_eq!(convert_ir_to_bytecode(&ir).unwrap_err().0, StackError);
}

#[test]
fn empty_list_ranges_and_loop_transfers_have_distinct_exit_rules() {
    // Empty statement lists, even those wrapping an empty fragment, emit no bytes.
    assert_eq!(
        convert_ir_to_bytecode(&[0xfa, 0, 0, 0xfa, 0, 1, 0xf0, 0, 0, 0xef]).unwrap(),
        [END as u8]
    );
    assert_eq!(
        convert_ir_to_bytecode(&[0xf1, 0, 1, 0xf0, 0, 0])
            .unwrap_err()
            .0,
        StackError
    );
    // Loop control jumps out of the list. No normal result is required, but
    // the jump must not carry temporary stack entries across the boundary.
    for jump in [IRBREAK, IRCONTINUE] {
        let ir = [0xf6, 0x25, 0xf1, 0, 1, jump as u8, 0xef];
        assert!(convert_ir_to_bytecode(&ir).is_ok());
        let leaked = [0xf6, 0x25, 0xf1, 0, 2, 0x25, jump as u8, 0xef];
        assert_eq!(convert_ir_to_bytecode(&leaked).unwrap_err().0, StackError);
    }
}
