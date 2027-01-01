//! PAY-050 has 2.1 quadrillion inputs. This suite keeps separate evidence
//! for the affine obligation, byte transitions and actual signed blocks.
//! The large deterministic sample is not an exhaustive execution claim.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use common::*;
use field::{Address, Amount, Encode, SatoshiAuto};
use protocol::transfer::TransferSatFromTo;
use s::*;
use std::collections::BTreeSet;
use validation::*;
const K: u64 = 2_100_000_000_000_000;
const AT: u64 = 810001;
fn sent(src: Address, dst: Address, n: u64) -> Act {
    Act::TransferSatFromTo(TransferSatFromTo::new(src.into(), dst.into(), n.into()))
}
// Independent division-based encoding. The first byte stores a base-32
// high digit and the number of following base-256 digits.
fn digits(mut n: u64) -> Vec<u8> {
    let mut v = vec![];
    while n >= 32 {
        v.push((n % 256) as u8);
        n /= 256
    }
    v.push(n as u8 + 32 * v.len() as u8);
    v.reverse();
    v
}
fn check_slot(p: &Snap, a: Address, h: u64, n: u64) {
    let b = bal(p, a);
    assert_eq!(b.hacash, Amount::mei(h));
    assert_eq!(b.satoshi.uint(), n);
    assert_eq!(b.satoshi.encode(), digits(n));
    assert_eq!(b.diamond.to_diamond().unwrap().uint(), 0);
    assert!(b.assets.as_list().is_empty());
}
fn one(book: &Book, g: &Gate, p: &Snap, n: u64) {
    let (m, a, b) = (book.aa, book.bb, book.cc);
    let mut p = p.clone();
    for (who, qty) in [(a, n), (b, K - n)] {
        let mut h = bal(&p, who);
        h.satoshi = SatoshiAuto::from_satoshi(&qty.into()).unwrap();
        p = put(&p, who, h)
    }
    check_slot(&p, a, 3, n);
    check_slot(&p, b, 5, K - n);
    let tx = signed(
        2,
        &[&book.a, &book.b],
        &[],
        Amount::mei(1),
        0,
        NOW - 299,
        vec![
            move_hac(a, b, Amount::mei(2)),
            sent(a, b, n),
            floor(b, Amount::mei(7), K),
            floor(a, Amount::mei(1), 0),
        ],
    );
    let out = g.admit(&book.chain, &p, &g.build(book.mm, &[tx])).unwrap();
    let s = &out.snapshot;
    check_slot(s, a, 1, 0);
    check_slot(s, b, 7, K);
    check_slot(s, m, 0, 0);
    assert_eq!(zbal(s, book.mm), 9 * ONE);
    let tx = signed(
        2,
        &[&book.witness, &book.c],
        &[],
        Amount::mei(1),
        0,
        NOW - 2,
        vec![
            sent(b, a, n),
            floor(a, Amount::mei(1), n),
            floor(b, Amount::mei(7), K - n),
        ],
    );
    let end = book.chain.block(s, &[tx]).unwrap();
    check_slot(&end, a, 1, n);
    check_slot(&end, b, 7, K - n);
    note(format!(
        "s={n} initial_B={} closed_A=0 closed_B={K} returned={n}",
        K - n
    ));
}
fn points(large: bool) -> BTreeSet<u64> {
    let mut samples = BTreeSet::new();
    for bit in 0..52 {
        for q in [1u64 << bit, (1u64 << bit) - 1, (1u64 << bit) + 1] {
            if q <= K {
                samples.extend([q, K - q])
            }
        }
    }
    // Every possible isolated value of each byte. Mirror in the other
    // balance and carry into every higher position from below.
    for j in 0..7 {
        let w = 256u64.pow(j);
        for digit in 0..=255 {
            let t = w * digit;
            for v in [t, t + w - 1, K % w + t] {
                if v <= K {
                    samples.extend([v, K - v])
                }
            }
        }
    }
    if large {
        samples.extend(partition().0);
        // Every two-byte suffix appears on both legs, and one point from
        // each of 65536 equal-width bands of the full numerical interval.
        for i in 0..65536u64 {
            let wide = ((2 * i as u128 + 1) * K as u128 / 131072) as u64;
            samples.insert(wide / 65536 * 65536 + i);
        }
    }
    samples.remove(&0);
    samples.remove(&K);
    samples
}
fn run(large: bool) {
    let cases = points(large);
    let count = cases.len();
    let mut covered = vec![false; 65536];
    for &n in &cases {
        assert!((1..K).contains(&n));
        covered[n as u16 as usize] = true
    }
    if large {
        assert!(covered.into_iter().all(|x| x))
    }
    let cases = cases.into_iter().collect::<Vec<_>>();
    let bank = Book::new();
    let g = Gate::new(bank.mm, AT, V - 302, V - 2, V);
    let p = g.bind(&fund(
        &fund(&fund(&bank.parent(AT), bank.aa, ONE), bank.bb, 3 * ONE),
        bank.cc,
        5 * ONE,
    ));
    std::thread::scope(|scope| {
        let (bank, g, p, cases) = (&bank, &g, &p, &cases);
        for lane in 0..4 {
            scope.spawn(move || {
                for &n in cases.iter().skip(lane).step_by(4) {
                    let id = if large {
                        format!("PAY-050.{n:016}")
                    } else {
                        format!("SAMPLE.PAY-050.{n:016}")
                    };
                    verify(&id, "BLOCK", || one(bank, g, p, n))
                }
                finish()
            });
        }
    });
    eprintln!("Signed samples {count}, K checked by semantic_ledger");
}
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "Run all width, carry and band witnesses in release mode"
)]
fn sat_partitions() {
    run(true)
}
#[test]
fn sat_boundaries() {
    let b = Book::new();
    let g = Gate::new(b.mm, AT, V - 302, V - 2, V);
    let p = g.bind(&fund(
        &fund(&fund(&b.parent(AT), b.aa, ONE), b.bb, 3 * ONE),
        b.cc,
        5 * ONE,
    ));
    for n in [1, 31, 32, 8191, 8192, K / 2, K - 1, K] {
        verify(&format!("SAMPLE.PAY-050.{n}"), "BLOCK", || {
            one(&b, &g, &p, n)
        });
    }
    finish()
}

