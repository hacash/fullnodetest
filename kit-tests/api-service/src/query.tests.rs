#[test]
fn hash_hex_requires_exactly_32_unprefixed_bytes() {
    let hex = "aB".repeat(Hash::SIZE);
    assert_eq!(hash_from_hex(&hex).unwrap().as_bytes(), &[0xab; Hash::SIZE]);
    let error = hash_from_hex(&format!("0x{hex}")).unwrap_err();
    assert!(error.is(sys::codes::INVALID_FORMAT));
    assert_eq!(error.msg, "hex size invalid: expected 64 chars but got 66");
}

#[test]
fn chain_selectors_extend_the_transport_free_parser() {
    let mut q = Query(Default::default());
    assert_eq!(q.unit().unwrap(), "fin");
    assert_eq!(q.scan_cursor(Some(78)).unwrap(), (78, 0));
    q.0.insert("cursor".into(), "80:9".into());
    q.0.insert("limit".into(), "2".into());
    q.0.insert("coinkind".into(), "ha(12,34)".into());
    assert_eq!(q.limit(50).unwrap(), 2);
    assert_eq!(q.scan_cursor(None).unwrap(), (80, 9));
    assert_eq!(q.coins("hsd").unwrap(), ("ha".into(), vec![12, 34]));
    q.0.insert("hash".into(), "ab".repeat(Hash::SIZE));
    assert!(q.hash().unwrap().is_some());
    assert!(q.tx_id().unwrap_err().is("invalid_selector"));
}
