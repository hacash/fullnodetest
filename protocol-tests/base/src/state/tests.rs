use std::sync::Arc;

use super::*;

fn layered() -> LayeredState {
    LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())))
}

/// MemKV distinguishes absent (outer None) from deleted (Some(None)).
#[test]
fn memkv_tombstone_semantics() {
    let mut kv = MemKV::new();
    assert!(kv.is_empty());
    assert_eq!(kv.get(b"k"), None, "untouched key is absent");

    kv.put(b"k".to_vec(), vec![1, 2]);
    assert_eq!(kv.get(b"k"), Some(&Some(vec![1, 2])));
    assert_eq!(kv.len(), 1);

    kv.del(b"k".to_vec());
    assert_eq!(
        kv.get(b"k"),
        Some(&None),
        "deleted key is a tracked tombstone"
    );
    assert_eq!(kv.len(), 1, "tombstones count in len");

    kv.put(b"k".to_vec(), vec![3]);
    assert_eq!(
        kv.get(b"k"),
        Some(&Some(vec![3])),
        "put revives a tombstone"
    );
}

/// MemDB::for_each yields values as Some and tombstones as None.
#[test]
fn memdb_for_each_yields_tombstones() {
    let mut kv = MemKV::new();
    kv.put(b"live".to_vec(), vec![9]);
    kv.del(b"gone".to_vec());
    let mut seen: Vec<(Vec<u8>, Option<Vec<u8>>)> = Vec::new();
    kv.for_each(&mut |k, v| seen.push((k.to_vec(), v.map(|s| s.to_vec()))));
    seen.sort();
    assert_eq!(
        seen,
        vec![(b"gone".to_vec(), None), (b"live".to_vec(), Some(vec![9])),]
    );
    assert_eq!(MemDB::len(&kv), 2);
}

/// Overlay writes shadow the base; deletes tombstone; commits merge down;
/// discards drop writes; tombstones survive a commit and cover an older
/// base value.
#[test]
fn layered_overlay_commit_discard_and_tombstone() {
    let base = Arc::new(MemState::new(crate::test_policy().context()));
    base.put(b"old".to_vec(), vec![1]);
    base.put(b"keep".to_vec(), vec![7]);
    let mut st = LayeredState::new(base);

    // Root overlay write shadows the base until tombstoned.
    st.set(b"old", vec![2]);
    assert_eq!(st.get(b"old").unwrap(), Some(vec![2]));
    st.set(b"fresh", vec![5]);
    assert_eq!(st.get(b"fresh").unwrap(), Some(vec![5]));

    // Sub-scope: commit keeps, discard drops. The token names the parent
    // depth, so discarding to it erases the whole sub-scope.
    let t1 = st.push();
    assert_eq!(t1, 0, "first sub-scope sits above the root (depth 0)");
    st.set(b"tmp", vec![3]);
    assert_eq!(st.get(b"tmp").unwrap(), Some(vec![3]));
    st.discard_to(t1).unwrap();
    assert_eq!(st.get(b"tmp").unwrap(), None, "discarded write disappears");

    let t2 = st.push();
    st.set(b"c", vec![30]);
    let deeper = st.push();
    st.set(b"c", vec![31]);
    assert_eq!(deeper, 1, "nested sub-scope token is its parent depth");
    assert_eq!(st.get(b"c").unwrap(), Some(vec![31]));
    st.commit_to(t2).unwrap();
    assert_eq!(
        st.get(b"c").unwrap(),
        Some(vec![31]),
        "inner (newer) write wins on merge"
    );
    assert_eq!(
        st.get(b"fresh").unwrap(),
        Some(vec![5]),
        "root writes survive the merges"
    );

    // Tombstone covering an older value across a commit.
    st.del(b"old");
    st.commit_to(0).unwrap();
    assert_eq!(
        st.get(b"old").unwrap(),
        None,
        "tombstone shadows the base value"
    );
    assert_eq!(st.get(b"keep").unwrap(), Some(vec![7]));

    // Everything above landed in the root overlay.
    assert_eq!(st.get(b"fresh").unwrap(), Some(vec![5]));
}

/// Tokens above the current stack are rejected, and the root overlay
/// can never be committed or discarded away. Depth tokens stay valid
/// (idempotent) while their depth exists.
#[test]
fn layered_token_errors() {
    let mut st = layered();
    assert!(st.commit_top().is_err(), "cannot commit the root overlay");
    assert!(st.discard_top().is_err());
    assert!(st
        .commit_to(3)
        .unwrap_err()
        .msg
        .contains("above the current depth"));
    assert!(st.discard_to(3).is_err());

    let t0 = st.push();
    let t1 = st.push();
    st.commit_to(t1).unwrap(); // collapse the deepest sub-scope
    st.commit_to(t0).unwrap(); // collapse to the root
    assert!(st.commit_to(t1).is_err(), "depth 1 no longer exists");
    assert!(st.discard_to(t1).is_err());
    // Depth 0 (root) remains valid forever.
    st.commit_to(0).unwrap();
    st.discard_to(0).unwrap();
}

/// MemState acts as a functioning base reader.
#[test]
fn mem_state_read() {
    let base = MemState::new(crate::test_policy().context());
    assert_eq!(base.get(b"x").unwrap(), None);
    base.put(b"x".to_vec(), vec![1]);
    assert_eq!(base.get(b"x").unwrap(), Some(vec![1]));
}
