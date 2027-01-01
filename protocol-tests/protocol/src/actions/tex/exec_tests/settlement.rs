use super::*;

/// DiaPay/DiaGet + settlement: the FIFO delivery hands each recorded
/// name from its ORIGINAL payer to the DiaGet recipients; the dia
/// counter and the diamond counts settle in the same pass.
#[test]
fn dia_segment_settles_fifo() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let taker = sys::Account::create_by_secret_key_value([8u8; 32]).unwrap();
    let taker_addr = Address::from(*taker.address());
    let pay_names = vec![hacd_name(1), hacd_name(2)];
    let mut ctx = ctx_with(&main, 0);
    for name in &pay_names {
        let mut state = CoreState::wrap(ctx.layer());
        state.diamond_set(
            name,
            &DiamondSto {
                status: DIAMOND_STATUS_NORMAL,
                address: maker_addr,
                prev_engraved_height: BlockHeight::from(0),
                inscripts: Inscripts::default(),
            },
        );
    }
    hacd_add(ctx.layer(), &maker_addr, &field::DiamondNumber::from(2)).unwrap();
    let mut owned = field::DiamondOwnedForm::default();
    for name in &pay_names {
        owned.push_one(name).unwrap();
    }
    CoreState::wrap(ctx.layer()).diamond_owned_set(&maker_addr, &owned);

    // The maker commits 2 names; the taker's bundle gets them via DiaGet.
    let maker_cells = vec![TexCell::DiaPay {
        diamonds: DiamondNameListMax200::from(pay_names.clone()).unwrap(),
    }];
    let action = TexCellExecute::create_signed(maker_addr, maker_cells, &maker).unwrap();
    action.execute(&mut ctx).unwrap();
    assert_eq!(ctx.tex_ledger_mut_top().unwrap().dia, 2);

    let taker_cells = vec![TexCell::DiaGet { dianum: 2 }];
    let action = TexCellExecute::create_signed(taker_addr, taker_cells, &taker).unwrap();
    action.execute(&mut ctx).unwrap();

    // Settlement only needs the ledger at Top.
    crate::tex::exec::do_settlement(&mut ctx).unwrap();
    let state = CoreState::wrap(ctx.layer());
    for name in &pay_names {
        assert_eq!(state.diamond(name).unwrap().unwrap().address, taker_addr);
    }
    assert_eq!(
        state.balance(&maker_addr).unwrap().unwrap().diamond.uint(),
        0
    );
    assert_eq!(
        state.balance(&taker_addr).unwrap().unwrap().diamond.uint(),
        2
    );
    // The owned lists moved with the form flag on.
    assert!(state.diamond_owned(&maker_addr).unwrap().is_none());
    assert_eq!(
        state
            .diamond_owned(&taker_addr)
            .unwrap()
            .unwrap()
            .names
            .as_ref()
            .len(),
        2 * DiamondName::SIZE
    );
    drop(state);
    // The segment is closed: another settlement is refused.
    let e = crate::tex::exec::do_settlement(&mut ctx).unwrap_err();
    assert!(e.msg.contains("only run once"), "{}", e.msg);
}

/// Kind-23 pre-charges its gas ((times−1)×payload for non-asset cells)
/// and refuses the disable window from the caller-passed params.
#[test]
fn kind23_gas_and_window() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(10)).unwrap();
    ctx.gas = base::tx_view::GasMeter::unstarted();
    ctx.gas().initialize(10_000).unwrap();

    let cells = vec![zhu(1)];
    let rep = TexCellRepeat {
        times: field::Uint2::from(2),
        addr: maker_addr,
        cells: ListW1::from(cells.clone()).unwrap(),
        sign: {
            let h = tex_bundle_sign_stuff(&maker_addr, &cells);
            field::Sign::create_by(&maker, &h)
        },
    };
    // The payload is the ENCODED LIST size (count byte + cells), the
    // same figure the exec formula reads (old `self.cells.size()`).
    let payload = ListW1::from(cells.clone()).unwrap().size() as i64;
    let expect_gas = (2 - 1) * payload;
    {
        let (l, g) = ctx.split();
        crate::tex::execute_repeat(&rep, l, g)
    }
    .unwrap();
    assert_eq!(ctx.gas.used(), expect_gas, "repeat bills the extra payload");
    // Two iterations actually ran: escrow residual = 2 zhu.
    assert_eq!(ctx.tex_ledger_mut_top().unwrap().zhu, 2);

    // The window refusal reads the params section.
    ctx.env.height = 800_000;
    let e = {
        let (l, g) = ctx.split();
        crate::tex::execute_repeat(&rep, l, g)
    }
    .unwrap_err();
    assert!(e.msg.contains("refused on [800000, 802500)"), "{}", e.msg);
}

