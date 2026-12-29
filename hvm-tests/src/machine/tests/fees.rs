use super::*;

/// The strict (replay-mode) fee boundary: an under-funded minimum
/// rejects with the old message, the exact minimum deploys and books
/// the burn.
#[test]
fn deploy_leg_strict_fee_boundary() {
    let mut ctx = priced_ctx();
    ctx.tx_fee_purity = 200_000_000_000;
    let mut sto = vmwire::rt::ContractSto::default();
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
        .unwrap();
    let charge_bytes = sto.size() + CONTRACT_DEPLOY_CHARGE_OVERHEAD_BYTES;
    let min = contract_protocol_cost_min(ctx.tx_fee_purity, charge_bytes, 10_000).unwrap();
    let below = Amount::coin_u128(min.to_238_u128().unwrap().saturating_sub(1), UNIT_238);
    // Below the legacy minimum rejects; nothing stored.
    let req = deploy_req(3, sto.clone(), below, vec![]);
    let e = contract_deploy(&mut machine(), &mut ctx, req).unwrap_err();
    assert!(
        e.msg.contains("protocol fee must be at least"),
        "got {}",
        e.msg
    );
    let caddr = vmwire::rt::ContractAddress::calculate(
        &main_addr(),
        &Uint4::from(3),
        &crate::test_address_policy(),
    )
    .unwrap();
    {
        let vs = VMState::wrap(ctx.layer());
        assert!(vs.contract(&caddr).unwrap().is_none());
    }

    // Prefund and pay exactly the minimum: deploys and books the burn.
    hac_add(
        ctx.layer(),
        &main_addr(),
        &Amount::coin_u128(1_000_000_000_000_000, UNIT_238),
    )
    .unwrap();
    let req = deploy_req(3, sto.clone(), min.clone(), vec![]);
    contract_deploy(&mut machine(), &mut ctx, req).unwrap();
    let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
    assert_eq!(
        total.contracts.protocol_cost_burn_238.uint(),
        min.to_238_u128().unwrap()
    );
    let vs = VMState::wrap(ctx.layer());
    assert!(vs.contract(&caddr).unwrap().is_some());
}

#[test]
fn deploy_allowance_applies_before_pricing() {
    let mut ctx = priced_ctx();
    let mut sto = vmwire::rt::ContractSto::default();
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
        .unwrap();
    let raw_bytes = sto.size() + CONTRACT_DEPLOY_CHARGE_OVERHEAD_BYTES;
    ctx.params
        .put(ContractStorageFreeBytes {
            deploy: raw_bytes as u64 - 1,
            update: 0,
        })
        .unwrap();
    let req = deploy_req(4, sto.clone(), Amount::zero(), vec![]);
    let error = contract_deploy(&mut machine(), &mut ctx, req).unwrap_err();
    assert!(
        error.msg.contains("bytes=1, periods=10000"),
        "{}",
        error.msg
    );

    ctx.params.put_replace(ContractStorageFreeBytes {
        deploy: raw_bytes as u64 + 1,
        update: 0,
    });
    let req = deploy_req(4, sto, Amount::zero(), vec![]);
    contract_deploy(&mut machine(), &mut ctx, req).unwrap();
    let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
    assert_eq!(total.contracts.deploy_count.uint(), 1);
    assert_eq!(total.contracts.protocol_cost_burn_238.uint(), 0);
}

#[test]
fn deploy_allowance_limits_discount_quota_usage() {
    use crate::contract_vm::{
        ContractStorageFeeParams, BLOCK_BUDGET_START_KEY, BLOCK_BUDGET_USED_KEY,
    };
    use field::Uint12;

    for mode in [ExecMode::Replay, ExecMode::Sync] {
        let mut ctx = priced_ctx();
        ctx.env.mode = mode;
        let cfg = ContractStorageFeeParams {
            target_capacity_blocks: 1000,
            curve_steps: 1000,
            period_floor: 10,
            max_block_discount_bytes: 1,
            supplement_schedule: vec![(0, 10)],
            ..ContractStorageFeeParams::disabled()
        };
        ctx.params.put_replace(cfg.clone());
        ctx.layer()
            .set(BLOCK_BUDGET_START_KEY, Uint12::from(10_000u128).encode());
        ctx.layer()
            .set(BLOCK_BUDGET_USED_KEY, Uint12::default().encode());

        let mut sto = vmwire::rt::ContractSto::default();
        sto.userfuncs
            .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
            .unwrap();
        let raw_bytes = sto.size() + CONTRACT_DEPLOY_CHARGE_OVERHEAD_BYTES;
        ctx.params
            .put(ContractStorageFreeBytes {
                deploy: raw_bytes as u64 - 1,
                update: 0,
            })
            .unwrap();
        let price = contract_protocol_cost_min(50_000_000_000, 1, 10).unwrap();
        hac_add(ctx.layer(), &main_addr(), &price).unwrap();
        let req = deploy_req(4, sto.clone(), price, vec![]);
        contract_deploy(&mut machine(), &mut ctx, req).unwrap();

        ctx.params.put_replace(ContractStorageFreeBytes {
            deploy: u64::MAX,
            update: 0,
        });
        let req = deploy_req(5, sto, Amount::zero(), vec![]);
        contract_deploy(&mut machine(), &mut ctx, req).unwrap();

        let fee = cfg.to_env(ctx.env.height);
        let snapshot = read_block_contract_storage_snapshot(
            ctx.layer(),
            &fee,
            fee.discount.as_ref().unwrap(),
            10,
        )
        .unwrap()
        .unwrap();
        assert_eq!(snapshot.used_discount, 1);
        let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
        assert_eq!(total.contracts.charge_bytes_total.uint(), raw_bytes as u128);
        assert_eq!(total.contracts.deploy_count.uint(), 2);
    }
}
