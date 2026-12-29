#[test]
fn knowledge_is_bounded_and_isolated_by_priority_and_session() {
    let mut a = KnownObjects::default();
    let b = KnownObjects::default();
    a.remember(Priority::Critical, 1);
    for i in 0..=2000 {
        a.remember(Priority::Low, i);
        a.remember(Priority::Low, i);
    }
    assert!(!a.contains(Priority::Low, &0));
    assert!(a.contains(Priority::Low, &1));
    assert!(a.contains(Priority::Critical, &1));
    assert!(!b.contains(Priority::Critical, &1));
}
