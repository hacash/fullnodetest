//! Compatibility with the sequential owned-form operations and the typed state codec.
use base::corestate::{
    diamond_owned_append, diamond_owned_key, diamond_owned_move, diamond_owned_push_one,
    read_typed, CoreState, CoreStateRead,
};
use base::state::{StateLayer, StateRead};
use field::{
    Address, BytesW4, DiamondName, DiamondNameListMax200 as Batch,
    DiamondNameListMax60000 as LongBatch, DiamondOwnedForm as Form, Encode,
};
use std::{collections::BTreeMap, sync::Mutex};
use sys::Ret;

fn name(mut id: usize) -> DiamondName {
    let mut bytes = [0; 6];
    for c in &mut bytes {
        *c = b"WTYUIAHXVMEKBSZN"[id % 16];
        id /= 16;
    }
    DiamondName::from(bytes)
}

fn address(id: u8) -> Address {
    let mut bytes = [id; 21];
    bytes[0] = 0;
    Address::from(bytes)
}

fn raw(bytes: Vec<u8>) -> Form {
    Form {
        names: BytesW4::from(bytes).unwrap(),
    }
}

fn form(ids: impl IntoIterator<Item = usize>) -> Form {
    let mut bytes = Vec::new();
    for id in ids {
        bytes.extend_from_slice(name(id).as_ref());
    }
    raw(bytes)
}

// Only aligned records participate in duplicate checks. A malformed suffix
// remains in place even when more names are appended.
fn reference_push(mut bytes: Vec<u8>, names: &[DiamondName]) -> Form {
    for n in names {
        if bytes.len() % 6 != 0 || !bytes.chunks_exact(6).any(|b| b == n.as_ref()) {
            bytes.extend_from_slice(n.as_ref());
        }
    }
    raw(bytes)
}