// Closures of integer intervals under the two simultaneous Fold64 widths.
// A lower suffix induces a borrow into byte j precisely when it exceeds
// K mod 256^j. Each residue strip repeats with period 256^(j+1).
fn partition() -> (BTreeSet<u64>, usize, usize) {
    let widths: Vec<_> = (0..=6)
        .map(|i| {
            let end = 32 * 256u64.pow(i) - 1;
            let first = if i == 0 { 0 } else { 32 * 256u64.pow(i - 1) };
            (first, end.min(K))
        })
        .collect();
    let mut samples = BTreeSet::new();
    let mut ranges = vec![];
    let mut strips = 0;
    for (i, &(a0, a1)) in widths.iter().enumerate() {
        for (j, &(b0, b1)) in widths.iter().enumerate() {
            let lo = a0.max(K - b1).max(1);
            let hi = a1.min(K - b0);
            if lo > hi {
                continue;
            }
            ranges.push((lo, hi));
            samples.extend([lo, hi]);
            for byte in 0..7 {
                let w = 256u64.pow(byte);
                let period = 256 * w;
                let mut total = 0;
                for d in 0..256u64 {
                    for (from, to, borrow) in [(0, K % w, 0u64), (K % w + 1, w - 1, 1u64)] {
                        if from > to {
                            continue;
                        }
                        let (l, r) = (d * w + from, d * w + to);
                        // Count integers below t, then subtract two prefix counts.
                        let below = |t: u64| {
                            (t / period) * (r - l + 1)
                                + (t % period).saturating_sub(l).min(r - l + 1)
                        };
                        let size = below(hi + 1) - below(lo);
                        if size == 0 {
                            continue;
                        }
                        strips += 1;
                        total += size;
                        let base = lo / period * period;
                        let first = if lo % period > r {
                            base + period + l
                        } else {
                            lo.max(base + l)
                        };
                        let base = hi / period * period;
                        let last = if hi % period < l {
                            base - period + r
                        } else {
                            hi.min(base + r)
                        };
                        assert!(lo <= first && first <= last && last <= hi);
                        for n in [first, last] {
                            samples.insert(n);
                            assert_eq!((digits(n).len(), digits(K - n).len()), (i + 1, j + 1));
                            assert_eq!(n / w % 256, d);
                            assert_eq!(u64::from(n % w > K % w), borrow);
                            let other = (K - n) / w % 256;
                            let k = K / w % 256;
                            assert_eq!((d + other + borrow) % 256, k);
                            assert_eq!((d + other + borrow) / 256, u64::from(d + borrow > k));
                        }
                    }
                }
                assert_eq!(total, hi - lo + 1);
            }
        }
    }
    ranges.sort();
    let mut start = 1;
    for &(lo, hi) in &ranges {
        assert_eq!(lo, start);
        start = hi + 1;
    }
    assert_eq!(start, K + 1);
    (samples, ranges.len(), strips)
}