/// Asset escrow cells check the serial (zero/unknown refused) and book
/// signed entries; an uncancelled asset residual fails settlement.
#[test]
fn asset_cells_check_serial_and_settle() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(1)).unwrap();
    asset_add(
        ctx.layer(),
        &maker_addr,
        &field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(9).unwrap(),
        },
    )
    .unwrap();
    {
        let mut state = CoreState::wrap(ctx.layer());
        state.asset_set(
            &Fold64::from(11).unwrap(),
            &field::AssetSmelt {
                serial: Fold64::from(11).unwrap(),
                supply: Fold64::from(1_000_000).unwrap(),
                decimal: field::Uint1::from(8),
                issuer: maker_addr,
                ticket: field::BytesW1::default(),
                name: field::BytesW1::default(),
            },
        );
    }

    // Unknown serial refused before any move.
    let e = run_bundle(
        &mut ctx,
        vec![TexCell::AssetPay {
            asset: field::AssetAmt {
                serial: Fold64::from(99).unwrap(),
                amount: Fold64::from(1).unwrap(),
            },
        }],
        &maker,
    )
    .unwrap_err();
    assert!(e.msg.contains("does not exist"), "{}", e.msg);

    // Pay 3 then get 3: the residual cancels and settlement passes.
    run_bundle(
        &mut ctx,
        vec![
            TexCell::AssetPay {
                asset: field::AssetAmt {
                    serial: Fold64::from(11).unwrap(),
                    amount: Fold64::from(3).unwrap(),
                },
            },
            TexCell::AssetGet {
                asset: field::AssetAmt {
                    serial: Fold64::from(11).unwrap(),
                    amount: Fold64::from(3).unwrap(),
                },
            },
        ],
        &maker,
    )
    .unwrap();
    crate::tex::exec::do_settlement(&mut ctx).unwrap();
    assert_eq!(
        balance(&mut ctx, &maker_addr)
            .asset(Fold64::from(11).unwrap())
            .unwrap()
            .amount
            .uint(),
        9
    );

    // A one-sided pay leaves a residual: the settlement refuses. A
    // fresh context — after a settlement the ledger is CLOSED and no
    // further bundle may run in the same transaction (old ensure_open).
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(1)).unwrap();
    asset_add(
        ctx.layer(),
        &maker_addr,
        &field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(9).unwrap(),
        },
    )
    .unwrap();
    {
        let mut state = CoreState::wrap(ctx.layer());
        state.asset_set(
            &Fold64::from(11).unwrap(),
            &field::AssetSmelt {
                serial: Fold64::from(11).unwrap(),
                supply: Fold64::from(1_000_000).unwrap(),
                decimal: field::Uint1::from(8),
                issuer: maker_addr,
                ticket: field::BytesW1::default(),
                name: field::BytesW1::default(),
            },
        );
    }
    run_bundle(
        &mut ctx,
        vec![TexCell::AssetPay {
            asset: field::AssetAmt {
                serial: Fold64::from(11).unwrap(),
                amount: Fold64::from(1).unwrap(),
            },
        }],
        &maker,
    )
    .unwrap();
    let e = crate::tex::exec::do_settlement(&mut ctx).unwrap_err();
    assert_eq!(e.msg, "asset <11> settlement check failed");
}

