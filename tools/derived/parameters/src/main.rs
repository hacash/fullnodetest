//! A chain that only needs fees, accounting and the upgrade identifier.
use field::{Decode, Encode};
use hvm::contract_vm::{ContractStorageFeeParams, VmFeePurityParams};

fn main() {
    let fee = VmFeePurityParams {
        initial_floor: 8,
        reductions: vec![(17, 4)],
    };
    let bytes = fee.encode();
    assert_eq!(
        bytes,
        [
            8u64.to_be_bytes().as_slice(),
            &1u32.to_be_bytes(),
            &17u64.to_be_bytes(),
            &4u64.to_be_bytes()
        ]
        .concat()
    );
    assert_eq!(VmFeePurityParams::decode(&bytes, ()).unwrap().0, fee);
    assert_eq!((fee.floor_at(16), fee.floor_at(17)), (8, 4));
    let schedule = ContractStorageFeeParams {
        rule_version: 1,
        target_capacity_blocks: 1000,
        curve_steps: 1000,
        period_floor: 10,
        max_block_discount_bytes: 16384,
        store_perm_periods_max: 10000,
        supplement_schedule: vec![(0, 1000), (17, 1500)],
    };
    let mut params = base::params::ParamTable::new();
    params.put(schedule.clone()).unwrap();
    let stored = hvm::budget::storage_fee_config(&params).unwrap().unwrap();
    assert_eq!(stored.encode(), schedule.encode());
    assert_eq!(stored.capacity_at(16).unwrap(), 1_000_000);
    assert_eq!(stored.capacity_at(17).unwrap(), 1_500_000);
    assert_eq!(stored.block_quota(999_999), 16384);
    assert_eq!(hvm::UPGRADE_FITSH_OPCODES, 2);
}
