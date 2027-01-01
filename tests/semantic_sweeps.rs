//! Full bounded integer grids. Release mode runs all 338,350 signed payment
//! candidates plus independently funded counterfactuals and spend witnesses.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use common::*;
#[path = "semantic/ledger/sweep.rs"]
mod payment;
use payment::check;
use s::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use validation::*;
const HEIGHT: u64 = 810001;
fn sweep(limit: u64) {
    let b = Book::new();
    let g = Gate::new(b.mm, HEIGHT, V - 302, V - 2, V);
    let p0 = g.bind(&fund(&b.parent(HEIGHT), b.aa, 0));
    let progress = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let (b, g, p0, progress) = (&b, &g, &p0, &progress);
        for lane in 0..4 {
            scope.spawn(move || {
                for p in (lane + 1..=limit).step_by(4) {
                    let par = fund(p0, b.bb, p * ONE);
                    for q in 1..=limit {
                        let case = if p >= q { "PAY-048" } else { "PAY-049" };
                        let r0 = q.saturating_sub(p) + 1;
                        for r in r0..=q {
                            let id = if limit < 100 {
                                format!("SAMPLE.{case}.{p}.{q}.{r}")
                            } else if p == 1 && q <= 2 {
                                case.to_owned()
                            } else {
                                format!("{case}.{p:03}.{q:03}.{r:03}")
                            };
                            verify(&id, "BLOCK", || check(b, g, &par, p, q, r));
                            progress.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                finish()
            });
        }
    });
    assert_eq!(
        progress.load(Ordering::Relaxed) as u64,
        limit * (limit + 1) * (2 * limit + 1) / 6
    );
}
#[test]
fn small_signed_grid() {
    sweep(3)
}
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "Run the full cross-product with cargo test --release --test semantic_sweeps"
)]
fn full_signed_grid() {
    sweep(100)
}
