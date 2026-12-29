#[test]
pub(crate) fn ctr_probe_plan_kinds() {
    let body = "var l = [1u64, 2u64]\nvar m = l\nappend(m, 3u64)\nreturn length(l) as bytes";
    let tokens = crate::lang::Tokenizer::new(body.as_bytes(), crate::test_address_policy())
        .parse()
        .unwrap();
    let (ir, _, _) = crate::fitshc::compile_body(
        tokens,
        vec![("data".to_string(), crate::value::ValueTy::Bytes)],
        &[],
        &[],
        false,
        &crate::test_address_policy(),
    )
    .unwrap();
    let fp = plan(
        &ir.subs,
        true,
        crate::rt::HEAP_GROW_SEGMENT_DEFAULT,
        true,
        &crate::test_address_policy(),
    )
    .unwrap();
    println!("slots: {:?}", fp.slot);
    println!("kinds: {:?}", fp.list.kind);
    println!("ew:    {:?}", fp.list.ew);
    // slot 0 is the `data` input parameter; the list literal is slot 1
    // and its alias slot 2 — both take the descriptor class (this holds on
    // the default entry, which now IS the container model).
    assert!(
        matches!(fp.list.kind[1], ListKind::Arena { .. }),
        "slot l must be Arena"
    );
    assert!(
        matches!(fp.list.kind[2], ListKind::Arena { .. }),
        "slot m must be Arena"
    );
}
