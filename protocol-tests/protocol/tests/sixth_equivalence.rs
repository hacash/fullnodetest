//! Compare state effects with the typed read/encode path, including writes before failure.
use base::corestate::*;
use base::state::{StateLayer, StateRead};
use base::types::{BlockHeader, BlockRef, TxBuilder, BLOCK_INTRO_SIZE};
use field::{Address, Amount, AssetAmt, Balance, Encode, Fold64, Hash, ToJSON};
use protocol::{DefaultPreludeTx, TransferHacTo};
use std::{cell::RefCell, collections::BTreeMap, sync::Mutex};
use sys::{Bytes, Ret};

#[derive(Debug, PartialEq)]
enum Op {
    Read(Vec<u8>),
    Set(Vec<u8>, Vec<u8>),
    Delete(Vec<u8>),
}

struct Store {
    policy: chain_policy::ChainPolicy,
    rows: BTreeMap<Vec<u8>, Vec<u8>>,
    log: Mutex<Vec<Op>>,
    fail: Option<Vec<u8>>,
    spare: usize,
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
            log: Default::default(),
            spare: 0,
        }
    }
}
impl StateRead for Store {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.policy.context()
    }
    fn get(&self, k: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.log.lock().unwrap().push(Op::Read(k.to_vec()));
        if self.fail.as_deref() == Some(k) {
            return Err(sys::errc(sys::codes::STORAGE_READ_FAILED, "injected read"));
        }
        Ok(self.rows.get(k).map(|v| {
            let mut bytes = Vec::with_capacity(v.len() + self.spare);
            bytes.extend_from_slice(v);
            bytes
        }))
    }
}
impl StateLayer for Store {
    fn set(&mut self, k: &[u8], v: Vec<u8>) {
        self.log
            .get_mut()
            .unwrap()
            .push(Op::Set(k.to_vec(), v.clone()));
        self.rows.insert(k.to_vec(), v);
    }
    fn del(&mut self, k: &[u8]) {
        self.log.get_mut().unwrap().push(Op::Delete(k.to_vec()));
        self.rows.remove(k);
    }
}

fn addr(i: u8) -> Address {
    let mut a = [i; 21];
    a[0] = 0;
    Address::from(a)
}

// For positive amounts and supported addresses only. Use the public typed
// setters so that re-encoding, including dropping trailing bytes, is independent.
fn reference(db: &mut Store, a: Address, amt: &Amount, add: bool) -> Ret<Vec<u8>> {
    let mut s = CoreState::wrap(db);
    let mut b = s.balance(&a)?.unwrap_or_default();
    if !add && b.hacash < *amt {
        return Err(sys::revertf!(
            "address {} balance {} is insufficient, at least {}",
            a.to_json(),
            b.hacash.to_fin_string(),
            amt.to_fin_string()
        ));
    }
    b.hacash = if add {
        b.hacash.add_mode_u128(amt)?
    } else {
        b.hacash.sub_mode_u128(amt)?
    };
    b.hacash.check_store_long()?;
    s.balance_set(&a, &b);
    if add && blackhole_engulf(&mut s, &a)? {
        let mut flows = HacReconciliation::read(db)?;
        flows.blackhole_burn = flows.blackhole_burn.add_exact(amt)?;
        db.set(HacReconciliation::KEY, flows.encode());
        total_record_blackhole_hac(&mut CoreState::wrap(db), amt)?;
    }
    Ok(vec![])
}

fn compare(
    mut actual: Store,
    old: impl FnOnce(&mut Store) -> Ret<Vec<u8>>,
    new: impl FnOnce(&mut Store) -> Ret<Vec<u8>>,
) {
    let mut expected = Store {
        rows: actual.rows.clone(),
        fail: actual.fail.clone(),
        spare: actual.spare,
        ..Default::default()
    };
    assert_eq!(old(&mut expected), new(&mut actual));
    assert_eq!(
        expected.log.into_inner().unwrap(),
        actual.log.into_inner().unwrap()
    );
    assert_eq!(expected.rows, actual.rows);
}

