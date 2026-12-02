#[test]
fn zz_three_way_full_coverage() {
    // The `zz` name only guarantees last-in-order under a serial scheduler.
    // With cargo's default parallel run this test can be scheduled while
    // sibling cases are still recording their hits, so poll until the census
    // closes. Stop early once recording stalls: a filtered/standalone run of
    // this test never sees the missing tags appear, so an unbounded deadline
    // would hang it. Full coverage is only meaningful after a whole-suite run.
    use std::time::{Duration, Instant};
    let poll = Duration::from_millis(500);
    // 120s exceeds the whole three_way wall-clock (~110s in parallel), so a
    // full run can never plateau this long before its last recorder hits;
    // a filtered run of just this test still bails out bounded.
    let no_progress_giveup = Duration::from_secs(120);
    let hard_deadline = Duration::from_secs(600);

    let started = Instant::now();
    let mut last_missing = usize::MAX;
    let mut last_change = Instant::now();
    let missing = loop {
        let cur = super::census::global().missing();
        if cur.len() != last_missing {
            last_missing = cur.len();
            last_change = Instant::now();
        }
        if cur.is_empty() {
            break cur;
        }
        let elapsed = started.elapsed();
        if elapsed >= hard_deadline || last_change.elapsed() >= no_progress_giveup {
            break cur;
        }
        std::thread::sleep(poll);
    };
    if !missing.is_empty() {
        for t in &missing {
            eprintln!("census MISSING: {t}");
        }
    }
    super::census::global().assert_full_coverage();
}
