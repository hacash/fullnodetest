//! Gas accounting: `VmGasStats` construction/merging with saturating
//! math, extraction of gas dimensions from node JSON responses, and the
//! contract protocol-fee estimators for deploy/update actions.
//!
//! Invariants: negative or malformed gas values parse to `None`/0 rather
//! than erroring; a total-only response is expanded with zero resource and
//! storage dimensions. The fee estimators sign a throwaway type-3 tx to
//! measure `fee_purity`, require `fee_purity * charge_bytes * 10_000`
//! scaled up by a +3% safety margin, and iterate (at most 6 times) until
//! the settled amount stops changing — the result is always a representable
//! Amount covering the chain's minimum protocol fee for those charge bytes.

use super::*;

pub(super) fn vm_gas_from_total(total: u64) -> VmGasStats {
    VmGasStats {
        compute: i64::try_from(total).unwrap_or(i64::MAX),
        resource: 0,
        storage: 0,
    }
}

pub(super) fn vm_gas_total_u64(g: VmGasStats) -> u64 {
    nonneg_i64_to_u64(g.total()).unwrap_or(0)
}

pub(super) fn vm_gas_saturating_add(base: VmGasStats, more: VmGasStats) -> VmGasStats {
    base.checked_add(&more).unwrap_or(VmGasStats {
        compute: base.compute.saturating_add(more.compute),
        resource: base.resource.saturating_add(more.resource),
        storage: base.storage.saturating_add(more.storage),
    })
}

pub(super) fn parse_json_gas_stats(v: &serde_json::Value) -> Option<VmGasStats> {
    fn nonneg(value: Option<i64>) -> Option<i64> {
        value.and_then(|n| if n >= 0 { Some(n) } else { None })
    }

    fn parse_one(value: &serde_json::Value) -> Option<VmGasStats> {
        if let Some(n) = value.as_u64() {
            return Some(vm_gas_from_total(n));
        }
        if let Some(n) = value.as_i64() {
            return if n >= 0 {
                Some(vm_gas_from_total(n as u64))
            } else {
                None
            };
        }
        let obj = value.as_object()?;
        let compute = nonneg(obj.get("compute").and_then(json_i64));
        let resource = nonneg(obj.get("resource").and_then(json_i64));
        let storage = nonneg(obj.get("storage").and_then(json_i64));
        let has_dims = compute.is_some() || resource.is_some() || storage.is_some();
        if has_dims {
            return Some(VmGasStats {
                compute: compute.unwrap_or(0),
                resource: resource.unwrap_or(0),
                storage: storage.unwrap_or(0),
            });
        }
        let total = nonneg(obj.get("total").and_then(json_i64))?;
        Some(vm_gas_from_total(total as u64))
    }

    parse_one(&v["gas_use"]).or_else(|| parse_one(&v["gas_used"]))
}

pub(super) fn apply_vm_gas_to_step(result: &mut StepResult, gas: Option<VmGasStats>) {
    if let Some(g) = gas {
        result.vm_gas_used = Some(vm_gas_total_u64(g));
        result.vm_gas_compute = nonneg_i64_to_u64(g.compute);
        result.vm_gas_resource = nonneg_i64_to_u64(g.resource);
        result.vm_gas_storage = nonneg_i64_to_u64(g.storage);
    } else {
        result.vm_gas_used = None;
        result.vm_gas_compute = None;
        result.vm_gas_resource = None;
        result.vm_gas_storage = None;
    }
}

pub(super) fn max_amount_by_238(a: &Amount, b: &Amount) -> Amount {
    let a238 = a.to_238_u128().unwrap_or(0);
    let b238 = b.to_238_u128().unwrap_or(0);
    if a238 >= b238 { a.clone() } else { b.clone() }
}