// Count every n once with a separate little-endian subtraction automaton.
// At a state (borrow,nonzero), every next digit has exactly one complement.
// The inverse addition must output K's corresponding byte and carry out
// precisely the next borrow. Only a nonzero n with final borrow 0 survives.
fn count_domain() -> u128 {
    let mut paths = [[1u128, 0], [0, 0]];
    for k in K.to_le_bytes() {
        let mut next = [[0u128; 2]; 2];
        for (incoming, prior) in paths.iter().enumerate() {
            for (nz, &count) in prior.iter().enumerate() {
                for d in 0..256i16 {
                    let rest = k as i16 - d - incoming as i16;
                    let b = rest.rem_euclid(256);
                    let outgoing = usize::from(rest < 0);
                    assert_eq!(d + b + incoming as i16, k as i16 + 256 * outgoing as i16);
                    next[outgoing][nz.max(usize::from(d > 0))] += count;
                }
            }
        }
        paths = next;
    }
    assert_eq!(paths[0][0], 1);
    assert_eq!(paths[1][0], 0);
    assert_eq!(paths.iter().flatten().sum::<u128>(), 1u128 << 64);
    paths[0][1]
}

#[test]
fn sat_arithmetic_and_encoding() {
    use field::Decode;
    verify("PAY-050.DOMAIN", "ALGEBRA", || {
        assert_eq!(SatoshiAuto::MAX, K);
        assert!(SatoshiAuto::from_satoshi(&(K + 1).into()).is_err());
        assert_eq!(count_domain(), K as u128);
        let (samples, pairs, strips) = partition();
        for &n in &samples {
            for x in [n, K - n] {
                let encoded = digits(x);
                let val = SatoshiAuto::from_satoshi(&x.into()).unwrap();
                assert_eq!(val.encode(), encoded);
                let mut stream = encoded.clone();
                stream.extend([0x6b, 0xa7]);
                let (got, len) = SatoshiAuto::decode(&stream, ()).unwrap();
                assert_eq!(got.uint(), x);
                assert_eq!(len, encoded.len());
                assert!(SatoshiAuto::decode(&encoded[..len - 1], ()).is_err());
                let mut padded = vec![(len as u8) << 5, encoded[0] & 31];
                padded.extend(&encoded[1..]);
                assert!(SatoshiAuto::decode(&padded, ()).is_err());
            }
        }
        note(format!(
            "{K} arithmetic paths, {pairs} width pairs, {strips} nonempty digit and borrow strips, {} distinct witnesses. Partition argument only. Execution evidence has separate identifiers.",
            samples.len()
        ));
    });
    finish();
}
