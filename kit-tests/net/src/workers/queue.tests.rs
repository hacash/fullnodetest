#[test]
fn weighted_lanes_preempt_low_bursts_without_starving_any_lane() {
    let mut lanes = Lanes::default();
    for p in [
        Priority::Low,
        Priority::Normal,
        Priority::High,
        Priority::Critical,
    ] {
        for i in 0..16 {
            lanes.push(p, (p, i));
        }
    }
    let mut served = [0; 4];
    for i in 0..15 {
        let (priority, seq) = lanes.next().unwrap();
        if i == 0 {
            assert_eq!(priority, Priority::Critical);
        }
        assert_eq!(seq, served[priority as usize]);
        served[priority as usize] += 1;
    }
    assert_eq!(served, [1, 2, 4, 8]);
}

#[test]
fn opening_status_precedes_blocks_and_requests() {
    let queue = SendQueue::default();
    queue.push(Priority::Low, "previous").unwrap();
    assert_eq!(queue.next(), Some("previous"));
    queue.push(Priority::High, "status").unwrap();
    queue.push(Priority::Normal, "request").unwrap();
    queue.push(Priority::Critical, "block").unwrap();
    assert_eq!(queue.next(), Some("status"));
    assert_eq!(queue.next(), Some("block"));
    assert_eq!(queue.next(), Some("request"));
}
