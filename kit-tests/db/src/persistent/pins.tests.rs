#[test]
fn reports_only_older_generations_and_releases_same_tick_pins() {
    let pins = Arc::new(Mutex::new(Pins::default()));
    let t = Instant::now();
    let hold = |start, expected| {
        assert_eq!(pins.lock().unwrap().register(start), expected);
        Pin {
            pins: Arc::clone(&pins),
            start,
        }
    };
    let oldest = hold(t, None);
    drop(hold(t, None));
    let next = hold(t + LONG_HOLD, None);
    let one = Duration::from_secs(1);
    let report = t + LONG_HOLD + one;
    let latest = hold(report, Some(LONG_HOLD + one));
    drop(hold(report + one, None));
    drop(oldest);
    drop(hold(report + REPORT_INTERVAL, Some(REPORT_INTERVAL + one)));
    drop((next, latest));
    assert!(pins.lock().unwrap().live.is_empty());
}
