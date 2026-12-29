use super::*;
use crate::lang::{SpliceFn, Tokenizer};
use crate::rt::Bytecode;

fn tokens(source: &str) -> (Vec<Token>, Vec<TokenSpan>) {
    Tokenizer::new(source.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap()
}

/// The table is auxiliary. The bytecode must match the line-rewriting
/// transaction path exactly, including integer widths and branch offsets.
fn check(source: &str, inline: Vec<SpliceFn>) -> BTreeMap<u32, TokenSpan> {
    let (body, spans) = tokens(source);
    let mut rewritten = inline.clone();
    for function in &mut rewritten {
        (function.tokens, function.spans) =
            rewrite_asserts(&function.tokens, &function.spans).unwrap();
    }
    let reference = compile_call_body_unit(
        &body,
        &spans,
        &[],
        &[],
        None,
        rewritten,
        &crate::test_address_policy(),
    )
    .unwrap();
    let (codes, sites) = compile_call_body_unit_structs_with_sites(
        &body,
        &spans,
        &[],
        &[],
        None,
        inline,
        &Default::default(),
        &crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(codes, reference, "{source}");
    for pc in sites.keys() {
        assert_eq!(codes[*pc as usize], Bytecode::REQ as u8);
    }
    sites
}

#[test]
fn branches_and_loops_keep_exact_sites_and_instruction_bytes() {
    let sites = check(
        "var x = 1\nwhile x < 4 {\n if x == 2 {\n assert x > 0\n } else {\n assert x < 4\n }\n x = x + 1\n}\nrequire 4, false",
        vec![],
    );
    let mut lines: Vec<_> = sites.values().map(|s| s.line).collect();
    lines.sort();
    assert_eq!(lines, [4, 6]);
    assert!(check("require 1, false", vec![]).is_empty());
    assert!(check("abort", vec![]).is_empty());
}

#[test]
fn repeated_inline_assertion_uses_callee_span_at_each_call() {
    let (body, mut spans) = tokens("\nassert 1 == 1\nreturn 9");
    for span in &mut spans {
        span.file = 3;
    }
    let sites = check(
        "var a = probe()\nvar b = probe()",
        vec![SpliceFn {
            name: "probe".to_owned(),
            params: vec![],
            ret_ty: Some(crate::ValueTy::U8),
            ret_struct: None,
            param_structs: vec![],
            ret_container: None,
            param_containers: vec![],
            is_inline: true,
            tokens: body,
            spans,
            file: Some("fragment.fitsh".to_owned()),
        }],
    );
    assert_eq!(sites.len(), 2);
    for span in sites.values() {
        assert_eq!((span.file, span.line), (3, 2));
    }
}

#[test]
fn large_line_numbers_keep_their_original_width() {
    for line in [255, 256, 65_535, 65_536] {
        let (body, mut spans) = tokens("assert false");
        spans[0].line = line;
        let (codes, sites) = compile_call_body_unit_structs_with_sites(
            &body,
            &spans,
            &[],
            &[],
            None,
            vec![],
            &Default::default(),
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_eq!(
            codes,
            compile_call_body(&body, &spans, &[], &[], None, &crate::test_address_policy())
                .unwrap()
        );
        assert_eq!(sites.len(), 1);
        assert_eq!(sites.values().next().unwrap().line, line);
    }
}
