#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{
        FitAccess, FitIR, IRNodeArray, IRNodeTriple, SourceOrigin, boxed, emit_with_map,
        push_double_box, push_inst, push_num,
    };
    use crate::rt::{
        Bytecode::{IRIF, IRWHILE, P0, P1, REQ},
        TokenSpan,
    };
    fn branch(then: Box<FitIR>, otherwise: Box<FitIR>) -> Box<FitIR> {
        boxed(IRNodeTriple {
            inst: IRIF,
            subx: push_inst(P1),
            suby: then,
            subz: otherwise,
        })
    }

    fn emit_nested_body(located: bool) -> (Vec<u8>, C9BodyRecord, Vec<AssertSite>) {
        let mut refs = C9BodyRecord::default();
        let mut check = |line| {
            *refs.ref_counts.entry("flag".into()).or_default() += 1;
            push_double_box(REQ, push_num(line), push_inst(P1))
        };
        let mut inner = IRNodeArray::new_block();
        inner.extend([check(2), branch(check(3), check(4)), check(5)]);
        let loop_node = push_double_box(IRWHILE, push_inst(P1), boxed(inner));
        let mut outer = IRNodeArray::new_block();
        outer.extend([check(1), branch(loop_node, check(6)), check(7)]);
        let mut origins = vec![];
        let mut stack: Vec<&FitIR> = outer.subs.iter().rev().map(Box::as_ref).collect();
        let mut count = 1;
        let mut line = 1;
        while let Some(node) = stack.pop() {
            if node.opcode() == Some(REQ) {
                let span = TokenSpan {
                    file: 3,
                    line,
                    col: 8,
                    ..TokenSpan::NONE
                };
                if located {
                    origins.push(SourceOrigin {
                        node: count,
                        source: Origin::Assertion(span),
                        span: Some(span),
                        expected: Box::default(),
                    });
                }
                origins.push(SourceOrigin {
                    node: count + 2,
                    source: Origin::Constant("flag".into()),
                    span: None,
                    expected: Box::new([P1 as u8]),
                });
                line += 1;
            }
            count += 1;
            stack.extend(node.inputs().into_iter().rev());
        }
        let mut source = crate::rt::SourceMap::default();
        source.set_origins(count, origins);
        let (code, map) = emit_with_map(&outer, &source).unwrap();
        let (record, sites) = refs.finish(&code, map).unwrap();
        (code, record, sites)
    }

    #[test]
    fn nested_branches_and_loops_relocate_to_the_opcode_without_changing_burn_regions() {
        let (plain, constants, empty) = emit_nested_body(false);
        assert!(empty.is_empty());
        let (bytes, record, sites) = emit_nested_body(true);
        assert_eq!(plain, bytes);
        assert_eq!(constants.ref_counts, record.ref_counts);
        assert_eq!(record.ref_counts["flag"], 7);
        assert!(record.imm_retires.is_empty());

        // Each branch emits its else arm first. Both the loop and the inner
        // branch begin at a nonzero offset in their respective buffers.
        let expected = [(2, 1), (10, 6), (20, 2), (28, 4), (34, 3), (38, 5), (45, 7)];
        assert_eq!(sites.len(), expected.len());
        assert_eq!(record.regions.len(), expected.len());
        assert_eq!(constants.regions.len(), expected.len());
        for (idx, (pc, line)) in expected.into_iter().enumerate() {
            assert_eq!(
                sites[idx],
                AssertSite {
                    pc,
                    span: TokenSpan {
                        file: 3,
                        line,
                        col: 8,
                        ..TokenSpan::NONE
                    }
                }
            );
            assert_eq!(bytes[pc], REQ as u8);
            for region in [&record.regions[idx], &constants.regions[idx]] {
                assert_eq!(region.name.as_ref(), "flag");
                assert_eq!((region.start, region.end), (pc - 1, pc));
                assert_eq!(bytes[region.start], P1 as u8);
            }
        }
    }

    #[test]
    fn invalid_offsets_reject_the_whole_body_without_affecting_the_next() {
        let span = TokenSpan {
            file: 1,
            line: 9,
            col: 3,
            ..TokenSpan::NONE
        };
        for bytes in [0..0, 0..1, 1..3] {
            let bad = Mapping {
                source: Origin::Assertion(span),
                node: 0,
                expanded_from: None,
                span: Some(span),
                bytes,
            };
            let err = C9BodyRecord::default()
                .finish(&[P0 as u8], vec![bad])
                .unwrap_err();
            assert_eq!(err.0, ItrErrCode::CompileError);
        }
        assert_eq!(emit_nested_body(true).2.len(), 7);
        assert!(emit_nested_body(false).2.is_empty());
    }

    #[test]
    fn out_of_order_completion_keeps_each_bodys_own_references() {
        let mut first = C9BodyRecord::default();
        first.ref_counts.insert("a".into(), 1);
        let mut second = C9BodyRecord::default();
        second.ref_counts.insert("b".into(), 3);
        let region = |name: &str, index: usize| Mapping {
            source: Origin::Constant(name.into()),
            node: index,
            expanded_from: None,
            span: None,
            bytes: index..index + 1,
        };
        // Even an entirely missing region table is an error on bytecode paths.
        assert!(first.clone().finish(&[P1 as u8], vec![]).is_err());
        let (b, _) = second
            .finish(&[P1 as u8; 3], (0..3).map(|i| region("b", i)).collect())
            .unwrap();
        let (a, _) = first.finish(&[P1 as u8], vec![region("a", 0)]).unwrap();
        assert_eq!(a.ref_counts, [("a".into(), 1)].into());
        assert_eq!(b.ref_counts, [("b".into(), 3)].into());
    }
}

#[cfg(test)]
#[test]
fn zero_length_expansion_is_valid_only_for_inline_metadata() {
    use crate::ir::{Mapping, Origin};
    let at = |source| Mapping {
        source,
        node: 1,
        expanded_from: None,
        bytes: 0..0,
        span: None,
    };
    assert!(
        C9BodyRecord::default()
            .finish(&[], vec![at(Origin::Inline("noop".into()))])
            .is_ok()
    );
    let mut refs = C9BodyRecord::default();
    refs.ref_counts.insert("X".into(), 1);
    assert!(
        refs.finish(&[], vec![at(Origin::Constant("X".into()))])
            .is_err()
    );
}
