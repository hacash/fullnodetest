use super::*;

/// The extra9 x9 law e2e (spec 8.4): a type-3 tx whose only action is the
/// test-local extra9 probe charges the meter gas x 9 at the top path; the
/// burn total books the converted used_net and the main pays fee + burn
/// (escrow refunds the rest). The non-extra9 counterpart (a plain HAC
/// transfer) books NO burn — the corrected c7 WIP expectation.
#[test]
fn extra9_times_nine_top_path_e2e() {
    let main = acc(1);
    let fund_zhu = 1_000_000_000u64;
    let fee = Amount::zhu(2);

    // extra9 probe: encoded size = kind(2) + marker(1) = 3; charge = 27.
    let tx = build_tx(
        3,
        &addr_of(&main),
        fee.clone(),
        99,
        vec![Action::Extra9Probe(Extra9Probe::new(Uint1::from(7)))],
        &[&main],
    );
    let probe_size = field::Encode::size(&Extra9Probe::new(Uint1::from(7)));
    assert_eq!(probe_size, 3, "kind prefix + one Uint1");
    let mut ctx = flow_ctx(&addr_of(&main), fund_zhu);
    ctx.sign = Some(field::Sign::default());
    run_flow(&tx, &mut ctx).unwrap();
    let meter_used = 3i64 * 9;
    let totals = protocol::exec::totals_of(&mut ctx).unwrap();
    let burn = totals[3];
    assert!(burn > 0, "the extra9 charge must book a burn");
    // main = fund - fee - burn; the unused escrow refunded in full.
    let expected_main = Amount::zhu(fund_zhu).to_238_u64().unwrap() as u128
        - fee.to_238_u64().unwrap() as u128
        - burn;
    assert_eq!(
        balance(&mut ctx, &addr_of(&main)),
        Amount::unit238(u64::try_from(expected_main).unwrap()),
        "main pays fee + the x9 burn, escrow refunds the rest"
    );
    // The burn total is the u238 conversion of the 27 gas units priced
    // like the flow does (fee_got in the pricing unit, floor-dominance, the
    // billing size as the denominator scale).
    let params = params();
    let price_fee = tx
        .fee_got()
        .to_unit_u128(protocol::params::FEE_PRICING_UNIT)
        .unwrap();
    let floor = params.floor_fee_purity_at(1) as u128;
    let purity_size = tx
        .billing_size(
            &chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
        )
        .unwrap() as u128;
    let purity_fee = price_fee.max(floor * purity_size) as i128;
    let expected_burn =
        protocol::params::calc_burn_amount_238(meter_used, purity_fee, purity_size as i128)
            .unwrap()
            .to_238_u64()
            .unwrap() as u128;
    assert_eq!(
        burn, expected_burn,
        "burn = u238(used_net x purity_fee / (size x scale))"
    );

    // Plain (non-extra9) action in the same shape: NO top-path charge, so
    // the burn total stays 0 (the corrected law; c7's WIP expected burn>0).
    let plain = build_tx(
        3,
        &addr_of(&main),
        fee,
        99,
        vec![Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(addr_of(&main)),
            Amount::zhu(1),
        ))],
        &[&main],
    );
    let mut ctx = flow_ctx(&addr_of(&main), fund_zhu);
    ctx.sign = Some(field::Sign::default());
    run_flow(&plain, &mut ctx).unwrap();
    let totals = protocol::exec::totals_of(&mut ctx).unwrap();
    assert_eq!(totals[3], 0, "a plain action books no top-path gas burn");
}

/// Legacy extra9 discount (non-type-3): the tx pays the FULL fee, the
/// miner receives fee_got (= fee - 1 unit), and the difference books as a
/// burn record (old tx_fee_burn90_238). Type 1/2 settle no gas.
#[test]
fn fee_deduct_and_legacy_extra9_burn_record() {
    let main = acc(1);
    let fund_zhu = 1_000_000_000u64;
    let fee = Amount::zhu(2);
    let tx = build_tx(
        2,
        &addr_of(&main),
        fee.clone(),
        0,
        vec![Action::Extra9Probe(Extra9Probe::new(Uint1::from(1)))],
        &[&main],
    );
    assert_eq!(
        tx.fee_got(),
        fee.unit_sub(1).unwrap(),
        "extra9 discount: fee_got = fee - 1 unit"
    );
    let mut ctx = flow_ctx(&addr_of(&main), fund_zhu);
    ctx.env.tx.ty = 2;
    ctx.sign = Some(field::Sign::default());
    run_flow(&tx, &mut ctx).unwrap();

    let totals = protocol::exec::totals_of(&mut ctx).unwrap();
    assert_eq!(
        totals[0],
        fee.to_238_u64().unwrap() as u128,
        "fee PAY total = full fee"
    );
    assert_eq!(
        totals[1],
        tx.fee_got().to_238_u64().unwrap() as u128,
        "fee GOT total = discounted"
    );
    assert_eq!(
        totals[2],
        (fee.to_238_u64().unwrap() - tx.fee_got().to_238_u64().unwrap()) as u128,
        "the one-unit discount books as the legacy burn record"
    );
    assert_eq!(totals[3], 0, "type 1/2 settle no gas");
    // The main pays exactly the full fee.
    assert_eq!(
        balance(&mut ctx, &addr_of(&main)),
        Amount::zhu(fund_zhu - 2),
        "main = fund - fee"
    );
}
