#[test]
fn repeated_relays_do_not_refresh_fifo_order() {
    let hash = |n: usize| {
        let mut bytes = [0; 32];
        bytes[..8].copy_from_slice(&(n as u64).to_be_bytes());
        Hash::from(bytes)
    };
    let mut recent = RecentTransactions::default();
    for i in 0..TX_KNOWLEDGE {
        recent.remember(hash(i));
    }
    recent.remember(hash(0));
    assert_eq!(recent.order.len(), TX_KNOWLEDGE);
    recent.remember(hash(TX_KNOWLEDGE));
    assert_eq!(recent.hashes.len(), TX_KNOWLEDGE);
    assert!(!recent.hashes.contains(&hash(0)));
    assert!(recent.hashes.contains(&hash(1)));
}