#[test]
fn hac_rewrite_retains_other_assets_and_checks_malformed_rows() {
    let a = addr(3);
    let mut composite = Balance::hac(Amount::zhu(255));
    composite.satoshi = field::SatoshiAuto::from_satoshi(&field::Satoshi::from(333u64)).unwrap();
    composite.diamond = field::DiamondNumberAuto::from_diamond(&field::DiamondNumber::from(17u32));
    for serial in 1..=20 {
        composite
            .asset_set(AssetAmt {
                serial: Fold64::from(serial).unwrap(),
                amount: Fold64::from(1111).unwrap(),
            })
            .unwrap();
    }
    let bytes = composite.encode();
    let mut cases = vec![
        None,
        Some(bytes.clone()),
        Some([bytes.clone(), vec![77; 19]].concat()),
    ];
    for n in 0..bytes.len() {
        cases.push(Some(bytes[..n].to_vec()));
    }
    let mut duplicate = composite.clone();
    duplicate.assets.0[1] = duplicate.assets.0[0].clone();
    cases.push(Some(duplicate.encode()));
    for n in [0, 1, 2, 99, 255, 256, 65535, 65536, u64::MAX] {
        cases.push(Some(Balance::hac(Amount::zhu(n)).encode()));
    }
    for raw in cases {
        for spare in [0, 64] {
            for amt in [Amount::zhu(1), Amount::zhu(255), Amount::small(1, 1)] {
                for add in [true, false] {
                    let mut store = Store {
                        spare,
                        ..Default::default()
                    };
                    if let Some(row) = &raw {
                        store.rows.insert(balance_key(&a).to_vec(), row.clone());
                    }
                    compare(
                        store,
                        |s| reference(s, a, &amt, add),
                        |s| {
                            if add {
                                hac_add(s, &a, &amt)
                            } else {
                                hac_sub(s, &a, &amt)
                            }
                        },
                    );
                }
            }
        }
    }
}

#[test]
fn hac_failures_keep_partial_writes_and_blackhole_order() {
    let from = addr(7);
    let amt = Amount::zhu(1);
    for to in [addr(8), BLACKHOLE_ADDR] {
        for fail in [
            None,
            Some(balance_key(&from).to_vec()),
            Some(balance_key(&to).to_vec()),
            Some(diamond_owned_key(&to).to_vec()),
            Some(HacReconciliation::KEY.to_vec()),
            Some(base_total_key().to_vec()),
        ] {
            for row in [vec![0xff], Balance::hac(Amount::zhu(8)).encode()] {
                let mut store = Store {
                    fail: fail.clone(),
                    ..Default::default()
                };
                store.rows.insert(
                    balance_key(&from).to_vec(),
                    Balance::hac(Amount::zhu(10)).encode(),
                );
                store.rows.insert(balance_key(&to).to_vec(), row);
                store
                    .rows
                    .insert(diamond_owned_key(&to).to_vec(), vec![0; 4]);
                compare(
                    store,
                    |s| {
                        reference(s, from, &amt, false)?;
                        reference(s, to, &amt, true)
                    },
                    |s| hac_transfer(s, &from, &to, &amt, false),
                );
            }
        }
    }
}

type Block = BlockRef<TransferHacTo, DefaultPreludeTx>;
thread_local! { static HASH_CALLS: RefCell<Vec<(u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) }; }
fn hash(height: u64, intro: &[u8]) -> Hash {
    HASH_CALLS.with(|calls| calls.borrow_mut().push((height, intro.to_vec())));
    Hash::from(sys::calculate_hash(intro))
}
fn calls() -> Vec<(u64, Vec<u8>)> {
    HASH_CALLS.with(RefCell::take)
}

