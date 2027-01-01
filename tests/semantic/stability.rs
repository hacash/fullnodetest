//! Traverse complete length-two neighborhoods from the actual state
//! returned by each move, including rejection siblings. Replay the routes
//! given by the frozen finite-horizon analyses independently of the pairs.
use crate::s::{Snap, note, publication, verify};
use std::collections::{BTreeMap, BTreeSet};

type Row = Vec<&'static str>;

pub fn requested() -> bool {
    std::env::var_os("SEMANTIC_STABILITY").is_some()
}

fn snapshot(s: &Snap) -> String {
    publication::digest(&publication::materialize(s))
}

pub fn traverse<T: Clone>(
    topic: &str,
    profile: &str,
    nodes: &[Row],
    edges: &[Row],
    initial: T,
    view: impl Fn(&T) -> &Snap,
    apply: impl Fn(&T, &Row, &Row, &Row, u64) -> T,
) {
    let sample = match std::env::var("SEMANTIC_STABILITY").unwrap().as_str() {
        "full" => false,
        "sample" => true,
        v => panic!("Unknown stability selection {v}"),
    };
    let active: BTreeMap<_, _> = nodes
        .iter()
        .filter(|n| n[1] == profile)
        .map(|n| (n[0], n))
        .collect();
    let root = active.values().find(|r| r[2] == "1").unwrap()[0];
    let mut out = BTreeMap::<_, Vec<_>>::new();
    let mut by_id = BTreeMap::new();
    for e in edges.iter().filter(|r| active.contains_key(r[1])) {
        assert!(active.contains_key(e[3]));
        assert!(by_id.insert(e[0], e).is_none());
        out.entry(e[1]).or_default().push(e);
    }
    let mut routes = BTreeMap::new();
    for line in include_str!("../../semantics/review/positions-final.tsv")
        .lines()
        .skip(1)
    {
        let r: Row = line.split('\t').collect();
        if r[1] != topic || r[2] != profile {
            continue;
        }
        let set: BTreeSet<_> = r[8..=11]
            .iter()
            .copied()
            .chain(r[16].split('|'))
            .filter(|s| !matches!(*s, "never" | "here" | "-"))
            .collect();
        assert!(routes.insert(r[3], set).is_none());
    }
    assert_eq!(active.len(), routes.len());
    let step = |from: &T, e: &Row, serial| {
        let a = view(from);
        let start = a.id();
        note(e[0]);
        let after = apply(from, active[e[1]], e, active[e[3]], serial);
        let b = view(&after);
        assert_eq!(start, a.id());
        assert_eq!(
            b.bind().height,
            a.bind().height + u64::from(e[4] == "ACCEPT")
        );
        if e[4] == "REJECT" {
            assert_eq!(e[1], e[3]);
            assert_eq!(start, b.id());
        }
        after
    };
    for (index, (&id, &node)) in active.iter().enumerate() {
        if sample && index != 0 && index != active.len() / 2 && index + 1 != active.len() {
            continue;
        }
        let mut history = initial.clone();
        verify(&format!("STEM.{id}"), "OPENING", || {
            let mut current = root;
            note(format!("ROOT {root} {}", snapshot(view(&initial))));
            for (j, op) in node[3].split(',').filter(|s| *s != "-").enumerate() {
                let e = out[current].iter().find(|r| r[2] == op).unwrap();
                assert_eq!(e[4], "ACCEPT");
                history = step(&history, e, j as u64);
                current = e[3];
            }
            assert_eq!(current, id);
            note(format!("SOURCE {id} {}", snapshot(view(&history))));
        });
        for (j, path) in routes[id].iter().enumerate() {
            verify(&format!("ROUTE.{id}.{j}"), "BLOCK", || {
                let mut current = id;
                let mut live = history.clone();
                for (i, label) in path.split('>').enumerate() {
                    let e = by_id[label];
                    assert_eq!(e[1], current);
                    assert_eq!(e[4], "ACCEPT");
                    live = step(&live, e, 32 + i as u64);
                    current = e[3];
                }
                assert_eq!(active[current][4], "1", "route missed its goal");
                assert_eq!(active[current][5], "1", "route violates its promise");
            });
        }
        for &first in &out[id] {
            verify(&format!("ADJ.{}", first[0]), "BLOCK", || {
                let middle = step(&history, first, 24);
                for &second in &out[first[3]] {
                    // Every action starts at the exact child or at the
                    // unchanged parent, never at a freshly seeded target.
                    let _ = step(&middle, second, 25);
                }
            });
        }
    }
}
