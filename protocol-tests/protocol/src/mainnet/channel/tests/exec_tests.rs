use crate::mainnet::channel::channelview::ChannelView;
use base::ActionExec;

use super::*;
use crate::mainnet::state::MintStateRead;
use base::context::TestContext;

fn stub_sign() -> field::Sign {
    field::Sign {
        publickey: field::Fixed::from([0u8; 33]),
        signature: field::Fixed::from([0u8; 64]),
    }
}

fn ctx_with(height: u64) -> base::context::TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.height = height;
    ctx.sign = Some(stub_sign());
    ctx
}

#[test]
fn open_locks_and_close_returns() {
    let mut ctx = ctx_with(10);
    let left = addr(1);
    let right = addr(2);
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &left, &Amount::mei(2_000)).unwrap();
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &right, &Amount::mei(50)).unwrap();
    let id = ChannelId::from([9u8; 16]);
    let act = ChannelOpen::new(
        id,
        AddrHac {
            address: left,
            amount: Amount::mei(500),
        },
        AddrHac {
            address: right,
            amount: Amount::zero(),
        },
    );
    let out = act
        .execute(&mut ctx)
        .unwrap_or_else(|e| panic!("open failed: {:?}", e));
    assert_eq!(out.gas as usize, Encode::size(&act));
    {
        let view = |a: &Address| {
            crate::mainnet::state::MintStateRead::wrap(&ctx.state)
                .balance_hac(a)
                .unwrap()
        };
        assert_eq!(view(&left), Amount::mei(1_500), "500 of 2000 locked");
        assert_eq!(view(&right), Amount::mei(50), "zero lock debits nothing");
    }
    let chan = ChannelView::new(&mut ctx.state)
        .get(&id)
        .unwrap()
        .expect("channel record");
    assert_eq!(chan.status, field::CHANNEL_STATUS_OPENING);
    assert_eq!(chan.reuse_version.uint(), 1);
    assert_eq!(chan.open_height.uint(), 10);
    let tt = MintStateRead::wrap(&ctx.state).get_mint_total().unwrap();
    assert_eq!(tt.opening_channel.uint(), 1);
    assert_eq!(tt.channel_open_total.uint(), 1);
    assert_eq!(
        tt.channel_deposit_238.uint(),
        Amount::mei(500).to_238_u64().unwrap() as u128
    );

    // Re-opening an OPEN channel fails (old body order: the locks
    // are debited BEFORE the reuse check — a real executor discards
    // them with the tx rollback; the bare action context shows the
    // pre-revert balances).
    let e = act.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("cannot be reused"), "got {:?}", e);
    assert_eq!(
        MintStateRead::wrap(&ctx.state).balance_hac(&left).unwrap(),
        Amount::mei(1_000),
        "the second lock debit landed before the reuse rejection"
    );

    // A different id opens fine.
    let other = ChannelOpen::new(
        ChannelId::from([11u8; 16]),
        AddrHac {
            address: left,
            amount: Amount::mei(1),
        },
        AddrHac {
            address: right,
            amount: Amount::mei(2),
        },
    );
    other.execute(&mut ctx).unwrap();
    assert_eq!(
        MintStateRead::wrap(&ctx.state)
            .get_mint_total()
            .unwrap()
            .opening_channel
            .uint(),
        2
    );

    // Close: no interest within the same compounding window.
    ChannelClose::new(id).execute(&mut ctx).unwrap();
    {
        let view = |a: &Address| {
            crate::mainnet::state::MintStateRead::wrap(&ctx.state)
                .balance_hac(a)
                .unwrap()
        };
        assert_eq!(
            view(&left),
            Amount::mei(1_499),
            "999 left after the other-id open, plus the 500 lock back"
        );
        assert_eq!(
            view(&right),
            Amount::mei(48),
            "48 after the other-id 2 mei lock"
        );
    }
    let tt = MintStateRead::wrap(&ctx.state).get_mint_total().unwrap();
    assert_eq!(tt.opening_channel.uint(), 1);
    assert_eq!(tt.channel_close_total.uint(), 1);
    assert_eq!(tt.channel_interest_238.uint(), 0);
    assert_eq!(
        tt.channel_closed_hac_volume_238.uint(),
        Amount::mei(500).to_238_u64().unwrap() as u128
    );
    let closed = ChannelView::new(&mut ctx.state).get(&id).unwrap().unwrap();
    assert_eq!(closed.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
    assert_eq!(closed.close_height.uint(), 10);

    // Double close fails.
    let e = ChannelClose::new(id).execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("channel is not open"), "got {:?}", e);

    // RE-OPEN the closed channel with the same bills: reuse_version
    // bumps to 2.
    act.execute(&mut ctx).unwrap();
    let chan = ChannelView::new(&mut ctx.state).get(&id).unwrap().unwrap();
    assert_eq!(chan.reuse_version.uint(), 2);
    assert_eq!(chan.status, field::CHANNEL_STATUS_OPENING);
}

