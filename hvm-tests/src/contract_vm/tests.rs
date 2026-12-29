use super::discount::capacity_for_rate;
use crate::budget::transient::Boundary::Action;

use base::state::StateLayer;
use field::{Decode, Encode};
use sys::{codes, Ret};

use super::*;

fn disc() -> ContractDiscountEnv {
    ContractDiscountEnv {
        target_capacity_blocks: 1_000,
        curve_steps: 1_000,
        period_floor: 10,
        max_block_discount_bytes: 16 * 1024,
    }
}

#[test]
fn storage_fee_wire_and_schedule_boundaries() {
    const RAW: &[u8] = &[
        1, // version
        0, 0, 0, 0, 0, 0, 3, 232, // target capacity blocks
        0, 0, 0, 0, 0, 0, 3, 232, // curve steps
        0, 0, 0, 0, 0, 0, 0, 10, // period floor
        0, 0, 0, 0, 0, 0, 64, 0, // block discount quota
        0, 0, 0, 0, 0, 0, 39, 16, // full price
        0, 0, 0, 2, // entries
        0, 0, 0, 0, 0, 0, 3, 232, // first height (1000)
        0, 0, 0, 0, 0, 0, 0, 5, // first rate
        0, 0, 0, 0, 0, 0, 7, 208, // second height (2000)
        0, 0, 0, 0, 0, 0, 0, 9, // second rate
    ];
    let (params, consumed) = ContractStorageFeeParams::decode(RAW, ()).unwrap();
    assert_eq!(consumed, RAW.len());
    assert_eq!(params.encode(), RAW);
    assert!(params.validate().is_ok());
    assert!(ContractStorageFeeParams::decode(&RAW[..RAW.len() - 1], ())
        .unwrap_err()
        .is(codes::INVALID_FORMAT));
    for (height, rate) in [(0, 5), (999, 5), (1000, 5), (1999, 5), (2000, 9), (2001, 9)] {
        assert!(params.is_active_at(height));
        assert_eq!(params.active_rate(height), Some(rate));
        assert_eq!(params.capacity_at(height).unwrap(), u128::from(rate) * 1000);
        assert_eq!(params.to_env(height).discount, Some(disc()));
    }
}

#[test]
fn discount_curve_rejects_invalid_capacity_overflow_and_price() {
    let env = disc();
    for (remaining, capacity, max_periods, message) in [
        (0, 0, 10_000, "capacity is zero"),
        (0, u128::MAX, 10_000, "price curve overflow"),
        (0, 1_000, 100, "curve exceeds full price"),
    ] {
        let error = discount_periods(&env, remaining, capacity, max_periods).unwrap_err();
        assert!(error.is(codes::INVALID_FORMAT));
        assert!(error.msg.contains(message));
    }
    assert_eq!(
        capacity_for_rate(u64::MAX, u64::MAX),
        u128::from(u64::MAX).pow(2)
    );
}

/// The §3.4 fee vector: a 10,000-byte deploy at the 5×10¹⁰ u232/byte
/// floor prices at the design-note HAC values across the period rows.
#[test]
fn ten_kb_fee_vector_matches_design_notes() {
    let purity = 50_000_000_000u64;
    let table: [(u64, u128); 5] = [
        (10, 5_000_000_000_000_000),
        (1_000, 500_000_000_000_000_000),
        (5_000, 2_500_000_000_000_000_000),
        (9_000, 4_500_000_000_000_000_000),
        (10_000, 5_000_000_000_000_000_000),
    ];
    for (periods, expected_u232) in table {
        let min = contract_protocol_cost_min(purity, 10_000, periods).unwrap();
        // The Amount is in u238 units; one u238 = 10^6 u232 and the
        // table rows are exact multiples.
        assert_eq!(
            min.to_unit_u128_exact(field::UNIT_SHUO).unwrap(),
            expected_u232,
            "10 KB fee vector at periods {periods}"
        );
    }
    let disc = contract_protocol_cost_min(purity, 10_000, 10)
        .unwrap()
        .to_unit_u128_exact(field::UNIT_SHUO)
        .unwrap();
    let full = contract_protocol_cost_min(purity, 10_000, 10_000)
        .unwrap()
        .to_unit_u128_exact(field::UNIT_SHUO)
        .unwrap();
    assert_eq!(disc * 1000, full);
}

