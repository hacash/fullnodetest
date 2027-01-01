//! Genesis diamond-name pool allocator: lazily parses the 3870 genesis
//! names out of `minter/initialize.rs` (the single source of truth) and
//! hands them out through a global atomic cursor.
//!
//! Fixed-name and fixed-number scenarios can transfer a diamond permanently.
//! Only the dynamic allocator skips these reservations. Number lookup must
//! always refer to the original, unfiltered genesis order.

use std::sync::{
    OnceLock,
    atomic::{AtomicUsize, Ordering},
};

static NEXT_INDEX: AtomicUsize = AtomicUsize::new(0);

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

fn allocatable_names() -> &'static [&'static str] {
    static POOL: OnceLock<Vec<&'static str>> = OnceLock::new();
    POOL.get_or_init(|| {
        diamond_names()
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, name)| {
                // One-based numbers, as used by by_number and transaction actions.
                match index + 1 {
                    1..=100 => None,            // genesis fixtures
                    201..=230 => None, // opcode transfers, HACD protocol, TEX and fractions
                    1206 | 1557 | 1558 => None, // transfer edges
                    3001..=3014 => None, // governance, staking, lending and DeFi
                    3500 => None,      // deterministic number guard
                    _ => Some(name),
                }
            })
            .collect()
    })
}

fn reserve(n: usize) -> &'static [&'static str] {
    let names = allocatable_names();
    #[allow(deprecated, reason = "try_update is unstable on Rust 1.92")]
    let start = NEXT_INDEX
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |start| {
            start.checked_add(n).filter(|&end| end <= names.len())
        })
        .unwrap_or_else(|start| {
            panic!(
                "Diamond name pool exhausted: requested {n} more, only {} left",
                names.len() - start
            )
        });
    &names[start..start + n]
}

pub fn next() -> &'static str {
    reserve(1)[0]
}

pub fn take(n: usize) -> Vec<&'static str> {
    reserve(n).to_vec()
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
    fn shared_chain_loans_never_reuse_diamonds_from_fixed_transfers() {
        let pool = allocatable_names();
        for (number, name) in [(201, "WYUEHN"), (221, "IYUKIX"), (225, "MVIMTM")] {
            assert_eq!(by_number(number), Some(name));
            assert!(!pool.contains(&name));
        }
        assert_eq!(pool[99], by_number(200).unwrap());
        assert_eq!(pool[100], by_number(231).unwrap());
        assert_eq!(
            pool.iter().collect::<std::collections::HashSet<_>>().len(),
            pool.len()
        );
    }

    #[test]
    fn allocator_uses_full_genesis_diamond_pool() {
        let names = diamond_names();
        assert_eq!(names.len(), 3870);
        assert_eq!(names[0], "WIVWAK");
        assert!(names.contains(&"AIMKAS"));
        assert_eq!(names[names.len() - 1], "MMKEKZ");
    }
}
