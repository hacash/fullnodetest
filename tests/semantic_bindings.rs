//! Restore all opening bytes for the first member of each full payment
//! grid. The coordinates match semantic_sweeps, which uses compact records.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/ledger/sweep.rs"]
mod payment;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use common::*;
use s::*;
use validation::*;

#[test]
fn payment_openings() {
    let b = Book::new();
    let h = 810001;
    let gate = Gate::new(b.mm, h, V - 302, V - 2, V);
    let p0 = gate.bind(&fund(&b.parent(h), b.aa, 0));
    let p = fund(&p0, b.bb, ONE);
    for (k, q) in [("PAY-048", 1), ("PAY-049", 2)] {
        verify(k, "BLOCK", || payment::check(&b, &gate, &p, 1, q, q));
    }
    finish()
}