/// The curve: an empty bucket is the floor (10 periods); a full bucket
/// is P_max; the steps are linear.
#[test]
fn discount_curve_steps() {
    let env = disc();
    let capacity = discount_capacity(&env, 1_000).unwrap();
    assert_eq!(capacity, 1_000_000);
    assert_eq!(
        discount_periods(&env, capacity, capacity, 10_000).unwrap(),
        10
    );
    assert_eq!(discount_periods(&env, 0, capacity, 10_000).unwrap(), 10_000);
    // Half-used: ceil(1000 × 500000 / 1000000) = 500 steps → 5000.
    assert_eq!(
        discount_periods(&env, capacity / 2, capacity, 10_000).unwrap(),
        5_000
    );
    // Over the ceiling refuses.
    assert!(discount_periods(&env, 0, capacity, 9_999).is_err());
}

/// Snapshot read/consume: quota = min(B_start, K_max), consumption
/// accumulates, over-quota refuses without writing.
/// A minimal writable layer for the tests (MemState is read-only).
struct TestLayer {
    policy: chain_policy::ChainPolicy,
    map: std::collections::HashMap<Vec<u8>, Vec<u8>>,
}

impl TestLayer {
    fn new() -> Self {
        TestLayer {
            policy: crate::test_address_policy(),
            map: std::collections::HashMap::new(),
        }
    }
}

impl base::state::StateRead for TestLayer {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.policy.context()
    }
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        Ok(self.map.get(key).cloned())
    }
}

impl base::state::StateLayer for TestLayer {
    fn set(&mut self, key: &[u8], val: Vec<u8>) {
        self.map.insert(key.to_vec(), val);
    }
    fn del(&mut self, key: &[u8]) {
        self.map.remove(key);
    }
}

#[test]
fn snapshot_read_and_consume() {
    let env = ContractStorageFeeEnv {
        perm_periods_max: 10_000,
        fee_purity_floor: 50_000_000_000,
        discount: Some(disc()),
    };
    let mut layer = TestLayer::new();
    Action
        .write(&mut layer, BLOCK_BUDGET_START_KEY, 20_000)
        .unwrap();
    Action.write(&mut layer, BLOCK_BUDGET_USED_KEY, 0).unwrap();
    let snap = read_block_contract_storage_snapshot(&layer, &env, &disc(), 1_000)
        .unwrap()
        .unwrap();
    assert_eq!(snap.quota, 16_384, "quota clamps to K_max");
    assert_eq!(snap.remaining_quota(), 16_384);
    consume_block_contract_storage_discount(&mut layer, &snap, 100).unwrap();
    let snap2 = read_block_contract_storage_snapshot(&layer, &env, &disc(), 1_000)
        .unwrap()
        .unwrap();
    assert_eq!(snap2.used_discount, 100);
    assert_eq!(snap2.remaining_quota(), 16_284);
    // Over-quota refuses and writes nothing.
    assert!(consume_block_contract_storage_discount(&mut layer, &snap2, 100_000).is_err());
    let snap3 = read_block_contract_storage_snapshot(&layer, &env, &disc(), 1_000)
        .unwrap()
        .unwrap();
    assert_eq!(snap3.used_discount, 100);
    // Inactive env reads None.
    let mut off = env.clone();
    off.discount = None;
    assert!(
        read_block_contract_storage_snapshot(&layer, &off, &disc(), 1_000)
            .unwrap()
            .is_none()
    );
}

#[test]
fn missing_or_invalid_active_budget_is_fatal() {
    let discount = disc();
    let env = ContractStorageFeeEnv {
        perm_periods_max: 10_000,
        fee_purity_floor: 50_000_000_000,
        discount: Some(discount.clone()),
    };
    let assert_fatal = |layer: &TestLayer, diagnostic: &str| {
        let err = read_block_contract_storage_snapshot(layer, &env, &discount, 1_000).unwrap_err();
        assert!(err.is_fatal(), "{err:?}");
        assert!(err.msg.contains(diagnostic), "{err:?}");
    };
    let mut layer = TestLayer::new();
    assert_fatal(&layer, "snapshot missing");

    layer.set(BLOCK_BUDGET_START_KEY, vec![0]);
    assert_fatal(&layer, "failed decode");

    Action
        .write(&mut layer, BLOCK_BUDGET_START_KEY, 1_000_001)
        .unwrap();
    assert_fatal(&layer, "exceeds capacity");

    Action
        .write(&mut layer, BLOCK_BUDGET_START_KEY, 1_000)
        .unwrap();
    assert_fatal(&layer, "used key missing");

    Action
        .write(&mut layer, BLOCK_BUDGET_USED_KEY, 1_001)
        .unwrap();
    assert_fatal(&layer, "exceeds quota");
}
