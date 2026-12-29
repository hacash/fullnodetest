use base::params::ParamSection;
use field::{Decode, Encode};

use super::*;
use base::params::ParamTable;
use sys::codes;

fn sample() -> ProtocolParams {
    ProtocolParams {
        max_tx_size: 4096,
        max_fee: 1_000_000,
        ..ProtocolParams::default()
    }
}

/// Roundtrip through the typed table: put -> get decodes the same value;
/// the section name is exactly "protocol.params".
#[test]
fn param_table_roundtrip() {
    let mut table = ParamTable::new();
    assert_eq!(ProtocolParams::SECTION_NAME, "protocol.params");
    table.put(sample()).unwrap();
    assert!(table.put(sample()).is_err(), "duplicate section name fails");
    let back = table.get::<ProtocolParams>().unwrap();
    assert_eq!(back, sample());

    // The whole table serializes and rebuilds (chain spec data path).
    let bytes = table.encode_all();
    let rebuilt = ParamTable::decode_all(&bytes).unwrap();
    assert_eq!(rebuilt.get::<ProtocolParams>().unwrap(), sample());
}

/// Missing section: no fallback ever (D12).
#[test]
fn missing_section_is_an_error() {
    let table = ParamTable::new();
    let e = table.get::<ProtocolParams>().unwrap_err();
    assert!(e.is(codes::MISSING_PARAM_SECTION), "got {:?}", e);
}

/// Raw wire roundtrip and truncation rejection; the inline standard
/// values survive the wire unchanged.
#[test]
fn wire_roundtrip() {
    let p = sample();
    let bytes = p.encode();
    assert_eq!(p.size(), bytes.len());
    let (back, used) = ProtocolParams::decode(&bytes, ()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, p);
    assert_eq!(&bytes[16..20], &p.tx_actions_max.to_be_bytes());
    assert_eq!(back.encode(), bytes);
    assert!(ProtocolParams::decode(&bytes[..bytes.len() - 1], ()).is_err());

    let std = ProtocolParams::default();
    let bytes = std.encode();
    let (back, used) = ProtocolParams::decode(&bytes, ()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, std);
    assert_eq!(
        std.decode_gas_budget(std.tx_gas_budget_cap_byte),
        111_911,
        "cap byte row of the 1.07 budget table"
    );
}

/// The inline values pin the orchestrator contract (CT0 param list).
#[test]
fn inline_standard_values() {
    let p = ProtocolParams::default();
    assert_eq!(p.tx_actions_max, 200);
    assert_eq!(p.ast_tree_depth_max, 6);
    assert_eq!(p.max_type3_signers, 200);
    assert_eq!(p.tex_repeat_times_max, 200);
    assert_eq!(p.tex_repeat_cells_max_per_tx, 1024);
    assert_eq!(p.tex_repeat_cells_max, 1024);
    assert_eq!(p.ast_snapshot_try_gas, 40);
    assert_eq!(p.type1_deprecated_after_height, 0);
    assert_eq!(p.fee_size_limit_after_height, 200_000);
    assert_eq!(p.max_fee_size_after_limit_height, 6);
    assert_eq!(p.tx_gas_budget_cap_byte, 99);
    assert_eq!(p.initial_fee_purity_floor, 50_000_000_000);
    // E-T3 values (old MAINNET_PARAMS.protocol).
    assert_eq!(p.diamond_form_flag, 1);
    assert_eq!(p.tex_diamond_pay_max, 60_000);
    assert_eq!(p.tex_diamond_get_max, 200);
    assert_eq!(p.tex_diamond_get_max_per_tx, 10_000);
    // TEX refusal window [800000, 802500) (old
    // base::TEX_REPEAT_DISABLE_{FROM,UNTIL}_HEIGHT).
    assert!(p.tex_repeat_enabled_at(799_999));
    assert!(!p.tex_repeat_enabled_at(800_000));
    assert!(!p.tex_repeat_enabled_at(802_499));
    assert!(p.tex_repeat_enabled_at(802_500));
    assert_eq!(SETTLEMENT_SCALE, 1_000_000);
}

/// Floor schedule semantics (old `fee_purity_floor_at`).
#[test]
fn floor_schedule() {
    let reds = [(100u64, 10u64), (200, 5)];
    assert_eq!(fee_purity_floor_at(50, &reds, 0), 50);
    assert_eq!(fee_purity_floor_at(50, &reds, 100), 10);
    assert_eq!(fee_purity_floor_at(50, &reds, 250), 5);
    // A later entry never RAISES the floor.
    assert_eq!(fee_purity_floor_at(50, &[(100, 60)], 150), 50);
}

/// Burn pricing: ceil(cost × fee232 / (size × 10⁶)) in u238.
#[test]
fn burn_pricing_ceil() {
    let out = calc_burn_amount_238(111_911, 10i128.pow(17), 300).unwrap();
    assert_eq!(
        out.to_unit_u128(field::UNIT_238).unwrap(),
        37_303_666_666_667
    );
    // Sub-scale pricing still ceils to exactly 1 u238.
    let out = calc_burn_amount_238(1, 10, 300).unwrap();
    assert_eq!(out.to_unit_u128(field::UNIT_238).unwrap(), 1);
    assert!(calc_burn_amount_238(0, 1, 1).is_err());
    assert!(calc_burn_amount_238(1, 0, 1).is_err());
}
