//! Rebuild the compact payment grid representatives with full parent bytes.
use crate::{common::*, s::*, validation::*};
use field::Amount;
pub fn check(b: &Book, g: &Gate, parent: &Snap, p: u64, q: u64, r: u64) {
    let ok = q <= p;
    let available = p + r - q;
    let acts = vec![
        from(b.bb, Amount::mei(p)),
        pay(b.cc, Amount::mei(q)),
        move_hac(b.cc, b.aa, Amount::mei(r)),
        floor(b.aa, Amount::mei(available), 0),
    ];
    let tx = signed(2, &[&b.a, &b.b, &b.c], &[], Amount::mei(1), 0, V - 3, acts);
    let block = g.build(b.mm, &[tx.clone()]);
    let out = g.admit(&b.chain, parent, &block);
    let (s, initial) = if ok {
        (out.unwrap().snapshot, 0)
    } else {
        let reason = failure(out, "insufficient");
        assert!(
            reason.contains(&b.aa.to_readable()),
            "unexpected debtor: {reason}"
        );
        assert_eq!(index(parent, &tx), None);
        assert_eq!(zbal(parent, b.bb), p * ONE);
        assert_eq!(zbal(parent, b.aa), 0);
        assert_eq!(zbal(parent, b.cc), 0);
        let fixed = fund(parent, b.aa, (q - p) * ONE);
        (g.admit(&b.chain, &fixed, &block).unwrap().snapshot, q - p)
    };
    let expected = [(b.aa, initial + available - 1), (b.bb, 0), (b.cc, q - r)];
    let got = expected.map(|(a, _)| zbal(&s, a));
    assert_eq!(got, expected.map(|(_, v)| v * ONE));
    assert_eq!(zbal(&s, b.mm), 9 * ONE);
    let t = totals(&s);
    assert_eq!(t.tx_fee_pay_total_238.uint(), 10_000_000_000);
    assert_eq!(t.tx_fee_got_total_238.uint(), 10_000_000_000);
    note(format!(
        "p={p} q={q} r={r} initial={initial} M,A,B zhu={got:?}"
    ));
    // In the full grid each candidate already contains F(M,p-q+r).
    // Test the entire next-block spend boundary once per distinct balance.
    if ok && p == q && r == 1 {
        b.exact(&s, &expected.map(|(a, v)| (a, v * ONE)));
        for v in [q - r, q - r + 1] {
            if v == 0 {
                continue;
            }
            let tx = signed(
                2,
                &[&b.witness, &b.c],
                &[],
                zhu(1),
                0,
                NOW - 2,
                vec![from(b.cc, Amount::mei(v))],
            );
            let result = b.chain.block(&s, &[tx]);
            if v == q - r {
                assert_eq!(zbal(&result.unwrap(), b.cc), 0)
            } else {
                failure(result, "insufficient");
            }
        }
    }
}