fn offset(bytes: &[u8]) -> Bytes {
    let buf = [&[0x7a; 17][..], bytes, &[0x39; 9]].concat();
    Bytes::from_vec(buf).slice(17, bytes.len())
}

#[test]
fn decoded_block_hashes_only_the_reencoded_intro_once() {
    let tx = TxBuilder::<TransferHacTo, DefaultPreludeTx>::standard(2, addr(9), Amount::zhu(2))
        .unwrap()
        .build()
        .encode();
    for fill in [0, 1, 0x7f, 0xff] {
        for n in [0u32, 1, 5] {
            let mut wire = [fill; BLOCK_INTRO_SIZE];
            wire[0] = 1;
            wire[75..79].copy_from_slice(&n.to_be_bytes());
            let header = BlockHeader::decode_intro(&wire).unwrap();
            let intro = header.encode_intro();
            let body = [wire.as_slice(), &tx.repeat(n as usize)].concat();
            let padded = [body.as_slice(), &[0xaa, 0xbb]].concat();
            let (a, used) = Block::decode(
                &padded,
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap();
            let (b, used_owned) = Block::decode_owned(
                offset(&padded),
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap();
            assert_eq!((used, used_owned), (body.len(), body.len()));
            for block in [
                a,
                b,
                Block::decode_exact(
                    &body,
                    hash,
                    chain_policy::ChainPolicy::from_bits(
                        fixtures::ADDRESS_VERSIONS,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap()
                    .context(),
                )
                .unwrap(),
                Block::decode_exact_owned(
                    offset(&body),
                    hash,
                    chain_policy::ChainPolicy::from_bits(
                        fixtures::ADDRESS_VERSIONS,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap()
                    .context(),
                )
                .unwrap(),
            ] {
                assert_eq!(block.hash(), Hash::from(sys::calculate_hash(intro)));
                assert_eq!(block.bytes().as_ref(), body);
            }
            assert_eq!(calls(), vec![(header.height, intro.to_vec()); 4]);
            assert!(Block::decode_exact(
                &padded,
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .is_err());
            assert!(Block::decode_exact_owned(
                offset(&padded),
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .is_err());
            assert!(calls().is_empty());
        }
    }
}

#[test]
fn invalid_or_unfinished_blocks_never_invoke_hasher() {
    let mut wire = BlockHeader::default().encode_intro();
    let mut cases: Vec<_> = (0..wire.len()).map(|n| wire[..n].to_vec()).collect();
    wire[0] = 2;
    cases.push(wire.to_vec());
    wire[0] = 1;
    for count in [1u32, u32::MAX] {
        wire[75..79].copy_from_slice(&count.to_be_bytes());
        cases.push(wire.to_vec());
        cases.push([wire.as_slice(), &[0xff]].concat());
    }
    for bytes in cases {
        let expected = Block::decode(
            &bytes,
            hash,
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap()
            .context(),
        )
        .err()
        .unwrap();
        assert_eq!(
            Block::decode_owned(
                offset(&bytes),
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .err(),
            Some(expected.clone())
        );
        assert_eq!(
            Block::decode_exact(
                &bytes,
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .err(),
            Some(expected.clone())
        );
        assert_eq!(
            Block::decode_exact_owned(
                offset(&bytes),
                hash,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .err(),
            Some(expected)
        );
        assert!(calls().is_empty());
    }
}

#[test]
fn hac_wire_boundaries_and_invalid_suffixes_match_full_reencoding() {
    use field::Decode;
    let a = addr(3);
    let mut row = Balance::default();
    row.satoshi = field::SatoshiAuto::from_satoshi(&field::Satoshi::from(8192u64)).unwrap();
    row.diamond = field::DiamondNumberAuto::from_diamond(&field::DiamondNumber::from(32u32));
    for v in [8192, 31, 32, 1, 8191] {
        row.asset_set(AssetAmt {
            serial: Fold64::from(v).unwrap(),
            amount: Fold64::from(v * 256).unwrap(),
        })
        .unwrap();
    }
    let mut raw = vec![];
    for unit in [0, 1, 38, 39, 238, 254, 255] {
        for tail in [
            vec![],
            vec![9],
            vec![10],
            vec![255],
            vec![1, 0],
            vec![1, 44],
            vec![255; 10],
            vec![255; 11],
            vec![255; 16],
            vec![1; 17],
        ] {
            row.hacash = Amount::from_unit_byte(unit, tail).unwrap();
            raw.push(row.encode());
            // A one-byte extension can make the row as long as a *larger* new
            // encoding. Length equality alone never permits copying the suffix.
            raw.push([row.encode(), vec![0x7e]].concat());
        }
    }
    row.hacash = Amount::decode(&[238, 255, 1], ()).unwrap().0;
    raw.push(row.encode());
    for suffix in [
        vec![32, 0, 0, 0],
        vec![0, 32, 1, 0],
        vec![0, 0, 1, 32, 1, 3],
        vec![0, 0, 1, 1, 32, 1],
        vec![0, 0, 1, 0, 1],
        [vec![0, 0, 21], (1..=21).flat_map(|v| [v, 1]).collect()].concat(),
    ] {
        let bytes = [vec![238, 1, 3], suffix].concat();
        assert!(Balance::decode(&bytes, ()).is_err());
        raw.push(bytes);
    }
    for bytes in raw {
        for (u, v) in [
            (0, 1),
            (1, 1),
            (38, 1),
            (39, 1),
            (238, 1),
            (238, 255),
            (254, 9),
            (255, 1),
        ] {
            let amt = Amount::from_unit_byte(u, vec![v]).unwrap();
            for add in [true, false] {
                let mut db = Store::default();
                db.rows.insert(balance_key(&a).to_vec(), bytes.clone());
                compare(
                    db,
                    |s| reference(s, a, &amt, add),
                    |s| {
                        if add {
                            hac_add(s, &a, &amt)
                        } else {
                            hac_sub(s, &a, &amt)
                        }
                    },
                );
            }
        }
    }
}

#[test]
fn hac_carries_borrows_and_zero_have_exact_wire_bytes() {
    use field::Decode;
    let a = addr(3);
    for (before, delta, add, expected) in [
        (
            &[238, 1, 255][..],
            &[238, 1, 1][..],
            true,
            &[238, 2, 1, 0][..],
        ),
        (&[238, 2, 1, 0], &[238, 1, 1], false, &[238, 1, 255]),
        (&[238, 1, 10], &[238, 1, 10], false, &[0, 0]),
        (&[0, 0], &[238, 1, 10], true, &[238, 1, 10]),
        (&[238, 1, 1], &[238, 1, 99], true, &[240, 1, 1]),
        (&[239, 1, 2], &[238, 1, 1], false, &[238, 1, 19]),
        (&[254, 1, 1], &[254, 1, 99], true, &[255, 1, 10]),
        (&[255, 1, 1], &[255, 1, 99], true, &[255, 1, 100]),
    ] {
        let mut db = Store::default();
        let key = balance_key(&a).to_vec();
        let suffix = &[0, 0, 1, 1, 3][..];
        db.rows.insert(key.clone(), [before, suffix].concat());
        let amt = Amount::decode(delta, ()).unwrap().0;
        if add {
            hac_add(&mut db, &a, &amt)
        } else {
            hac_sub(&mut db, &a, &amt)
        }
        .unwrap();
        assert_eq!(db.rows[&key], [expected, suffix].concat());
    }
}

#[test]
fn diamond_rewrite_matches_typed_setter_and_failed_batches_never_write() {
    use field::{
        BlockHeight, BytesW1, DiamondInscript, DiamondName, DiamondNameListMax200, DiamondSto,
        Inscripts, Uint1,
    };
    let from = addr(4);
    let to = addr(5);
    let names = [*b"WTYUIA", *b"WTYUIH"].map(DiamondName::from);
    let batch = DiamondNameListMax200::from(names.to_vec()).unwrap();
    let mut item = DiamondSto {
        status: DIAMOND_STATUS_NORMAL,
        address: from,
        prev_engraved_height: BlockHeight::from(794221u64),
        inscripts: Inscripts::default(),
    };
    let plain = item.encode();
    item.inscripts = Inscripts::from(vec![
        DiamondInscript {
            engraved_type: Uint1::from(9),
            content: BytesW1::from(vec![0, 255, 1, 2]).unwrap(),
        };
        2
    ])
    .unwrap();
    let full = item.encode();
    let mut bad = full.clone();
    bad[1] = 255;
    let mut cases = vec![
        None,
        Some(plain.clone()),
        Some(full.clone()),
        Some(bad),
        Some([full.clone(), vec![1, 2]].concat()),
    ];
    cases.extend((0..full.len()).map(|i| Some(full[..i].to_vec())));
    item.address = to;
    cases.push(Some(item.encode()));
    item.status = Uint1::from(2);
    cases.push(Some(item.encode()));
    let typed = |s: &mut Store, name: &DiamondName| -> Ret<()> {
        let mut d = check_diamond_status(s, &from, name)?;
        d.address = to;
        CoreState::wrap(s).diamond_set(name, &d);
        Ok(())
    };
    for row in cases {
        for spare in [0, 64] {
            let key = diamond_key(&names[1]).to_vec();
            let setup = || {
                let mut db = Store {
                    spare,
                    ..Default::default()
                };
                db.rows
                    .insert(diamond_key(&names[0]).to_vec(), full.clone());
                if let Some(bytes) = &row {
                    db.rows.insert(key.clone(), bytes.clone());
                }
                db
            };
            compare(
                setup(),
                |s| typed(s, &names[1]).map(|_| vec![]),
                |s| hacd_move_one_diamond(s, &from, &to, &names[1]).map(|_| vec![]),
            );
            for fail in [None, Some(key.clone())] {
                let mut db = setup();
                let injected = fail.is_some();
                db.fail = fail;
                // At least one confirmed name, but no source balance. This
                // remains a fault even when the second name is unavailable.
                let before = db.rows.clone();
                let err = hacd_transfer(&mut db, &from, &to, &batch, false).unwrap_err();
                assert!(err.is_fault(), "{err:?}");
                if injected {
                    assert_eq!(
                        err.code,
                        sys::errc(sys::codes::STORAGE_READ_FAILED, "").code
                    );
                }
                assert_eq!(db.rows, before);
                assert!(db
                    .log
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|op| matches!(op, Op::Read(_))));
            }
        }
    }
}

#[test]
fn absent_name_cannot_mask_read_failure_in_either_order() {
    use field::{DiamondName, DiamondNameListMax200};
    let [a, b] = [*b"WTYUIA", *b"WTYUIH"].map(DiamondName::from);
    for order in [[a, b], [b, a]] {
        let names = DiamondNameListMax200::from(order.to_vec()).unwrap();
        for key in [
            diamond_key(&b).to_vec(),
            diamond_smelt_key(&b).to_vec(),
            balance_key(&addr(4)).to_vec(),
            diamond_owned_key(&addr(5)).to_vec(),
        ] {
            let mut db = Store {
                fail: Some(key),
                ..Default::default()
            };
            let err = hacd_transfer(&mut db, &addr(4), &addr(5), &names, true).unwrap_err();
            assert_eq!(
                err,
                sys::errc(sys::codes::STORAGE_READ_FAILED, "injected read")
            );
            assert!(err.is_fatal());
            assert!(db
                .log
                .get_mut()
                .unwrap()
                .iter()
                .all(|op| matches!(op, Op::Read(_))));
        }
    }
}
