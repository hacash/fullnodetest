#[test]
fn reorg_and_receipt_replacement_invalidate_position() {
    let before = resume_marker(16, "a", "all", "1:1", Some("logs"));
    assert_ne!(before, resume_marker(16, "b", "all", "1:1", Some("logs")));
    assert_ne!(before, resume_marker(16, "a", "all", "1:1", Some("pruned")));
    assert_ne!(before, resume_marker(16, "a", "all", "1:1", None));
    assert_ne!(before, resume_marker(16, "a", "fee", "1:1", Some("logs")));
}
