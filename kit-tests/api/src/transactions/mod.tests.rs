#[test]
fn selectors_are_validated_without_chain_state() {
    let mut p = Query(Default::default());
    p.0.insert("height".into(), "1".into());
    assert_eq!(Selector::parse(&p, true).unwrap(), Selector::Block(1));
    assert!(Selector::parse(&p, false).is_err());
    p.0.insert("cursor".into(), "1:0".into());
    for only in [true, false] {
        assert!(Selector::parse(&p, only)
            .unwrap_err()
            .is("invalid_selector"));
    }
    p.0.remove("height");
    assert_eq!(Selector::parse(&p, false).unwrap(), Selector::Scan(1, 0));
}
