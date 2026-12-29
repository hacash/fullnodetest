use super::*;

/// Condition cells: zhu/sat/dia actual + projected counters, asset
/// conditions with the serial check, height and chain.
#[test]
fn condition_cells() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(10)).unwrap();
    sat_add(ctx.layer(), &maker_addr, &field::Satoshi::from(7)).unwrap();
    hacd_add(ctx.layer(), &maker_addr, &field::DiamondNumber::from(2)).unwrap();
    // An asset record so the serial check passes.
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
    asset_add(
        ctx.layer(),
        &maker_addr,
        &field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(5).unwrap(),
        },
    )
    .unwrap();

    let cond = |cell: TexCell, ctx: &mut TestContext| -> Ret<ActOut> {
        run_bundle(ctx, vec![cell], &maker)
    };
    cond(
        TexCell::CondZhuAtLeast {
            haczhu: Fold64::from(10).unwrap(),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondZhuAtLeast {
            haczhu: Fold64::from(11).unwrap(),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert!(
        e.msg.contains("cell condition zhu check failed"),
        "{}",
        e.msg
    );
    cond(
        TexCell::CondSatEq {
            satoshi: Fold64::from(7).unwrap(),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondSatEq {
            satoshi: Fold64::from(8).unwrap(),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert!(
        e.msg.contains("cell condition sat check failed"),
        "{}",
        e.msg
    );
    cond(
        TexCell::CondDiaActualEq {
            diamond: Fold64::from(2).unwrap(),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondDiaActualEq {
            diamond: Fold64::from(3).unwrap(),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert!(e.msg.contains("actual dia check failed"), "{}", e.msg);
    // Projected == actual with no pending records.
    cond(
        TexCell::CondDiaProjectedEq {
            diamond: Fold64::from(2).unwrap(),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondDiaProjectedEq {
            diamond: Fold64::from(3).unwrap(),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert!(e.msg.contains("projected dia check failed"), "{}", e.msg);
    // Asset conditions run the serial check first.
    let e = cond(
        TexCell::CondAssetAtLeast {
            asset: field::AssetAmt {
                serial: Fold64::from(99).unwrap(),
                amount: Fold64::from(1).unwrap(),
            },
        },
        &mut ctx,
    )
    .unwrap_err();
    assert!(e.msg.contains("does not exist"), "{}", e.msg);
    cond(
        TexCell::CondAssetEq {
            asset: field::AssetAmt {
                serial: Fold64::from(11).unwrap(),
                amount: Fold64::from(5).unwrap(),
            },
        },
        &mut ctx,
    )
    .unwrap();
    // Height + chain (env height is 1).
    cond(
        TexCell::CondHeightAtLeast {
            height: BlockHeight::from(1),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondHeightAtMost {
            height: BlockHeight::from(0),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert_eq!(e.msg, "cell condition check failed");
    cond(
        TexCell::CondHeightAtMost {
            height: BlockHeight::from(1),
        },
        &mut ctx,
    )
    .unwrap();
    ctx.env.chain_id = 1;
    cond(
        TexCell::CondChainIdEq {
            chainid: field::Uint4::from(1),
        },
        &mut ctx,
    )
    .unwrap();
    let e = cond(
        TexCell::CondChainIdEq {
            chainid: field::Uint4::from(2),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert_eq!(e.msg, "cell condition chain id check failed");
}
