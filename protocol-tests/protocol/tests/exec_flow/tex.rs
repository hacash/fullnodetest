use super::*;

#[test]
fn tex_zhu_eq_compares_exact_value_after_transfer() {
    let main = acc(1);
    let maker = acc(7);
    let owner = addr_of(&maker);
    let haczhu = Fold64::from(100_000_000).unwrap();
    let check =
        TexCellExecute::create_signed(owner, vec![TexCell::CondZhuEq { haczhu }], &maker).unwrap();

    // An empty account retains the incoming amount's encoding. Both 1:248
    // and 10:247 are 1 HAC. Even a fraction of a zhu must change the result.
    for (amount, equal) in [
        (Amount::mei(1), true),
        (Amount::small(10, 247), true),
        (Amount::unit238(9_999_999_999), false),
        (Amount::unit238(10_000_000_001), false),
    ] {
        let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
        let tx = build_tx(
            3,
            &addr_of(&main),
            Amount::zhu(2),
            0,
            vec![
                Action::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(owner), amount)),
                Action::TexCellExecute(check.clone()),
            ],
            &[&main],
        );
        let result = run_flow(&tx, &mut ctx);
        if equal {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err().msg, "cell condition zhu check failed");
        }
    }
}

#[test]
fn tex_zhu_eq_clears_a_balance_from_an_earlier_transaction() {
    let main = acc(1);
    let seller = acc(7);
    let buyer = acc(8);
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    let transfer = Action::TransferHacTo(TransferHacTo::new(
        AddrOrPtr::Addr(addr_of(&seller)),
        Amount::small(100, 240),
    ));
    let fund = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        0,
        vec![transfer],
        &[&main],
    );
    run_flow(&fund, &mut ctx).unwrap();
    // The empty account kept 100:240, while Amount::zhu(100) produces 1:242.
    assert_eq!(
        balance(&mut ctx, &addr_of(&seller)),
        Amount::small(100, 240)
    );

    ctx.env.height += 1;
    let haczhu = Fold64::from(100).unwrap();
    let pay = TexCellExecute::create_signed(
        addr_of(&seller),
        vec![
            TexCell::CondZhuAtLeast { haczhu },
            TexCell::CondZhuAtMost { haczhu },
            TexCell::CondZhuEq { haczhu },
            TexCell::ZhuPay { haczhu },
        ],
        &seller,
    )
    .unwrap();
    let get = TexCellExecute::create_signed(
        addr_of(&buyer),
        vec![TexCell::ZhuGet { haczhu }, TexCell::CondZhuEq { haczhu }],
        &buyer,
    )
    .unwrap();
    let trade = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        0,
        vec![Action::TexCellExecute(pay), Action::TexCellExecute(get)],
        &[&main],
    );
    run_flow(&trade, &mut ctx).unwrap();
    assert_eq!(balance(&mut ctx, &addr_of(&seller)), Amount::zero());
    assert_eq!(balance(&mut ctx, &addr_of(&buyer)), Amount::zhu(100));
}

#[test]
fn tex_delivers_diamonds_before_next_action_or_at_end() {
    use base::corestate::{hacd_add, CoreState, DIAMOND_STATUS_NORMAL};
    use field::{DiamondNameListMax200, DiamondNumber, DiamondSto};
    use protocol::transfer::TransferHacdTo;

    let main = acc(1);
    let maker = acc(7);
    let peer = addr_of(&acc(8));
    let names = DiamondNameListMax200::from_readable("WTYUIA,WTYUIH").unwrap();
    let pay = TexCellExecute::create_signed(
        addr_of(&maker),
        vec![TexCell::DiaPay {
            diamonds: names.clone(),
        }],
        &maker,
    )
    .unwrap();
    let get =
        TexCellExecute::create_signed(addr_of(&main), vec![TexCell::DiaGet { dianum: 1 }], &main)
            .unwrap();

    for forward in [false, true] {
        let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
        hacd_add(ctx.layer(), &addr_of(&maker), &DiamondNumber::from(2)).unwrap();
        for name in names.as_list() {
            CoreState::wrap(ctx.layer()).diamond_set(
                name,
                &DiamondSto {
                    status: DIAMOND_STATUS_NORMAL,
                    address: addr_of(&maker),
                    ..Default::default()
                },
            );
        }
        let mut actions = vec![
            Action::TexCellExecute(pay.clone()),
            Action::TexCellRepeat(TexCellRepeat::from_signed(&get, 2).unwrap()),
        ];
        // The main can forward both names only once the whole 22/23 segment settles.
        if forward {
            actions.push(Action::TransferHacdTo(TransferHacdTo::new(
                AddrOrPtr::Addr(peer),
                names.clone(),
            )));
        }
        let tx = build_tx(3, &addr_of(&main), Amount::zhu(2), 99, actions, &[&main]);
        run_flow(&tx, &mut ctx).unwrap();
        let state = CoreState::wrap(ctx.layer());
        let expected = if forward { peer } else { addr_of(&main) };
        for name in names.as_list() {
            assert_eq!(state.diamond(name).unwrap().unwrap().address, expected);
        }
    }
}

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

