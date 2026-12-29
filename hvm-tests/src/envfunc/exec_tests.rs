use super::*;
use base::context::TestContext;
use base::corestate::{asset_add, hac_add, hacd_add, CoreState, DIAMOND_STATUS_NORMAL};
use field::{Address, AssetAmtW1};
use field::{
    AssetSmelt, BlockHeight, BytesW1, DiamondName, DiamondNameListMax200, DiamondSmelt, DiamondSto,
    Fixed8, Fold64, Inscripts, ListW1,
};

fn privkey(n: u8) -> Address {
    let mut b = [0u8; Address::SIZE];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn hacd_name(i: usize) -> DiamondName {
    const ALPHA: &[u8; 16] = b"WTYUIAHXVMEKBSZN";
    let mut raw = [b'W'; 6];
    let mut n = i;
    for slot in (0..6).rev() {
        raw[slot] = ALPHA[n % 16];
        n /= 16;
    }
    DiamondName::from(raw)
}

fn ctx_with_params() -> TestContext {
    TestContext::new(crate::test_address_policy())
}

trait Query {
    fn execute(&self, ledger: &mut dyn base::Ledger) -> Ret<ActOut>;
}
macro_rules! query {
    ($request:ty, $handler:ident) => {
        impl Query for $request {
            fn execute(&self, ledger: &mut dyn base::Ledger) -> Ret<ActOut> {
                $handler(self, ledger)
            }
        }
    };
}
query!(BalanceCoin, balance_coin);
query!(BalanceAsset, balance_asset);
query!(BalanceFungible, balance_fungible);
query!(BalanceFungibleBatch, balance_fungible_batch);
query!(BalanceTableCheck, balance_table_check);
query!(AssetMeta, asset_meta);
query!(HacdInscNum, hacd_insc_num);
query!(HacdInscGet, hacd_insc_get);
query!(HacdNameList, hacd_name_list);
query!(HacdOwnerAddrs, hacd_owner_addrs);
query!(HacdSmelt, hacd_smelt);
query!(HacdNumberBatch, hacd_number_batch);
query!(HacdVisualGeneBatch, hacd_visual_gene_batch);
query!(HacdLifeGeneBatch, hacd_life_gene_batch);

fn ret_of<A: Query>(action: &A, ctx: &mut TestContext) -> Vec<u8> {
    action.execute(ctx).unwrap().ret
}

fn seeded_ctx(hac_zhu: u64, sat: u64, diamonds: u64, assets: &[(u64, u64)]) -> TestContext {
    let mut ctx = ctx_with_params();
    let addr = privkey(7);
    hac_add(ctx.layer(), &addr, &field::Amount::zhu(hac_zhu)).unwrap();
    {
        let mut state = CoreState::wrap(ctx.layer());
        let mut bal = state.balance(&addr).unwrap().unwrap_or_default();
        bal.satoshi = field::SatoshiAuto::from_satoshi(&field::Satoshi::from(sat)).unwrap();
        bal.diamond =
            field::DiamondNumberAuto::from_diamond(&field::DiamondNumber::from(diamonds as u32));
        state.balance_set(&addr, &bal);
    }
    for (serial, amount) in assets {
        asset_add(
            ctx.layer(),
            &addr,
            &field::AssetAmt {
                serial: Fold64::from(*serial).unwrap(),
                amount: Fold64::from(*amount).unwrap(),
            },
        )
        .unwrap();
    }
    ctx
}

/// BalanceCoin keeps the old fixed ABI [dia u32][sat u64][hac] and the
/// u32 diamond-cap error.
#[test]
fn balance_coin_abi_and_cap() {
    let addr = privkey(7);
    let mut ctx = seeded_ctx(100, 500, 3, &[]);
    let ret = ret_of(&BalanceCoin { addr }, &mut ctx);
    assert_eq!(&ret[0..4], &3u32.to_be_bytes());
    assert_eq!(&ret[4..12], &500u64.to_be_bytes());
    let (hac, used) = <field::Amount as field::Decode<()>>::decode(&ret[12..], ()).unwrap();
    assert_eq!(used, ret.len() - 12);
    assert_eq!(hac, field::Amount::zhu(100));

    // A diamond count above u32::MAX is a fault (old text); the cap is
    // unreachable through the legs (DiamondNumberAuto decodes only
    // in-range counts), so the record-image guard stays code-pinned
    // and the happy path is what runs here.
    let addr = privkey(8);
    hacd_add(ctx.layer(), &addr, &field::DiamondNumber::from(4_000)).unwrap();
    let ret = BalanceCoin { addr }.execute(&mut ctx).unwrap().ret;
    assert_eq!(&ret[0..4], &4_000u32.to_be_bytes());
}

/// BalanceFungible serials: 1 exact zhu, 2 sat, 3 dia, >10 asset atoms
/// (absent = 0), reserved serials hard-error. Sub-zhu HAC residue is a
/// hard error, not a truncation.
#[test]
fn balance_fungible_serials() {
    let addr = privkey(7);
    let mut ctx = seeded_ctx(100, 500, 3, &[(11, 7)]);
    let q = |serial: u64, ctx: &mut TestContext| -> Ret<ActOut> {
        BalanceFungible {
            addr,
            serial: Fold64::from(serial).unwrap(),
        }
        .execute(ctx)
    };
    assert_eq!(q(1, &mut ctx).unwrap().ret, 100u64.to_be_bytes());
    assert_eq!(q(2, &mut ctx).unwrap().ret, 500u64.to_be_bytes());
    assert_eq!(q(3, &mut ctx).unwrap().ret, 3u64.to_be_bytes());
    assert_eq!(q(11, &mut ctx).unwrap().ret, 7u64.to_be_bytes());
    // An absent asset reads 0.
    assert_eq!(q(12, &mut ctx).unwrap().ret, 0u64.to_be_bytes());
    for serial in [0u64, 4, 5, 6, 7, 8, 9, 10] {
        let e = q(serial, &mut ctx).unwrap_err();
        assert!(
            e.msg
                .contains("is not hac, sat, hacd, or an asset above 10"),
            "serial {serial}: {}",
            e.msg
        );
    }

    // Sub-zhu residue is a hard error (old to_zhu_u64_exact): the
    // balance record is written in the dusty image directly.
    let dusty = privkey(9);
    {
        let mut state = CoreState::wrap(ctx.layer());
        state.balance_set(
            &dusty,
            &field::Balance {
                hacash: field::Amount::coin_u128(7, 239),
                ..Default::default()
            },
        );
    }
    let e = BalanceFungible {
        addr: dusty,
        serial: Fold64::from(1).unwrap(),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert!(e.msg.contains("precision below unit 240"), "{}", e.msg);
}

/// BalanceAsset reads only the asset segment (reserved serials read 0).
#[test]
fn balance_asset_reads_the_asset_segment() {
    let addr = privkey(7);
    let mut ctx = seeded_ctx(100, 500, 3, &[(11, 7)]);
    let ret = ret_of(
        &BalanceAsset {
            addr,
            serial: Fold64::from(11).unwrap(),
        },
        &mut ctx,
    );
    assert_eq!(ret, 7u64.to_be_bytes());
    let ret = ret_of(
        &BalanceAsset {
            addr,
            serial: Fold64::from(5).unwrap(),
        },
        &mut ctx,
    );
    assert_eq!(ret, 0u64.to_be_bytes(), "reserved serial reads 0, no error");
    let e = BalanceAsset {
        addr,
        serial: Fold64::from(0).unwrap(),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert_eq!(e.msg, "asset serial cannot be zero");
}

/// BalanceFungibleBatch keeps order and the count prefix; a hard error
/// on ANY serial wins.
#[test]
fn balance_fungible_batch_order_and_errors() {
    let addr = privkey(7);
    let mut ctx = seeded_ctx(100, 500, 3, &[(11, 7)]);
    let action = BalanceFungibleBatch {
        addr,
        serials: ListW1::from(vec![
            Fold64::from(1).unwrap(),
            Fold64::from(2).unwrap(),
            Fold64::from(11).unwrap(),
        ])
        .unwrap(),
    };
    let ret = ret_of(&action, &mut ctx);
    let mut expect = vec![3u8];
    expect.extend_from_slice(&100u64.to_be_bytes());
    expect.extend_from_slice(&500u64.to_be_bytes());
    expect.extend_from_slice(&7u64.to_be_bytes());
    assert_eq!(ret, expect);

    // A reserved serial anywhere is a hard error.
    let bad = BalanceFungibleBatch {
        addr,
        serials: ListW1::from(vec![Fold64::from(1).unwrap(), Fold64::from(6).unwrap()]).unwrap(),
    };
    let e = bad.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("is not hac, sat"), "{}", e.msg);
    // Over the batch cap.
    let many = BalanceFungibleBatch {
        addr,
        serials: ListW1::from(
            (0..33)
                .map(|_| Fold64::from(1).unwrap())
                .collect::<Vec<_>>(),
        )
        .unwrap(),
    };
    let e = many.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("cannot exceed 32"), "{}", e.msg);
}

/// BalanceTableCheck: deferred verdict (mismatch answers 0, a hard
/// error anywhere wins, absent serials match literal 0).
#[test]
fn balance_table_check_verdict_laws() {
    let addr = privkey(7);
    let mut ctx = seeded_ctx(100, 500, 3, &[(11, 7)]);
    let run = |entries: &[(u64, u64)], ctx: &mut TestContext| -> Ret<ActOut> {
        let table = AssetAmtW1::from(
            entries
                .iter()
                .map(|(s, v)| field::AssetAmt {
                    serial: Fold64::from(*s).unwrap(),
                    amount: Fold64::from(*v).unwrap(),
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        BalanceTableCheck { addr, table }.execute(ctx)
    };
    assert_eq!(
        run(&[(1, 100), (2, 500), (11, 7)], &mut ctx).unwrap().ret,
        vec![1]
    );
    assert_eq!(run(&[(1, 999)], &mut ctx).unwrap().ret, vec![0]);
    assert_eq!(run(&[(99, 0)], &mut ctx).unwrap().ret, vec![1]);
    // Mismatch first, reserved serial after: the hard error wins.
    assert!(run(&[(1, 999), (4, 0)], &mut ctx).is_err());
    assert!(run(&[(4, 0), (1, 999)], &mut ctx).is_err());
}

/// AssetMeta: the frozen 30-byte layout [decimal u8][supply u64][issuer 21].
#[test]
fn asset_meta_frozen_layout() {
    let issuer = privkey(4);
    let mut ctx = ctx_with_params();
    {
        let mut state = CoreState::wrap(ctx.layer());
        state.asset_set(
            &Fold64::from(11).unwrap(),
            &AssetSmelt {
                serial: Fold64::from(11).unwrap(),
                supply: Fold64::from(1_000_000).unwrap(),
                decimal: field::Uint1::from(8),
                issuer,
                ticket: BytesW1::default(),
                name: BytesW1::default(),
            },
        );
    }
    let ret = ret_of(
        &AssetMeta {
            serial: Fold64::from(11).unwrap(),
        },
        &mut ctx,
    );
    assert_eq!(ret.len(), 30);
    assert_eq!(ret[0], 8);
    assert_eq!(&ret[1..9], &1_000_000u64.to_be_bytes());
    assert_eq!(&ret[9..], issuer.as_ref());
    let e = AssetMeta {
        serial: Fold64::from(12).unwrap(),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert_eq!(e.msg, "asset serial 12 not found");
}

/// HACD store views: inscriptions, owner addresses (≤ 50 cap), the
/// owned-name paging, and the smelt batch layout.
#[test]
fn hacd_store_views() {
    let owner = privkey(2);
    let mut ctx = ctx_with_params();
    {
        let mut state = CoreState::wrap(ctx.layer());
        let name = hacd_name(1);
        let mut inscripts = Inscripts::default();
        inscripts
            .push(field::DiamondInscript {
                engraved_type: field::Uint1::from(1),
                content: BytesW1::from(b"hello".to_vec()).unwrap(),
            })
            .unwrap();
        state.diamond_set(
            &name,
            &DiamondSto {
                status: DIAMOND_STATUS_NORMAL,
                address: owner,
                prev_engraved_height: BlockHeight::from(0),
                inscripts,
            },
        );
        state.diamond_set(
            &hacd_name(2),
            &DiamondSto {
                status: DIAMOND_STATUS_NORMAL,
                address: privkey(3),
                prev_engraved_height: BlockHeight::from(0),
                inscripts: Inscripts::default(),
            },
        );
        let mut life = [0u8; 32];
        life[31] = 0xAB;
        state.diamond_smelt_set(
            &hacd_name(1),
            &DiamondSmelt {
                diamond: hacd_name(1),
                number: field::DiamondNumber::from(0x010203),
                born_height: BlockHeight::from(0),
                born_hash: field::Hash::default(),
                prev_hash: field::Hash::default(),
                miner_address: Address::default(),
                bid_fee: field::Amount::zero(),
                nonce: Fixed8::default(),
                average_bid_burn: field::Uint2::from(0),
                life_gene: field::Hash::from(life),
            },
        );
        let mut owned = field::DiamondOwnedForm::default();
        for i in 0..5 {
            owned.push_one(&hacd_name(i)).unwrap();
        }
        state.diamond_owned_set(&owner, &owned);
    }

    // Inscription count + content.
    let ret = ret_of(
        &HacdInscNum {
            diamond: hacd_name(1),
        },
        &mut ctx,
    );
    assert_eq!(ret, vec![1]);
    let ret = ret_of(
        &HacdInscGet {
            diamond: hacd_name(1),
            inscidx: field::Uint1::from(0),
        },
        &mut ctx,
    );
    assert_eq!(ret, b"hello");
    let e = HacdInscGet {
        diamond: hacd_name(1),
        inscidx: field::Uint1::from(1),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert!(e.msg.contains("inscripts number overflow"), "{}", e.msg);
    let e = HacdInscNum {
        diamond: hacd_name(9),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert!(e.msg.contains("not found"), "{}", e.msg);

    // Owner addresses: input order, 50 cap.
    let list = DiamondNameListMax200::from(vec![hacd_name(1), hacd_name(2)]).unwrap();
    let ret = ret_of(&HacdOwnerAddrs { diamonds: list }, &mut ctx);
    assert_eq!(&ret[..21], owner.as_ref());
    assert_eq!(&ret[21..], privkey(3).as_ref());
    let many = DiamondNameListMax200::from((0..51).map(hacd_name).collect::<Vec<_>>()).unwrap();
    let e = HacdOwnerAddrs { diamonds: many }
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.msg.contains("cannot exceed 50"), "{}", e.msg);

    // Name list paging: 5 names, page 1 limit 2 = names 2..4.
    let ret = ret_of(
        &HacdNameList {
            addr: owner,
            page: field::DiamondNumber::from(1),
            limit: field::DiamondNumber::from(2),
        },
        &mut ctx,
    );
    assert_eq!(ret.len(), 2 * DiamondName::SIZE);
    assert_eq!(&ret[..6], hacd_name(2).as_ref());
    assert_eq!(&ret[6..], hacd_name(3).as_ref());
    // Beyond the end: empty.
    let ret = ret_of(
        &HacdNameList {
            addr: owner,
            page: field::DiamondNumber::from(3),
            limit: field::DiamondNumber::from(2),
        },
        &mut ctx,
    );
    assert!(ret.is_empty());
    let e = HacdNameList {
        addr: owner,
        page: field::DiamondNumber::from(0),
        limit: field::DiamondNumber::from(201),
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert_eq!(e.msg, "limit 201 cannot exceed 200");

    // Smelt batch: number u64 BE || visual 10 || life 32 per entry.
    let list = DiamondNameListMax200::from(vec![hacd_name(1)]).unwrap();
    let ret = ret_of(
        &HacdNumberBatch {
            diamonds: list.clone(),
        },
        &mut ctx,
    );
    assert_eq!(ret, 0x010203u64.to_be_bytes());
    let ret = ret_of(
        &HacdSmelt {
            diamonds: list.clone(),
        },
        &mut ctx,
    );
    assert_eq!(ret.len(), 50);
    assert_eq!(&ret[..8], &0x010203u64.to_be_bytes());
    assert_eq!(ret[18 + 31], 0xAB, "smelt row = number||visual||life");
    let ret = ret_of(
        &HacdVisualGeneBatch {
            diamonds: list.clone(),
        },
        &mut ctx,
    );
    assert_eq!(ret.len(), 10);
    let ret = ret_of(&HacdLifeGeneBatch { diamonds: list }, &mut ctx);
    assert_eq!(ret[31], 0xAB);
    let missing = DiamondNameListMax200::from(vec![hacd_name(8)]).unwrap();
    let e = HacdSmelt { diamonds: missing }
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.msg.contains("smelt not found"), "{}", e.msg);
}

/// hacd_add seeds counts the same way the mint does (a helper pin).
#[test]
fn hacd_count_seed_matches_balance_segment() {
    let addr = privkey(6);
    let mut ctx = ctx_with_params();
    hacd_add(ctx.layer(), &addr, &field::DiamondNumber::from(5)).unwrap();
    let state = CoreState::wrap(ctx.layer());
    assert_eq!(state.balance(&addr).unwrap().unwrap().diamond.uint(), 5);
}

/// Satoshi segment wire shape pin.
#[test]
fn satoshi_wire_shape_pin() {
    let s = field::SatoshiAuto::from_satoshi(&field::Satoshi::from(500)).unwrap();
    assert_eq!(s.uint(), 500);
}

#[test]
fn sibling_calls_borrow_payloads_and_preserve_indices_and_ranges() {
    use base::Ledger;
    let mut ctx = TestContext::new(crate::test_address_policy());
    let missing = tx_message_num(&TxMessageNum {}, &mut ctx).unwrap_err();
    assert!(missing.is(sys::codes::UNSUPPORTED));

    ctx.messages = Some(vec![b"first".to_vec(), b"second".to_vec()]);
    ctx.blobs = Some(vec![vec![42; 4096], b"abcde".to_vec()]);
    let messages = ctx.sibling_messages().unwrap();
    let blobs = ctx.sibling_blobs().unwrap();
    assert!(std::ptr::eq(
        messages[1],
        ctx.messages.as_ref().unwrap()[1].as_slice()
    ));
    assert!(std::ptr::eq(
        blobs[0],
        ctx.blobs.as_ref().unwrap()[0].as_slice()
    ));
    assert_eq!(tx_message_num(&TxMessageNum {}, &mut ctx).unwrap().ret, [2]);
    assert_eq!(tx_blob_num(&TxBlobNum {}, &mut ctx).unwrap().ret, [2]);
    let second = TxMessage { idx: 1u8.into() };
    assert_eq!(tx_message(&second, &mut ctx).unwrap().ret, b"second");
    assert!(tx_message_single(&TxMessageSingle {}, &mut ctx).is_err());
    ctx.messages.as_mut().unwrap().pop();
    assert_eq!(
        tx_message_single(&TxMessageSingle {}, &mut ctx)
            .unwrap()
            .ret,
        b"first"
    );
    let size = TxBlobSize { idx: 0u8.into() };
    assert_eq!(
        tx_blob_size(&size, &mut ctx).unwrap().ret,
        4096u16.to_be_bytes()
    );
    let slice = |idx: u8, start: u16, end: u16| TxBlob {
        idx: idx.into(),
        start: start.into(),
        end: end.into(),
    };
    assert_eq!(tx_blob(&slice(1, 1, 4), &mut ctx).unwrap().ret, b"bcd");
    assert_eq!(
        tx_blob(&slice(1, 4, 3), &mut ctx).unwrap_err().msg,
        "blob range [4..3] out of range for size 5"
    );
    assert_eq!(
        tx_blob(&slice(2, 4, 3), &mut ctx).unwrap_err().msg,
        "transaction blob index 2 out of range"
    );
}