#[test]
fn escrow_and_directed_payment_failures_are_faults() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let one = Fold64::from(1).unwrap();
    let asset = field::AssetAmt {
        serial: Fold64::from(11).unwrap(),
        amount: one,
    };
    let diamonds = DiamondNameListMax200::from(vec![hacd_name(1)]).unwrap();
    let to = AddrOrPtr::Ptr(0);
    let from = AddrOrPtr::Ptr(0);
    for cell in [
        zhu(1),
        TexCell::DirectedZhuPay {
            to: to.clone(),
            haczhu: one,
        },
        TexCell::DirectedZhuGet {
            from: from.clone(),
            haczhu: one,
        },
        TexCell::SatPay { satnum: one },
        TexCell::DirectedSatPay {
            to: to.clone(),
            satnum: one,
        },
        TexCell::DirectedSatGet {
            from: from.clone(),
            satnum: one,
        },
        TexCell::AssetPay {
            asset: asset.clone(),
        },
        TexCell::DirectedAssetPay {
            to: to.clone(),
            asset: asset.clone(),
        },
        TexCell::DirectedAssetGet {
            from: from.clone(),
            asset: asset.clone(),
        },
        TexCell::DiaPay {
            diamonds: diamonds.clone(),
        },
        TexCell::DirectedDiaPay {
            to,
            diamonds: diamonds.clone(),
        },
        TexCell::DirectedDiaGet { from, diamonds },
    ] {
        let expected = match &cell {
            TexCell::DiaPay { .. }
            | TexCell::DirectedDiaPay { .. }
            | TexCell::DirectedDiaGet { .. } => "does not belong",
            _ => "insufficient",
        };
        let mut ctx = ctx_with(&main, 0);
        ctx.env.tx.addrs = vec![main];
        let mut state = CoreState::wrap(ctx.layer());
        state.asset_set(
            &asset.serial,
            &field::AssetSmelt {
                serial: asset.serial,
                supply: Fold64::from(1_000_000).unwrap(),
                decimal: field::Uint1::from(8),
                issuer: main,
                ticket: field::BytesW1::default(),
                name: field::BytesW1::default(),
            },
        );
        state.diamond_set(
            &hacd_name(1),
            &DiamondSto {
                status: DIAMOND_STATUS_NORMAL,
                address: privkey(4),
                prev_engraved_height: BlockHeight::from(0),
                inscripts: Inscripts::default(),
            },
        );
        let err = run_bundle(&mut ctx, vec![cell.clone()], &maker).unwrap_err();
        assert!(
            err.is_fault() && err.msg.contains(expected),
            "{cell:?}: {err:?}"
        );
    }
}

#[test]
fn settlement_rechecks_owner_for_delivery_and_self_delivery() {
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let taker = sys::Account::create_by_secret_key_value([8u8; 32]).unwrap();
    let payer = Address::from(*maker.address());
    let name = hacd_name(1);
    for recipient in [&maker, &taker] {
        let mut ctx = ctx_with(&privkey(1), 0);
        let item = DiamondSto {
            status: DIAMOND_STATUS_NORMAL,
            address: payer,
            prev_engraved_height: BlockHeight::from(0),
            inscripts: Inscripts::default(),
        };
        let mut owned = field::DiamondOwnedForm::default();
        owned.push_one(&name).unwrap();
        CoreState::wrap(ctx.layer()).diamond_set(&name, &item);
        CoreState::wrap(ctx.layer()).diamond_owned_set(&payer, &owned);
        hacd_add(ctx.layer(), &payer, &field::DiamondNumber::from(1)).unwrap();
        run_bundle(
            &mut ctx,
            vec![TexCell::DiaPay {
                diamonds: DiamondNameListMax200::from(vec![name]).unwrap(),
            }],
            &maker,
        )
        .unwrap();
        run_bundle(&mut ctx, vec![TexCell::DiaGet { dianum: 1 }], recipient).unwrap();
        // Move the booked diamond before clearing, including its count and index.
        base::corestate::hacd_transfer(
            ctx.layer(),
            &payer,
            &privkey(4),
            &DiamondNameListMax200::from(vec![name]).unwrap(),
            true,
        )
        .unwrap();
        let err = crate::tex::exec::do_settlement(&mut ctx).unwrap_err();
        assert!(
            err.is_fault() && err.msg.contains("does not belong"),
            "{err:?}"
        );
        assert!(!ctx.tex_ledger_mut_top().unwrap().settled);
    }
}