/// Close after three full compounding windows: (40_000 - 10_000)
/// / 10_000 = 3 loops of (10_010 / 10_000); the truncated integer
/// mantissa lands at exactly 1.003003 HAC.
#[test]
fn close_after_full_window_accrues_interest() {
    let mut ctx = ctx_with(10_000);
    let left = addr(3);
    let right = addr(4);
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &left, &Amount::mei(2)).unwrap();
    let id = ChannelId::from([12u8; 16]);
    ChannelOpen::new(
        id,
        AddrHac {
            address: left,
            amount: Amount::mei(1),
        },
        AddrHac {
            address: right,
            amount: Amount::zero(),
        },
    )
    .execute(&mut ctx)
    .unwrap();
    ctx.env.height = 40_000;
    ChannelClose::new(id).execute(&mut ctx).unwrap();
    // 1 unlocked HAC + 1 HAC * 1.001^3 (= 1003003:242 =
    // 10_030_030_000 u238) = 2.003003 HAC = 20_030_030_000 u238.
    let got = MintStateRead::wrap(&ctx.state).balance_hac(&left).unwrap();
    assert_eq!(got.to_238_u64().unwrap(), 20_030_030_000);
    let tt = MintStateRead::wrap(&ctx.state).get_mint_total().unwrap();
    assert_eq!(tt.channel_interest_238.uint(), 30_030_000);
}

#[test]
fn open_rejects_bad_ids_same_addrs_and_empty_locks() {
    let mut ctx = ctx_with(10);
    let a = addr(1);
    // id with a zero boundary byte
    let bad_id = ChannelOpen::new(
        ChannelId::from([0u8; 16]),
        AddrHac {
            address: a,
            amount: Amount::mei(1),
        },
        AddrHac {
            address: addr(2),
            amount: Amount::zero(),
        },
    );
    let e = bad_id.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("channel id format failed"), "got {:?}", e);
    // Non-privkey addresses
    let contract = {
        let mut b = [0u8; 21];
        b[0] = 1;
        Address::from(b)
    };
    let nonpriv = ChannelOpen::new(
        ChannelId::from([2u8; 16]),
        AddrHac {
            address: contract,
            amount: Amount::mei(1),
        },
        AddrHac {
            address: addr(2),
            amount: Amount::zero(),
        },
    );
    let e = nonpriv.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("PRIVAKEY type"), "got {:?}", e);
    // same addresses
    let same = ChannelOpen::new(
        ChannelId::from([3u8; 16]),
        AddrHac {
            address: a,
            amount: Amount::mei(1),
        },
        AddrHac {
            address: a,
            amount: Amount::zero(),
        },
    );
    assert!(same.execute(&mut ctx).is_err());
    // both locks empty
    let empty = ChannelOpen::new(
        ChannelId::from([4u8; 16]),
        AddrHac {
            address: a,
            amount: Amount::zero(),
        },
        AddrHac {
            address: addr(2),
            amount: Amount::zero(),
        },
    );
    assert!(empty.execute(&mut ctx).is_err());
    // amount wider than 6 bytes (u64::MAX mantissa)
    let wide = Amount::coin(u64::MAX, 248);
    assert!(wide.size() > 6, "size {}", wide.size());
    let too_wide = ChannelOpen::new(
        ChannelId::from([13u8; 16]),
        AddrHac {
            address: a,
            amount: wide,
        },
        AddrHac {
            address: addr(2),
            amount: Amount::zero(),
        },
    );
    let e = too_wide.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("amount bytes too long"), "got {:?}", e);
    // Insufficient channel funding is a fault.
    for (left, right) in [(9_999, 0), (0, 9_999)] {
        let poor = ChannelOpen::new(
            ChannelId::from([5u8; 16]),
            AddrHac {
                address: a,
                amount: Amount::mei(left),
            },
            AddrHac {
                address: addr(2),
                amount: Amount::mei(right),
            },
        );
        let e = poor.execute(&mut ctx).unwrap_err();
        assert!(e.is_fault() && e.msg.contains("insufficient"), "{e:?}");
    }

    // Close of an unknown id.
    let e = ChannelClose::new(ChannelId::from([6u8; 16]))
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.msg.contains("channel not found"), "got {:?}", e);
}

#[test]
fn close_keeps_fine_interest_and_returns_principal_in_full() {
    let mut ctx = ctx_with(123);
    let id = ChannelId::from([17; 16]);
    let left = addr(1);
    let right = addr(2);
    let p = Amount::coin(19999, 237);
    for a in [left, right] {
        crate::mainnet::state::balance_hac_set(&mut ctx.state, &a, &p).unwrap();
    }
    ChannelOpen::new(
        id,
        AddrHac {
            address: left,
            amount: p.clone(),
        },
        AddrHac {
            address: right,
            amount: p.clone(),
        },
    )
    .execute(&mut ctx)
    .unwrap();
    ctx.env.height += 10_000;
    ChannelClose::new(id).execute(&mut ctx).unwrap();
    let state = MintStateRead::wrap(&ctx.state);
    for a in [left, right] {
        assert_eq!(state.balance_hac(&a).unwrap(), Amount::coin(20018999, 234));
    }
    let total = state.get_mint_total().unwrap();
    assert_eq!(total.opening_channel.uint(), 0);
    assert_eq!(total.channel_deposit_238.uint(), 0);
    assert_eq!(total.channel_interest_238.uint(), 3);
    let ch = state.channel(&id).unwrap().unwrap();
    let bills = ch.if_distribution.closed_distribution.unwrap();
    assert_eq!(bills.left_bill.hacash, p);
    assert_eq!(bills.right_bill.hacash, p);
}
