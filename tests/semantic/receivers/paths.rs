//! A node is reachable only by a signed path from its own setup. Cache the
//! immutable results of shared witness prefixes and fork independent probes.
use super::*;
use std::collections::{HashMap, HashSet};

pub(super) trait Model: Sized {
    fn bind(w: &World, profile: &str) -> Self;
    fn start(&self) -> Snap;
    fn check(&self, w: &World, s: &Snap, node: &Row);
    fn run(&self, w: &World, s: &Snap, edge: &Row, serial: u64) -> Snap;
}
fn probes(c: &Row) -> Vec<Vec<&'static str>> {
    let next = c[13];
    let token = next.split_whitespace().next().unwrap();
    if c[0].starts_with("GRT-") {
        if next.starts_with("Compare") {
            return vec![vec!["old"], vec!["fresh"]];
        }
        if next.starts_with("Renew") {
            return vec![vec!["renew", "fresh"]];
        }
        if next.starts_with("Repeat old") {
            return vec![vec!["old", "revoke"]];
        }
        return vec![vec![if next.contains("fresh") {
            "fresh"
        } else {
            "old"
        }]];
    }
    if c[0].starts_with("PEN-") {
        if next.starts_with("Collect") {
            return vec![vec!["collect"]];
        }
        let ops: Vec<_> = next
            .split('.')
            .next()
            .unwrap()
            .split(|c: char| !c.is_alphabetic())
            .filter(|s| {
                matches!(
                    *s,
                    "old" | "fresh" | "renew" | "revoke" | "collect" | "takeO" | "lateO" | "lateN"
                )
            })
            .collect();
        if next.starts_with("Compare") || next.contains("separately") {
            return ops.into_iter().map(|op| vec![op]).collect();
        }
        return vec![ops];
    }
    vec![vec![token]]
}
pub(super) fn paths<T: Model>(topic: &str, nodes: Vec<Row>, edges: Vec<Row>) {
    let w = World::new(topic);
    let mut cached = HashMap::new();
    let mut worlds = HashMap::new();
    let mut start = HashMap::new();
    let mut node = HashMap::new();
    let mut edge = HashMap::new();
    let mut ids = HashMap::new();
    for r in &nodes {
        node.insert(r[0], r);
        if r[2] == "1" {
            start.insert(r[1], r[0]);
            let setup = T::bind(&w, r[1]);
            let snap = setup.start();
            setup.check(&w, &snap, r);
            cached.insert(r[0], snap);
            worlds.insert(r[1], setup);
        }
    }
    for r in &edges {
        edge.insert((r[1], r[2]), r);
        ids.insert(r[0], r);
    }
    if crate::stability::requested() {
        for r in nodes.iter().filter(|n| n[2] == "1") {
            let setup = &worlds[r[1]];
            crate::stability::traverse(
                topic,
                r[1],
                &nodes,
                &edges,
                setup.start(),
                |s| s,
                |p, src, e, dst, serial| {
                    setup.check(&w, p, src);
                    let out = setup.run(&w, p, e, serial);
                    setup.check(&w, &out, dst);
                    out
                },
            );
        }
        finish();
        return;
    }
    let cases = cases(topic);
    let primary: HashSet<_> = cases
        .iter()
        .map(|c| c[15].split(',').next().unwrap())
        .collect();
    let mut count = 0;
    for (index, c) in cases.iter().enumerate() {
        verify(c[0], "BLOCK", || {
            let key = c[15].split(',').next().unwrap();
            let focus = ids[key];
            assert_eq!(focus[4], c[8]);
            let others = edges
                .iter()
                .skip(index)
                .step_by(cases.len())
                .filter(|e| !primary.contains(e[0]));
            for r in std::iter::once(focus).chain(others) {
                let source = node[r[1]];
                let setup = &worlds[source[1]];
                let step = |parent: &Snap, e: &Row, serial: u64| {
                    note(e[0]);
                    setup.check(&w, parent, node[e[1]]);
                    let head = setup.run(&w, parent, e, serial);
                    assert_eq!(
                        head.bind().height,
                        parent.bind().height + u64::from(e[4] == "ACCEPT")
                    );
                    setup.check(&w, &head, node[e[3]]);
                    head
                };
                if !cached.contains_key(r[1]) {
                    let mut n = start[source[1]];
                    for (i, op) in source[3].split(',').enumerate() {
                        let e = edge[&(n, op)];
                        let next = e[3];
                        if !cached.contains_key(next) {
                            let head = step(&cached[n], e, i as u64);
                            cached.insert(next, head);
                        }
                        n = next;
                    }
                    assert_eq!(source[0], n);
                }
                let after = step(&cached[r[1]], r, 10);
                count += 1;
                if r[0] == key {
                    for path in probes(c) {
                        assert!(!path.is_empty(), "missing probe {}", c[13]);
                        let (mut n, mut snap) = (r[3], after.clone());
                        for (i, op) in path.iter().enumerate() {
                            let e = edge
                                .get(&(n, *op))
                                .unwrap_or_else(|| panic!("unknown probe {op} at {n}: {}", c[13]));
                            snap = step(&snap, e, 15 + i as u64);
                            if matches!(topic, "TRI" | "ORD") {
                                assert!(
                                    c[13].contains(e[3]),
                                    "unexpected probe target {} vs {}",
                                    e[3],
                                    c[13]
                                );
                            }
                            n = e[3];
                        }
                    }
                }
            }
        });
    }
    finish();
    assert_eq!(count, edges.len());
}
