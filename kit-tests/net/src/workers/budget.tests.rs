#[test]
fn low_priority_cannot_exhaust_frames_or_bytes() {
    for sizes in [[1, 1, 1], [30, 30, 15]] {
        let budget = Budget::new(4, 100);
        let low = sizes.map(|n| budget.reserve_for(Priority::Low, n).unwrap());
        assert!(budget.reserve_for(Priority::Low, 1).is_none());
        let high = budget.reserve_for(Priority::Critical, 25).unwrap();
        assert!(budget.reserve(1).is_none());
        drop((low, high));
        assert!(budget.reserve(100).is_some());
    }
    let budget = Budget::new(4, 100);
    let _first = budget.reserve_for(Priority::Low, 75).unwrap();
    assert!(budget.reserve_for(Priority::Low, 1).is_none());
    assert!(budget.reserve(25).is_some());
}
