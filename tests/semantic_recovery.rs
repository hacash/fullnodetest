//! The read failure belongs to the local storage interface. The unchanged
//! candidate must be accepted once that interface is healthy again.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;
use common::*;
use field::Amount;
use s::*;
use std::sync::atomic::Ordering;

#[test]
fn local_read_and_retry() {
    let b = Book::new();
    let p = b.parent(H);
    verify("RECOVERY.AST-040", "LOCAL", || {
        let txs = [signed(
            3,
            &[&b.a],
            &[],
            zhu(1),
            72,
            NOW - 10,
            vec![select(
                1,
                1,
                vec![floor(b.bb, Amount::mei(1), 0), pay(b.cc, Amount::mei(3))],
            )],
        )];
        let candidate = b.chain.candidate(&p, &txs);
        let (broken, hit) = fault::ReadFailure::Account.apply(&p);
        assert_eq!(p.id(), broken.id());
        failure(b.chain.run(&broken, &candidate), "AST balance interrupted");
        focal_block();
        assert!(hit.load(Ordering::SeqCst));
        let e = b
            .chain
            .engine
            .execute_block(broken.clone(), &candidate, &b.chain.engine.cap_strict())
            .err()
            .unwrap();
        assert!(e.is_fatal(), "{e:?}");
        let report = meter::measure(&b.chain, &broken, &txs, 0);
        assert_eq!(report.cost[3], 40);
        assert_eq!(report.error.as_ref().unwrap().code, 581u16);
        note(format!(
            "Fatal local read. Cost {:?}, {:?}",
            report.cost, report.error
        ));
        let out = b.chain.run(&p, &candidate).unwrap();
        assert_eq!(zbal(&out.snapshot, b.cc), 3 * ONE);
        assert_eq!(zbal(&out.snapshot, b.bb), 0);
        assert_eq!(zbal(&p, b.cc), 0);
        assert_eq!(zbal(&p, b.bb), 0);
    });
    finish();
}
