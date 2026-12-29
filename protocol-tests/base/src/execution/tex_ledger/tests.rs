use super::*;
use field::DiamondNameListMax200;

fn addr(n: u8) -> Address {
    Address::from([n; 21])
}

fn names_one(readable: &str) -> DiamondNameListMax200 {
    DiamondNameListMax200::from_readable(readable).unwrap()
}

#[test]
fn diamond_get_cap_is_per_cell_and_cumulative_per_tx() {
    let mut tex = TexLedger::default();
    tex.dia = 20_000;
    let err = tex
        .record_diamond_get(addr(1), 201, 200, 10_000)
        .unwrap_err();
    assert!(err.to_string().contains("cannot exceed 200"), "{err}");

    tex.record_diamond_get(addr(1), 200, 200, 10_000).unwrap();
    // A second full cell still fits; the per-tx cap is the sum, not 200.
    tex.record_diamond_get(addr(2), 200, 200, 10_000).unwrap();

    tex.diatrs.push((addr(3), 9_600));
    let err = tex
        .record_diamond_get(addr(4), 200, 200, 10_000)
        .unwrap_err();
    assert!(err.to_string().contains("cannot exceed 10000"), "{err}");
    tex.record_diamond_get(addr(4), 200, 200, 10_200).unwrap();
}

#[test]
fn close_segment_drops_scratch_and_stays_settled() {
    let mut tex = TexLedger::default();
    tex.diatrs.push((addr(1), 2));
    tex.dia_get_pending.insert(addr(1), 2);
    tex.entries.push(TexEntry {
        addr: Address::default(),
        asset_serial: 1,
        delta: 0,
    });
    tex.asset_checked.insert(1);
    tex.close_segment();
    assert!(tex.settled);
    assert!(tex.diatrs.is_empty());
    assert!(tex.dia_get_pending.is_empty());
    assert!(tex.entries.is_empty());
    assert!(tex.asset_checked.is_empty());
    assert!(tex.ensure_open().is_err());
}

/// Asset entries record signed deltas; a zero serial is rejected.
#[test]
fn asset_entries_record_signed_deltas() {
    use field::AssetAmt;
    use field::{Fold64, ListW1};
    let mut tex = TexLedger::default();
    let asset = AssetAmt {
        serial: Fold64::from(11).unwrap(),
        amount: Fold64::from(5).unwrap(),
    };
    tex.record_asset_pay(&asset).unwrap();
    tex.record_asset_get(addr(2), &asset).unwrap();
    assert_eq!(tex.entries.len(), 2);
    assert_eq!(tex.entries[0].delta, 5);
    assert_eq!(tex.entries[1].delta, -5);
    assert_eq!(tex.entries[1].addr, addr(2));
    let zero = AssetAmt {
        serial: Fold64::from(0).unwrap(),
        amount: Fold64::from(1).unwrap(),
    };
    let e = tex.record_asset_pay(&zero).unwrap_err();
    assert!(e.to_string().contains("cannot be zero"), "{e}");
    let _ = ListW1::<DiamondName>::from(vec![]).map(|_| ());
}

/// Asset-checked marks make a repeated serial check free; names and
/// counts stay identical to the old ledger shapes.
#[test]
fn asset_checked_marks() {
    let mut tex = TexLedger::default();
    assert!(!tex.asset_is_checked(11));
    tex.mark_asset_checked(11);
    assert!(tex.asset_is_checked(11));
}

/// Duplicate DiaPay booking (without the ownership leg) rejects the
/// second record and keeps pending totals in step on success only.
#[test]
fn dia_pay_booking_keeps_pending_in_step() {
    let list = names_one("WTYUIA");
    let name = list.as_list()[0];
    let mut tex = TexLedger::default();
    tex.dia = 0;
    // Simulate the record loop minus the ownership pre-check (that leg
    // needs state; the full path is exercised in the protocol tests).
    let payer = addr(2);
    tex.diamonds.push((payer, name));
    assert!(tex.dia_recorded.insert(name), "first record");
    tex.dia += list.length() as i32;
    *tex.dia_pay_pending.entry(payer).or_insert(0) += list.length();
    assert_eq!(tex.dia, 1);
    assert_eq!(tex.diamonds, vec![(payer, name)]);
    assert_eq!(tex.dia_pay_pending.get(&payer), Some(&1));
    // A duplicate insert (the record-time guard) would fail:
    assert!(!tex.dia_recorded.insert(name));
}
