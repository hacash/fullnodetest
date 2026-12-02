//! Genesis diamond-name pool allocator: lazily parses the 3870 genesis
//! names out of `minter/initialize.rs` (the single source of truth) and
//! hands them out through a global atomic cursor.
//!
//! Invariants: the cursor starts at 100, so genesis-owned names 0..100 are
//! never re-issued to tests; `next` / `take` panic on exhaustion instead of
//! wrapping (the saturating count in `take`'s panic message covers a
//! cursor already pushed past the pool end by a prior oversized request);
//! `by_number` maps 1-based diamond numbers to names.

use std::sync::{
    OnceLock,
    atomic::{AtomicU32, Ordering},
};

static NEXT_INDEX: AtomicU32 = AtomicU32::new(100);

static GENESIS_DIAMOND_NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();

fn diamond_names() -> &'static [&'static str] {
    GENESIS_DIAMOND_NAMES
        .get_or_init(|| {
            let source = include_str!("../minter/initialize.rs");
            let marker = "let stuff = \"";
            let start = source.find(marker).expect("genesis diamond source marker") + marker.len();
            let rest = &source[start..];
            let end = rest.find("\";").expect("genesis diamond source terminator");
            rest[..end].split(',').collect()
        })
        .as_slice()
}

pub fn next() -> &'static str {
    let names = diamond_names();
    let idx = NEXT_INDEX.fetch_add(1, Ordering::SeqCst) as usize;
    if idx >= names.len() {
        panic!(
            "Diamond name pool exhausted (used {} of {})",
            idx,
            names.len()
        );
    }
    names[idx]
}

pub fn take(n: usize) -> Vec<&'static str> {
    let names = diamond_names();
    let start = NEXT_INDEX.fetch_add(n as u32, Ordering::SeqCst) as usize;
    let end = start + n;
    if end > names.len() {
        // `start` can already sit past the pool end here: a prior oversized
        // take() has consumed its fetch_add before panicking, so the cursor
        // may be beyond `names.len()`. The remaining-count in this message
        // must saturate instead of underflowing (the defensive path itself
        // used to panic with "attempt to subtract with overflow").
        panic!(
            "Diamond name pool exhausted: requested {} more, only {} left",
            n,
            names.len().saturating_sub(start)
        );
    }
    names[start..end].to_vec()
}

pub fn by_number(n: u64) -> Option<&'static str> {
    if n == 0 {
        return None;
    }
    let idx = (n - 1) as usize;
    diamond_names().get(idx).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocator_uses_full_genesis_diamond_pool() {
        let names = diamond_names();
        assert_eq!(names.len(), 3870);
        assert_eq!(names[0], "WIVWAK");
        assert!(names.contains(&"AIMKAS"));
        assert_eq!(names[names.len() - 1], "MMKEKZ");
    }
}