#[test]
fn tex_diamond_payment_keeps_hard_errors_visible_in_either_order() {
    use base::corestate::{hacd_add, CoreState, DIAMOND_STATUS_NORMAL};
    use field::{DiamondNameListMax200 as Batch, DiamondNumber, DiamondSto};
    let main = acc(1);
    let maker = acc(7);
    let owner = addr_of(&maker);
    let names = Batch::from_readable("WTYUIA,WTYUIH,HYXYHY,MEKBSZ,VMEKBS").unwrap();
    let names = names.as_list();
    for (order, only_wrong_owner) in [
        ([1, 4], true),
        ([4, 1], true),
        ([1, 2], false),
        ([2, 1], false),
        ([1, 3], false),
        ([3, 1], false),
        ([2, 3], false),
        ([3, 2], false),
    ] {
        let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
        hacd_add(ctx.layer(), &owner, &DiamondNumber::from(1)).unwrap();
        for (i, addr) in [
            (0, owner),
            (1, addr_of(&main)),
            (3, owner),
            (4, addr_of(&main)),
        ] {
            let status = if i == 3 {
                Uint1::from(255)
            } else {
                DIAMOND_STATUS_NORMAL
            };
            CoreState::wrap(ctx.layer()).diamond_set(
                &names[i],
                &DiamondSto {
                    status,
                    address: addr,
                    ..Default::default()
                },
            );
        }
        let diamonds = Batch::from(vec![names[0], names[order[0]], names[order[1]]]).unwrap();
        let pay = TexCellExecute::create_signed(owner, vec![TexCell::DiaPay { diamonds }], &maker)
            .unwrap();
        let tx = build_tx(
            3,
            &addr_of(&main),
            Amount::zhu(2),
            99,
            vec![Action::TexCellExecute(pay)],
            &[&main],
        );
        let e = run_flow(&tx, &mut ctx).unwrap_err();
        assert!(e.is_fault(), "{e:?}");
        if order.contains(&3) {
            assert!(e.msg.contains("unknown status 255"), "{e:?}");
        } else if only_wrong_owner {
            assert!(e.msg.contains("does not belong"), "{e:?}");
        } else {
            assert!(e.is(sys::codes::NOT_FOUND), "{e:?}");
        }
        assert_eq!(
            CoreState::wrap(ctx.layer())
                .diamond(&names[0])
                .unwrap()
                .unwrap()
                .address,
            owner
        );
    }
}

#[test]
fn duplicate_tex_diamond_booking_leaves_all_fifo_records_intact() {
    use base::tex_ledger::{book_diamond_pay, TexLedger};
    use field::DiamondNameListMax200 as Batch;
    let mut ledger = TexLedger::default();
    let payer = addr_of(&acc(1));
    let first = Batch::from_readable("WTYUIA").unwrap();
    book_diamond_pay(&mut ledger, &payer, &first, 200).unwrap();
    let before = ledger.clone();
    for names in ["WTYUIH,WTYUIA", "WTYUIA,WTYUIH"] {
        let second = Batch::from_readable(names).unwrap();
        let err = book_diamond_pay(&mut ledger, &payer, &second, 200).unwrap_err();
        assert!(err.is_fault() && err.msg.contains("already recorded"));
        assert_eq!(ledger, before);
    }
}