#[test]
fn batches_keep_first_occurrence_and_input_order() {
    for n in [0, 1, 20, 63, 64, 255, 256, 511, 512, 999, 1000, 1024, 4198] {
        let initial = form(0..n);
        for m in [1, 31, 32, 63, 64, 65, 127, 128, 199, 200] {
            for start in [0, n.saturating_sub(m), n.saturating_sub(m / 2), n] {
                let names = Batch::from((start..start + m).rev().map(name).collect()).unwrap();
                let mut actual = initial.clone();
                let expected = reference_push(initial.names.to_vec(), names.as_list());
                actual.push(&names).unwrap();
                assert_eq!(actual, expected);
                actual.push(&names).unwrap();
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn duplicates_invalid_bytes_and_empty_lists_preserve_legacy_behavior() {
    let batch = Batch::from((0..200).map(name).collect()).unwrap();
    let mut base = form((0..2048).map(|i| (i % 128) * 2)).names.into_vec();
    base[12..18].fill(0xff);
    for extra in 0..6 {
        let mut bytes = base.clone();
        bytes.resize(base.len() + extra, 0xfc);
        let mut actual = raw(bytes.clone());
        actual.push(&Batch::default()).unwrap();
        assert_eq!(actual.names.as_ref(), bytes);
        let expected = reference_push(bytes, batch.as_list());
        actual.push(&batch).unwrap();
        assert_eq!(actual, expected);
        let expected = reference_push(expected.names.into_vec(), batch.as_list());
        actual.push(&batch).unwrap();
        assert_eq!(actual, expected);
    }
    assert!(Batch::from(vec![name(3), name(3)]).is_err());
    assert!(LongBatch::from(vec![name(3), name(3)]).is_err());
}

#[test]
fn single_remove_matches_first_position_and_last_slot_replacement() {
    for n in [0, 1, 2, 20, 256, 4198, 14321] {
        let mut ids: Vec<_> = (0..n).collect();
        if n > 3 {
            ids[n - 1] = 1;
        }
        for id in [0, 1, n / 2, n.saturating_sub(1), n + 1] {
            let mut expected = ids.clone();
            let result = match expected.iter().position(|&x| x == id) {
                Some(i) => {
                    expected.swap_remove(i);
                    Ok(1)
                }
                None => Err(sys::Error::fault("diamond names not found in owned form")),
            };
            let mut direct = form(ids.clone());
            let mut listed = direct.clone();
            assert_eq!(direct.drop_one(&name(id)), result);
            assert_eq!(listed.drop(&Batch::one(name(id)).unwrap()), result);
            assert_eq!(direct, form(expected));
            assert_eq!(listed, direct);
        }
    }
}

#[test]
fn removal_validates_in_order_and_preserves_partial_failure() {
    let invalid = DiamondName::from([0xff; 6]);
    for mut f in [form(0..3), raw(vec![0; 7])] {
        let old = f.clone();
        assert_eq!(
            f.drop_one(&invalid).unwrap_err(),
            Batch::one(invalid).unwrap_err()
        );
        assert_eq!(f, old);
    }
    let mut bad = raw(vec![1; 7]);
    for list in [Batch::default(), Batch::one(name(1)).unwrap()] {
        assert_eq!(
            bad.drop(&list),
            Err(sys::Error::fault("DiamondOwnedForm names length invalid"))
        );
        assert_eq!(bad.names.as_ref(), &[1; 7]);
    }
    let mut f = form(0..4);
    assert_eq!(f.drop(&Batch::default()), Ok(0));
    assert_eq!(
        f.drop(&Batch::from(vec![name(1), name(9)]).unwrap()),
        Err(sys::Error::fault("diamond names not found in owned form"))
    );
    assert_eq!(f, form([0, 3, 2, 3]));
    let mut f = form(0..6);
    assert_eq!(
        f.drop(&Batch::from(vec![name(0), name(5), name(2)]).unwrap()),
        Ok(3)
    );
    assert_eq!(f, form([4, 1, 3]));
}

struct Store {
    policy: chain_policy::ChainPolicy,
    rows: BTreeMap<Vec<u8>, Vec<u8>>,
    calls: Mutex<Vec<(char, u8)>>,
    fail: Option<u8>,
}

impl Store {
    fn put(&mut self, id: u8, bytes: Vec<u8>) {
        self.rows
            .insert(diamond_owned_key(&address(id)).to_vec(), bytes);
    }
    fn value(&self, id: u8) -> Option<&[u8]> {
        self.rows
            .get(diamond_owned_key(&address(id)).as_slice())
            .map(Vec::as_slice)
    }
    fn record(&self, op: char, key: &[u8]) {
        assert_eq!(key, diamond_owned_key(&address(key[2])));
        self.calls.lock().unwrap().push((op, key[2]));
    }
}

impl Default for Store {
    fn default() -> Self {
        Self {
            policy: chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap(),
            rows: Default::default(),
            fail: None,
            calls: Default::default(),
        }
    }
}
impl StateRead for Store {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.policy.context()
    }
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.record('r', key);
        if self.fail == Some(key[2]) {
            return Err(sys::errc(sys::codes::STORAGE_READ_FAILED, "read failed"));
        }
        Ok(self.rows.get(key).cloned())
    }
}
impl StateLayer for Store {
    fn set(&mut self, key: &[u8], value: Vec<u8>) {
        self.record('w', key);
        self.rows.insert(key.to_vec(), value);
    }
    fn del(&mut self, key: &[u8]) {
        self.record('d', key);
        self.rows.remove(key);
    }
}

#[test]
fn state_reads_match_typed_codec_including_trailing_and_short_values() {
    let a = address(7);
    let mut store = Store::default();
    let mut cases = vec![
        None,
        Some(vec![]),
        Some(vec![0, 0, 1]),
        Some(vec![0xff; 4]),
        Some(vec![0, 0, 0, 2, 0]),
    ];
    for n in [0, 1, 5, 6, 7, 120, 4096, 65536, 85926] {
        let v = raw(vec![7; n]).encode();
        cases.push(Some(v.clone()));
        cases.push(Some([v.as_slice(), &[3, 4]].concat()));
        cases.push(Some(v[..v.len() - 1].to_vec()));
    }
    for v in cases {
        if let Some(bytes) = v {
            store.put(7, bytes);
        }
        let expected = read_typed::<Form>(&store, &diamond_owned_key(&a));
        assert_eq!(CoreStateRead::wrap(&store).diamond_owned(&a), expected);
        assert_eq!(CoreState::wrap(&mut store).diamond_owned(&a), expected);
    }
    store.fail = Some(7);
    assert_eq!(
        CoreStateRead::wrap(&store).diamond_owned(&a),
        read_typed::<Form>(&store, &diamond_owned_key(&a))
    );
}

#[test]
fn state_updates_reencode_only_the_declared_length_even_on_duplicate() {
    for n in [0, 1, 20, 256, 4198, 14321] {
        let mut store = Store::default();
        let old = form(0..n);
        store.put(7, [old.encode(), vec![0x5a; 3]].concat());
        for _ in 0..2 {
            diamond_owned_push_one(&mut store, &address(7), &name(0)).unwrap();
        }
        assert_eq!(store.value(7).unwrap(), form(0..n.max(1)).encode());
        assert_eq!(
            *store.calls.lock().unwrap(),
            [('r', 7), ('w', 7), ('r', 7), ('w', 7)]
        );
    }
    let mut store = Store::default();
    diamond_owned_append(&mut store, &address(7), LongBatch::default()).unwrap();
    assert_eq!(store.value(7).unwrap(), [0; 4]);
    let invalid = DiamondName::from([0; 6]);
    diamond_owned_push_one(&mut store, &address(7), &invalid).unwrap();
    assert_eq!(store.value(7).unwrap(), raw(vec![0; 6]).encode());
}

#[test]
fn long_append_matches_sequential_order_across_overlaps_and_boundaries() {
    for n in [0, 20, 1024, 4198] {
        let before = form(0..n);
        let mut store = Store::default();
        store.put(7, before.encode());
        let batch = LongBatch::from((0..600).map(|i| name(i * 3)).rev().collect()).unwrap();
        let expected = reference_push(before.names.into_vec(), batch.as_list()).encode();
        for _ in 0..2 {
            diamond_owned_append(&mut store, &address(7), batch.clone()).unwrap();
            assert_eq!(store.value(7).unwrap(), expected);
        }
    }
}

#[test]
fn move_writes_source_before_reading_receiver_and_keeps_order_on_failure() {
    let (from, to) = (address(7), address(8));
    let one = Batch::one(name(1)).unwrap();
    for empty in [true, false] {
        for mode in 0..4 {
            let mut s = Store::default();
            s.put(7, if empty { form([1]) } else { form(0..5) }.encode());
            if mode == 1 {
                s.put(8, vec![1, 2]);
            }
            if mode == 2 {
                s.fail = Some(8);
            }
            if mode == 3 {
                s.put(8, form([3, 1, 4]).encode());
            }
            let expected = read_typed::<Form>(&s, &diamond_owned_key(&to)).map(|_| ());
            s.calls.lock().unwrap().clear();
            assert_eq!(diamond_owned_move(&mut s, &from, &to, &one), expected);
            let mut calls = vec![('r', 7), (if empty { 'd' } else { 'w' }, 7), ('r', 8)];
            if expected.is_ok() {
                calls.push(('w', 8));
                assert_eq!(
                    s.value(8).unwrap(),
                    if mode == 3 {
                        form([3, 1, 4])
                    } else {
                        form([1])
                    }
                    .encode()
                );
            }
            assert_eq!(*s.calls.lock().unwrap(), calls);
            if empty {
                assert!(s.value(7).is_none());
            } else {
                assert_eq!(s.value(7).unwrap(), form([0, 4, 2, 3]).encode());
            }
        }
    }
}

#[test]
fn sparse_new_names_keep_order_when_the_remaining_search_changes() {
    // The 16/17 boundary is exercised both before and during the indexed scan.
    // Existing names include matches late in the record and a repeated slot.
    let initial = form((0..2048).chain([7]));
    for m in [64, 65, 200] {
        for fresh in [0, 1, 4, 15, 16, 17, 32] {
            for rotation in [0, 1, m / 2, m - 1] {
                let mut ids: Vec<_> = (0..m - fresh)
                    .map(|i| if i % 7 == 6 { 2047 - i } else { i })
                    .chain(3000..3000 + fresh)
                    .collect();
                ids.rotate_left(rotation);
                let names = Batch::from(ids.into_iter().map(name).collect()).unwrap();
                let mut actual = initial.clone();
                let expected = reference_push(initial.names.to_vec(), names.as_list());
                actual.push(&names).unwrap();
                assert_eq!(actual, expected);
                actual.push(&names).unwrap();
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn matches_need_all_six_bytes_even_with_shared_prefixes_and_suffixes() {
    let mut actual = form([0, 1, 1 << 16, 1 << 20]);
    let incoming = Batch::from(
        [1 << 16, 1 << 20, 2 << 16, 2 << 20, 2, 3]
            .map(name)
            .to_vec(),
    )
    .unwrap();
    let expected = form([0, 1, 1 << 16, 1 << 20, 2 << 16, 2 << 20, 2, 3]);
    actual.push(&incoming).unwrap();
    assert_eq!(actual, expected);
    for n in &incoming {
        actual.push_one(n).unwrap();
    }
    assert_eq!(actual, expected);
}

// The oracle consumes and re-encodes typed records, never the state's update buffer.
fn typed_move(s: &mut Store, batch: &Batch) -> Ret<()> {
    let mut src = read_typed::<Form>(s, &diamond_owned_key(&address(7)))?
        .ok_or_else(|| sys::Error::fault("diamond owner record not found"))?;
    // Use an independent swap-remove model for the source. A failed
    // removal does not publish the partially changed local form.
    let (slots, trailing) = src.names.as_chunks::<6>();
    if !trailing.is_empty() {
        return Err(sys::Error::fault("DiamondOwnedForm names length invalid"));
    }
    let mut remaining: std::collections::BTreeSet<_> =
        batch.as_list().iter().map(|n| n.as_ref()).collect();
    let mut slots = slots.to_vec();
    let mut i = 0;
    while i < slots.len() && !remaining.is_empty() {
        if remaining.remove(slots[i].as_slice()) {
            slots.swap_remove(i);
        } else {
            i += 1;
        }
    }
    if !remaining.is_empty() {
        return Err(sys::Error::fault("diamond names not found in owned form"));
    }
    src = raw(slots.concat());
    if src.names.length() == 0 {
        s.del(&diamond_owned_key(&address(7)));
    } else {
        s.set(&diamond_owned_key(&address(7)), src.encode());
    }
    let dst = read_typed::<Form>(s, &diamond_owned_key(&address(8)))?.unwrap_or_default();
    let new = reference_push(dst.names.into_vec(), batch.as_list());
    s.set(&diamond_owned_key(&address(8)), new.encode());
    Ok(())
}

#[test]
fn state_move_matches_typed_rows_and_call_order_across_size_boundaries() {
    for n in [0, 1, 2, 20, 64, 255, 1024, 4198, 14321] {
        for count in [1, 16, 64, 200] {
            let batch = Batch::from((0..count).rev().map(name).collect()).unwrap();
            for mode in 0..10 {
                let mut s = Store::default();
                let mut src = form(0..n).encode();
                let mut dst = form((0..n).map(|i| 2 * i)).encode();
                match mode {
                    0 => {}
                    1 => src.extend_from_slice(&[8, 9]),
                    2 => dst.extend_from_slice(&[3; 8]),
                    3 => src = raw(vec![7; 7]).encode(),
                    4 => dst = raw(vec![5; 13]).encode(),
                    5 => {
                        dst.pop();
                    }
                    6 => s.fail = Some(7),
                    7 => s.fail = Some(8),
                    8 => src = form((0..n).chain([0, 1])).encode(),
                    _ => dst = form(0..count).encode(),
                }
                s.put(7, src);
                s.put(8, dst);
                let mut expected = Store {
                    rows: s.rows.clone(),
                    fail: s.fail,
                    ..Store::default()
                };
                let old = typed_move(&mut expected, &batch);
                assert_eq!(
                    diamond_owned_move(&mut s, &address(7), &address(8), &batch),
                    old,
                    "n={n}, count={count}, mode={mode}"
                );
                assert_eq!(
                    s.calls.into_inner().unwrap(),
                    expected.calls.into_inner().unwrap()
                );
                assert_eq!(s.rows, expected.rows);
            }
        }
    }
}

#[test]
fn state_append_preserves_non_aligned_payloads_and_rejects_bad_prefixes() {
    let batch = LongBatch::from((0..200).map(name).collect()).unwrap();
    for n in [0, 1, 20, 1024, 14321] {
        for extra in 0..6 {
            let mut payload = form(0..n).names.into_vec();
            payload.extend_from_slice(&[0xee; 5][..extra]);
            let mut s = Store::default();
            s.put(7, raw(payload.clone()).encode());
            diamond_owned_push_one(&mut s, &address(7), &name(0)).unwrap();
            let once = reference_push(payload, &[name(0)]);
            assert_eq!(s.value(7).unwrap(), once.encode());
            diamond_owned_append(&mut s, &address(7), batch.clone()).unwrap();
            let expected = reference_push(once.names.into_vec(), batch.as_list());
            assert_eq!(s.value(7).unwrap(), expected.encode());
        }
    }
    for bytes in [vec![], vec![0; 3], vec![0xff; 4], vec![0, 0, 0, 6, 1]] {
        let mut s = Store::default();
        s.put(7, bytes.clone());
        let err = read_typed::<Form>(&s, &diamond_owned_key(&address(7))).unwrap_err();
        assert_eq!(
            diamond_owned_push_one(&mut s, &address(7), &name(1)),
            Err(err.clone())
        );
        assert_eq!(
            diamond_owned_append(&mut s, &address(7), batch.clone()),
            Err(err)
        );
        assert_eq!(s.value(7).unwrap(), bytes);
        assert_eq!(s.calls.into_inner().unwrap(), [('r', 7); 3]);
    }
}

#[test]
fn max_list_round_trips_and_single_removal_compares_all_six_bytes() {
    let mut s = Store::default();
    let names = LongBatch::from((0..60000).map(name).collect()).unwrap();
    let expected = form(0..60000).encode();
    for _ in 0..2 {
        diamond_owned_append(&mut s, &address(7), names.clone()).unwrap();
        assert_eq!(s.value(7).unwrap(), expected);
    }
    let id = 1 << 16;
    s.put(7, form([0, id, 1, id]).encode());
    diamond_owned_move(
        &mut s,
        &address(7),
        &address(8),
        &Batch::one(name(id)).unwrap(),
    )
    .unwrap();
    assert_eq!(s.value(7).unwrap(), form([0, id, 1]).encode());
    assert_eq!(s.value(8).unwrap(), form([id]).encode());
}

#[test]
fn colliding_prefixes_keep_swap_order_and_partial_frame_bytes() {
    // All queried names share their first four bytes. Only the full six bytes
    // distinguish a hit from a miss, even after a tail slot replaces a hit.
    for n in [2, 20, 255, 256, 1023, 1024, 4198, 14321] {
        let ids = (0..n).map(|i| ((i * 73) % 201) << 16).collect::<Vec<_>>();
        for count in [1, 2, 16, 17, 63, 64, 200] {
            for missing in [false, true] {
                let mut requested = (0..count).map(|i| i << 16).collect::<Vec<_>>();
                if missing {
                    requested[count - 1] = 255 << 16;
                }
                let batch = Batch::from(requested.iter().copied().map(name).collect()).unwrap();
                let mut slots = ids.clone();
                let mut end = n;
                let mut i = 0;
                while i < end && !requested.is_empty() {
                    if let Some(p) = requested.iter().position(|id| *id == slots[i]) {
                        requested.swap_remove(p);
                        end -= 1;
                        slots[i] = slots[end];
                    } else {
                        i += 1;
                    }
                }
                let expected = if requested.is_empty() {
                    slots.truncate(end);
                    Ok(count)
                } else {
                    Err(sys::Error::fault("diamond names not found in owned form"))
                };
                let mut typed = form(ids.iter().copied());
                let mut frame = field::DiamondOwnedFrame::from_exact(typed.encode()).unwrap();
                assert_eq!(typed.drop(&batch), expected);
                assert_eq!(frame.remove(&batch), expected);
                assert_eq!(typed, form(slots));
                assert_eq!(frame.into_bytes(), typed.encode());
            }
        }
    }
}

#[test]
fn colliding_batch_replay_and_failed_receiver_keep_state_trace() {
    let batch = Batch::from((0..200).rev().map(|i| name(i << 16)).collect()).unwrap();
    for n in [255, 256, 1023, 1024, 4198] {
        let src = form((0..n).map(|i| (i % 200) << 16));
        let dst = form((0..n).map(|i| (2 * (i % 128)) << 16));
        let expected = reference_push(dst.names.to_vec(), batch.as_list()).encode();
        let mut frame = field::DiamondOwnedFrame::from_exact(dst.encode()).unwrap();
        for _ in 0..2 {
            frame.push(&batch).unwrap();
            let bytes = frame.into_bytes();
            assert_eq!(bytes, expected);
            frame = field::DiamondOwnedFrame::from_exact(bytes).unwrap();
        }
        for fail in [None, Some(7), Some(8)] {
            let setup = || {
                let mut s = Store {
                    fail,
                    ..Default::default()
                };
                s.put(7, src.encode());
                s.put(8, dst.encode());
                s
            };
            let (mut old, mut new) = (setup(), setup());
            assert_eq!(
                typed_move(&mut old, &batch),
                diamond_owned_move(&mut new, &address(7), &address(8), &batch)
            );
            assert_eq!(
                old.calls.into_inner().unwrap(),
                new.calls.into_inner().unwrap()
            );
            assert_eq!(old.rows, new.rows);
        }
    }
}

#[test]
fn receiver_mid_batches_preserve_order_hits_and_replay_bytes() {
    use field::DiamondOwnedFrame;

    // Straddle both the batch-size and total-comparison cutoffs.
    for (n, k) in [
        (255, 2),
        (256, 2),
        (4198, 1),
        (4198, 16),
        (1927, 17),
        (1928, 17),
        (1023, 32),
        (1024, 32),
        (520, 63),
        (521, 63),
        (1024, 64),
        (4198, 200),
    ] {
        let original = form(0..n);
        for start in [0, 60, 127, 128, n / 2, n - k, n - k / 2, n + 1] {
            let batch = Batch::from((start..start + k).map(name).collect()).unwrap();
            let expected = reference_push(original.names.to_vec(), batch.as_list()).encode();
            let mut frame = DiamondOwnedFrame::from_exact(original.encode()).unwrap();
            for _ in 0..2 {
                frame.push(&batch).unwrap();
                let bytes = frame.into_bytes();
                assert_eq!(bytes, expected, "n={n} k={k} start={start}");
                frame = DiamondOwnedFrame::from_exact(bytes).unwrap();
            }
        }
    }
    // A hit at the front followed by misses, and repeated names in legacy rows.
    let batch = Batch::from(
        std::iter::once(name(127))
            .chain((2048..2079).rev().map(name))
            .collect(),
    )
    .unwrap();
    for extra in 0..6 {
        let mut bytes = form((0..2048).map(|i| i % 256)).names.into_vec();
        bytes.extend_from_slice(&[0xff; 5][..extra]);
        let mut expected = raw(bytes);
        let mut actual = DiamondOwnedFrame::from_exact(expected.encode()).unwrap();
        for _ in 0..2 {
            expected = reference_push(expected.names.into_vec(), batch.as_list());
            actual.push(&batch).unwrap();
            let encoded = actual.into_bytes();
            assert_eq!(encoded, expected.encode());
            actual = DiamondOwnedFrame::from_exact(encoded).unwrap();
        }
    }
}
