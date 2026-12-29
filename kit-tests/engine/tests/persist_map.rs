//! Compare batch updates against an ordered map while retaining the old generation.

use std::collections::BTreeMap;
use std::sync::Arc;

use engine::memstore::MemStorage;
use engine::state::{FrozenDelta, VersionStep};
use engine::storage::{CommitMeta, StorageBatch};
use field::Hash;

#[test]
fn overlapping_batches_preserve_all_pinned_generations() {
    let store = MemStorage::new();
    let initial = (0..512u32)
        .map(|n| {
            (
                (n * 73 % 257).to_be_bytes().to_vec(),
                n.to_be_bytes().to_vec(),
            )
        })
        .collect::<Vec<_>>();
    let mut oracle: BTreeMap<_, _> = initial.iter().cloned().collect();
    let mut base = store
        .initialize(
            initial,
            CommitMeta {
                height: 0,
                hash: Hash::default(),
                marker: vec![],
            },
            vec![],
        )
        .unwrap();
    let mut pinned = vec![];
    for batch in 0..8u8 {
        pinned.push((base.clone(), oracle.clone()));
        let mut parent = base.id();
        let mut steps = vec![];
        for step in 0..16u8 {
            let mut changes = BTreeMap::new();
            for i in 0..32u32 {
                let n = (i * 193 + u32::from(step) * 41 + u32::from(batch)) % 389;
                let key = n.to_be_bytes().to_vec();
                let value = ((n + u32::from(step)) % 4 != 0).then(|| vec![batch, step]);
                if let Some(v) = &value {
                    oracle.insert(key.clone(), v.clone());
                } else {
                    oracle.remove(&key);
                }
                changes.insert(key, value);
            }
            let version = VersionStep::new(
                parent,
                Hash::from([step; 32]),
                Arc::new(FrozenDelta::from_changes(changes)),
            );
            parent = version.child();
            steps.push(version);
        }
        base = store
            .commit_batch(
                base.as_ref(),
                StorageBatch {
                    steps,
                    bodies: vec![],
                    meta_puts: vec![],
                    meta_dels: vec![],
                    state_marker: None,
                },
            )
            .unwrap();
        assert_eq!(base.id(), parent);
    }
    pinned.push((base, oracle));
    for (snapshot, expected) in pinned {
        let mut actual = Vec::new();
        store
            .scan_state(snapshot.as_ref(), &mut |k, v| {
                actual.push((k.to_vec(), v.to_vec()))
            })
            .unwrap();
        assert_eq!(actual, expected.into_iter().collect::<Vec<_>>());
    }
}
