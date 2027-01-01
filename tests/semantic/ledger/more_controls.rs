//! Independent controls for AST-R05 and BLK-R03.
use crate::{common::*, meter, s::*, validation::*};
use field::{Address, Amount};
use protocol::receipt::EventData;

#[test]
fn fixed_height_and_rollback() {
    let b = Book::new();
    verify("CONTROL.AST-018", "BLOCK", || {
        let make = |min| {
            signed(
                3,
                &[&b.a],
                &[],
                zhu(1),
                72,
                V - 605,
                vec![select(
                    min,
                    2,
                    vec![allow(&[7]), interval(H, H), pay(b.bb, Amount::mei(2))],
                )],
            )
        };
        let two = make(2);
        let one = make(1);
        // The right branch is independent of the admitted payment at H.
        // The sibling at H+1 changes only the threshold and the signature.
        for (h, t, mask) in [(H, &two, 6), (H + 1, &two, 0), (H + 1, &one, 4)] {
            let g = Gate::new(b.mm, h, V - 302, V - 2, V);
            let p = g.bind(&b.parent(h));
            assert_eq!(index(&p, t), None);
            assert_eq!(zbal(&p, b.aa), START);
            assert_eq!(zbal(&p, b.bb), 0);
            let txs = std::slice::from_ref(t);
            let report = meter::trace(&b.chain, &p, txs, 0);
            assert_eq!(report.cost, [0, 0, 0, 120]);
            assert_eq!(report.rebate, 0);
            assert_eq!(report.error.is_some(), mask == 0);
            let admitted = g.admit(&b.chain, &p, &g.build(b.mm, txs));
            note(format!(
                "AST-R05 h={h} B=0 J={} error={:?}",
                report.cost[3], report.error
            ));
            if mask == 0 {
                failure(admitted, "must succeed");
                assert_eq!(index(&p, t), None);
                assert_eq!(zbal(&p, b.aa), START);
                assert_eq!(zbal(&p, b.bb), 0);
                continue;
            }
            let out = admitted.unwrap();
            let e = events(&out, 1);
            assert!(e.iter().any(
                |(_, e)| matches!(e, EventData::AstSelect{count:3,selected} if selected==&[mask])
            ));
            assert!(e.iter().any(|(path, _)| path == &[0, 2]));
            let receipt = &out.step.receipts().unwrap().transactions[1];
            assert_eq!((receipt.gas_used, receipt.gas_charged), (120, 120));
            assert_eq!(index(&out.snapshot, t), Some(h));
            assert_eq!(zbal(&out.snapshot, b.aa), START - 2 * ONE - 1 - 120 * 500);
            assert_eq!(zbal(&out.snapshot, b.bb), 2 * ONE);
            note(format!("AST-R05 h={h} selected={mask} path=[0,2] B=2"));
        }
    });
    finish()
}

#[test]
fn author_exception_and_separate_burns() {
    let b = Book::new();
    verify("CONTROL.BLK-016", "BLOCK", || {
        let z = Address::default();
        let fee = 1_000_000;
        let x = signed(
            2,
            &[&b.a],
            &[],
            zhu(fee),
            0,
            V - 603,
            vec![pay(b.bb, Amount::mei(1))],
        );
        for (h, with_x) in [(57599, false), (57599, true), (57600, true)] {
            let g = Gate::new(b.mm, h, V - 302, V - 2, V);
            let p = g.bind(&b.parent(h));
            assert_eq!(zbal(&p, z), 0);
            assert_eq!(recon(&p).blackhole_burn, Amount::zero());
            assert_eq!(reward(h), 1);
            let txs = if with_x {
                std::slice::from_ref(&x)
            } else {
                &[]
            };
            let block = g.build(z, txs);
            let admitted = g.admit(&b.chain, &p, &block);
            if h == 57600 {
                failure(admitted, "private|address|coinbase");
                assert_eq!(index(&p, &x), None);
                assert_eq!(zbal(&p, b.aa), START);
                assert_eq!(zbal(&p, b.bb), 0);
                assert_eq!(recon(&p).blackhole_burn, Amount::zero());
                continue;
            }
            let s = admitted.unwrap().snapshot;
            let burn = ONE + if with_x { fee } else { 0 };
            assert_eq!(zbal(&s, z), 0);
            assert_eq!(recon(&s).blackhole_burn, zhu(burn));
            assert_eq!(
                totals(&s).blackhole_hac_burn_238.uint(),
                u128::from(burn) * 100
            );
            assert_eq!(index(&s, &x), with_x.then_some(h));
            assert_eq!(
                zbal(&s, b.aa),
                if with_x { START - ONE - fee } else { START }
            );
            assert_eq!(zbal(&s, b.bb), if with_x { ONE } else { 0 });
            note(format!(
                "BLK-R03 reward=1 with_x={with_x} burn_zhu={burn} Z=0"
            ));
        }
    });
    finish()
}