pub fn estimate_contract_protocol_cost_auto(
    tx_fee: &Amount,
    nonce: Uint4,
    construct_argv: &BytesW2,
    contract_sto: &vm::contract::ContractSto,
) -> Amount {
    const SAFETY_NUM: u128 = 103;
    const SAFETY_DEN: u128 = 100;
    const MAX_ITERS: usize = 6;

    let charge_bytes = hvm::contract::contract_deploy_charge_bytes(contract_sto) as u128;
    if charge_bytes == 0 {
        return Amount::zero();
    }

    let fee238 = tx_fee.to_238_u128().unwrap_or(0);
    let periods = 10_000u128;

    let dummy_acc = Account::create_by_password(MAIN_ACCOUNT_PASSWORD).unwrap();
    let dummy_addr = Address::from(*dummy_acc.address());

    let mut cur = Amount::unit232(1);
    let mut best_need: u128 = 0;

    for _ in 0..MAX_ITERS {
        let mut act = crate::wire::deploy_action();
        act.protocol_cost = cur.clone();
        act.nonce = nonce;
        act.construct_argv = construct_argv.clone();
        act.contract = contract_sto.clone();

        let mut tx = Builder::standard_by(3, dummy_addr, tx_fee.clone(), curtimes())
            .expect("type-3 transaction");
        tx.push_action(typed(act)).unwrap();
        tx.set_gas_max(0).expect("standard transaction");
        if tx
            .fill_sign_account(&dummy_acc, &mainnet::params::address_policy())
            .is_err()
        {
            break;
        }

        let mut fee_purity = tx.build().fee_purity(&mainnet::params::address_policy()) as u128;
        if fee238 > 0 && fee_purity == 0 {
            fee_purity = 1;
        }

        let mut need = fee_purity
            .saturating_mul(charge_bytes)
            .saturating_mul(periods);
        need = need
            .saturating_mul(SAFETY_NUM)
            .saturating_add(SAFETY_DEN - 1)
            / SAFETY_DEN;

        if need > best_need {
            best_need = need;
        }

        let next = Amount::coin_u128(
            best_need.max(1).div_ceil(::protocol::SETTLEMENT_SCALE),
            ::protocol::GAS_SETTLEMENT_UNIT,
        );
        if next == cur {
            break;
        }
        cur = next;
    }

    cur
}

pub fn estimate_contract_update_protocol_cost(
    tx_fee: &Amount,
    edit: &vm::contract::ContractEdit,
) -> Amount {
    const SAFETY_NUM: u128 = 103;
    const SAFETY_DEN: u128 = 100;
    const MAX_ITERS: usize = 6;

    let charge_bytes = field::Encode::size(edit) as u128;
    if charge_bytes == 0 {
        return Amount::zero();
    }

    let fee238 = tx_fee.to_238_u128().unwrap_or(0);
    let periods = 10_000u128;

    let dummy_acc = Account::create_by_password(MAIN_ACCOUNT_PASSWORD).unwrap();
    let dummy_addr = Address::from(*dummy_acc.address());

    let mut cur = Amount::unit232(1);
    let mut best_need: u128 = 0;

    for _ in 0..MAX_ITERS {
        let mut act = crate::wire::update_action();
        act.protocol_cost = cur.clone();
        act.edit = edit.clone();

        let mut tx = Builder::standard_by(3, dummy_addr, tx_fee.clone(), curtimes())
            .expect("type-3 transaction");
        tx.push_action(typed(act)).unwrap();
        tx.set_gas_max(0).expect("standard transaction");
        if tx
            .fill_sign_account(&dummy_acc, &mainnet::params::address_policy())
            .is_err()
        {
            break;
        }

        let mut fee_purity = tx.build().fee_purity(&mainnet::params::address_policy()) as u128;
        if fee238 > 0 && fee_purity == 0 {
            fee_purity = 1;
        }

        let mut need = fee_purity
            .saturating_mul(charge_bytes)
            .saturating_mul(periods);
        need = need
            .saturating_mul(SAFETY_NUM)
            .saturating_add(SAFETY_DEN - 1)
            / SAFETY_DEN;

        if need > best_need {
            best_need = need;
        }
        let next = Amount::coin_u128(
            best_need.max(1).div_ceil(::protocol::SETTLEMENT_SCALE),
            ::protocol::GAS_SETTLEMENT_UNIT,
        );
        if next == cur {
            break;
        }
        cur = next;
    }

    cur
}
