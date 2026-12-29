use super::*;

#[test]
fn type3_flow_gas_roundtrip_with_tex_bundle() {
    let main = acc(1);
    let bundle = acc(7);
    let peer = acc(8);
    let b_addr = addr_of(&bundle);

    // One signed bundle: bundle pays 5 zhu to `peer`, and gets 5 zhu from
    // the tx main (a directed get must source the main). Residuals cancel,
    // so the segment settlement passes.
    let cells = vec![
        TexCell::DirectedZhuPay {
            to: AddrOrPtr::Addr(addr_of(&peer)),
            haczhu: Fold64::from(5).unwrap(),
        },
        // The directed-get source is pinned to the transaction main
        // (Ptr(0)) by the exec-time form guard (old check_direct_get_form).
        TexCell::DirectedZhuGet {
            from: AddrOrPtr::Ptr(0),
            haczhu: Fold64::from(5).unwrap(),
        },
    ];
    let sign = {
        let h = protocol::tex::tex_bundle_sign_stuff(&b_addr, &cells);
        field::Sign::create_by(&bundle, &h)
    };
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        99, // gas budget 111911
        vec![Action::TexCellExecute(TexCellExecute {
            addr: b_addr,
            cells: ListW1::from(cells).unwrap(),
            sign,
        })],
        &[&main],
    );
    // gas_max byte 99 (the cap byte): budget 111911 — comfortably above
    // the bundle's encoded-size charge.
    assert_eq!(params().decode_gas_budget(99), 111_911);

    // The cap-byte escrow at the floor price is 111911 x 5e10/1e6 u238
    // (= 56,000,000 zhu: 1 zhu = 100 u238), independent of the tx size.
    assert_eq!(
        params().decode_gas_budget(99) as i128 * 50_000_000_000i128 / 1_000_000,
        5_595_550_000i128
    );
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    fund(&mut ctx, &b_addr, 10);
    let tx_id = tx.id();
    run_flow(&tx, &mut ctx).unwrap();

    // Balances: bundle → peer 5, main → bundle 5; the settlement account
    // untouched; bundle net unchanged.
    assert_eq!(balance(&mut ctx, &addr_of(&peer)), Amount::zhu(5));
    assert_eq!(balance(&mut ctx, &b_addr), Amount::zhu(10));
    assert_eq!(
        balance(&mut ctx, &protocol::params::SETTLEMENT_ADDR),
        Amount::zero()
    );

    // Gas law (spec 8.4, old dispatcher charge_top_extra9): the top path
    // charges ONLY extra9-tier actions (gas x 9). This bundle is zhu-only
    // (no asset cell), so NO burn is booked; the escrow initializes and the
    // full budget refunds. c7's WIP expected burn > 0 - that contradicted
    // the restored law and is corrected here.
    let totals = protocol::exec::totals_of(&mut ctx).unwrap();
    let burn = totals[3];
    assert_eq!(burn, 0, "a zhu-only bundle books no top-path burn");
    let expected_main_238 = Amount::zhu(1_000_000_000).to_238_u64().unwrap() as u128
        - Amount::zhu(2).to_238_u64().unwrap() as u128
        - Amount::zhu(5).to_238_u64().unwrap() as u128 // the directed get
        - burn;
    assert_eq!(
        balance(&mut ctx, &addr_of(&main)),
        Amount::unit238(u64::try_from(expected_main_238).unwrap()),
        "main pays fee + the directed get + the used gas burn (escrow refunded)"
    );
    assert_eq!(
        totals[0],
        Amount::zhu(2).to_238_u64().unwrap() as u128,
        "pay total = fee"
    );

    // Replay refusal: the same tx bytes fail prepare ("already exists").
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert!(e.msg.contains("already exists"), "{}", e.msg);
    assert_eq!(
        protocol::exec::tx_height_of(&mut ctx, &tx_id).unwrap(),
        Some(1)
    );
}

/// A bundle whose residuals do not cancel fails the segment settlement.
#[test]
fn tex_settlement_refuses_uncancelled_residuals() {
    let main = acc(1);
    let bundle = acc(7);
    let b_addr = addr_of(&bundle);
    let cells = vec![TexCell::ZhuPay {
        haczhu: Fold64::from(3).unwrap(),
    }];
    let sign = {
        let h = protocol::tex::tex_bundle_sign_stuff(&b_addr, &cells);
        field::Sign::create_by(&bundle, &h)
    };
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        1,
        vec![Action::TexCellExecute(TexCellExecute {
            addr: b_addr,
            cells: ListW1::from(cells).unwrap(),
            sign,
        })],
        &[&main],
    );
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000);
    fund(&mut ctx, &b_addr, 10);
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert_eq!(e.msg, "coin settlement check failed");
    // E-T3 (mainnet escrow model): nothing ever sits on the settlement
    // address; the ZhuPay debit vanishes into the escrow and stays moved
    // until the CALLER discards the tx scope (the engine rolls the block
    // back on a failed tx).
    assert_eq!(
        balance(&mut ctx, &protocol::params::SETTLEMENT_ADDR),
        Amount::zero()
    );
    assert_eq!(balance(&mut ctx, &b_addr), Amount::zhu(7));
}

// --- 4. repeat precheck laws e2e -------------------------------------------

#[test]
fn repeat_precheck_window_and_gas_budget() {
    let main = acc(1);
    let bundle = acc(7);
    let b_addr = addr_of(&bundle);
    let cells = vec![TexCell::ZhuPay {
        haczhu: Fold64::from(1).unwrap(),
    }];
    let sign = {
        let h = protocol::tex::tex_bundle_sign_stuff(&b_addr, &cells);
        field::Sign::create_by(&bundle, &h)
    };
    let repeat = || {
        Action::TexCellRepeat(TexCellRepeat {
            addr: b_addr,
            cells: ListW1::from(cells.clone()).unwrap(),
            times: Uint2::from(2),
            sign: sign.clone(),
        })
    };

    // No gas_max on a repeat-carrying tx is refused in precheck.
    let mut ctx = flow_ctx(&addr_of(&main), 1_000);
    fund(&mut ctx, &b_addr, 10);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        0,
        vec![repeat()],
        &[&main],
    );
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert!(e.msg.contains("requires gas_max > 0"), "{}", e.msg);

    // The [800000, 802000) window refuses the repeat.
    let mut ctx = flow_ctx(&addr_of(&main), 1_000);
    ctx.env.height = 800_000;
    fund(&mut ctx, &b_addr, 10);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        1,
        vec![repeat()],
        &[&main],
    );
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert!(
        e.msg.contains("TexCellRepeat not enabled at height 800000"),
        "{}",
        e.msg
    );
}
