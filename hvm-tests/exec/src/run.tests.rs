#[cfg(all(test, feature = "builtin"))]
#[test]
fn ordinary_host_yields_keep_the_pending_window() {
    use crate::Builtin;
    use std::time::Duration;
    let rules = Rules {
        policy: &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        cap: &SpaceCap::new(0),
        table: &GasTable::new(0),
        prices: &Prices::default(),
        fitsh: false,
        diagnostics: false,
    };
    for host_at in [255, 256, 257] {
        let mut body = vec![Bytecode::NOP as u8; host_at - 1];
        body.extend([Bytecode::ACTION as u8, 1]);
        body.extend([Bytecode::NOP as u8; 256]);
        let mut work = Work::new(vec![], 0, 0);
        let mut poll = Poll::new(Some(Instant::now() + Duration::from_secs(120)));
        let mut settled = 0;
        let mut run = Run::new(&body, rules, &mut poll, |_| {
            settled += 1;
            Ok(())
        });
        assert!(matches!(
            Builtin.resume(&(), &mut work, &mut run),
            Ok(Stop::Host)
        ));
        assert_eq!(work.pc, host_at - 1);
        assert_eq!(settled, host_at - 1);
        // The host consumes one logical step and two bytes. Make the clock
        // expire while suspended without introducing a timing-sensitive sleep.
        work.pc += 2;
        poll.deadline = Some(Instant::now());
        let mut run = Run::new(&body, rules, &mut poll, |_| {
            settled += 1;
            Ok(())
        });
        let err = Builtin.resume(&(), &mut work, &mut run).err().unwrap();
        assert_eq!(err.0, ItrErrCode::ExecutionDeadline);
        let boundary = if host_at <= 256 { 256 } else { 512 };
        assert_eq!(work.pc, boundary + 1);
        assert_eq!(settled, boundary - 1);
    }
}
