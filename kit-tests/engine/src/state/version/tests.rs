use std::collections::BTreeMap;

use super::*;
use crate::state::StateDelta;

#[test]
fn delta_roundtrip_and_child_formula() {
    let mut changes = BTreeMap::new();
    changes.insert(vec![1u8, 2], Some(vec![9u8; 5]));
    changes.insert(vec![3u8], None);
    let frozen = FrozenDelta::from_changes(changes.clone());
    let step = VersionStep::new(SnapshotId::new([7u8; 32]), Hash::from([8u8; 32]), {
        Arc::new(frozen.clone())
    });
    step.verify_child().unwrap();

    let decoded = VersionStep::decode(&step.encode()).unwrap();
    assert_eq!(decoded.parent(), step.parent());
    assert_eq!(decoded.child(), step.child());
    assert_eq!(decoded.block_hash(), step.block_hash());
    assert_eq!(decoded.delta().delta_bytes(), frozen.delta_bytes());

    // Forged child is rejected.
    let forged = VersionStep::from_parts_unchecked(
        step.parent(),
        SnapshotId::new([0u8; 32]),
        step.block_hash(),
        Arc::clone(&step.delta()),
    );
    assert!(forged.verify_child().is_err());
    assert!(VersionStep::decode(&forged.encode()).is_err());

    // Delta byte roundtrip.
    let rt = decode_delta_bytes(&frozen.delta_bytes()).unwrap();
    assert_eq!(rt.len(), 2);
    assert_eq!(rt.get(&[3u8][..]), Some(&None));
}

#[test]
fn delta_merge_older_latter_wins() {
    let mut old = StateDelta::new();
    old.put(vec![1u8], vec![10u8]);
    old.del(vec![2u8]);
    let mut new = StateDelta::new();
    new.put(vec![1u8], vec![20u8]);
    new.put(vec![3u8], vec![30u8]);
    // merged = new view: old entries fill gaps, new overrides.
    new.merge_older(&old);
    assert_eq!(new.changes().get(&[1u8][..]).unwrap(), &Some(vec![20u8]));
    assert_eq!(new.changes().get(&[2u8][..]).unwrap(), &None);
    assert_eq!(new.changes().get(&[3u8][..]).unwrap(), &Some(vec![30u8]));
}
