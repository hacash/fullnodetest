use super::*;

use crate::testutil::FakeBridge;

/// FIN fixed-point program end-to-end: FIN3 mul_div on (7,3,2) =
/// 10.5 — Floor keeps 10, HalfUp rounds to 11 (both results cast to
/// the sample width U8). The sub-id mark is the consensus immediate.
#[test]
fn fin_program_muldiv_round_faces() {
    let bridge = FakeBridge::new(vec![]);
    // PU8 7, PU8 3, PU8 2, FIN3 mark, RET.
    let body = |mark: u8| {
        let codes = vec![0x20u8, 0x07, 0x20, 0x03, 0x20, 0x02, 0xce, mark, 0xee];
        verify::verify_bytecodes(&codes).unwrap();
        Arc::new(codes)
    };
    // FIN3/1 mul_div_floor.
    let rv = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(body(0x01), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::U8(10), "mul_div_floor(7*3/2)");
    // FIN3/3 mul_div_half_up.
    let rv = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(body(0x03), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::U8(11), "mul_div_half_up(7*3/2)");
    // FIN3/0 mul_div_exact faults on the remainder (old spec-name tip).
    let e = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(body(0x00), None, EffectMode::Edit)
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::Arithmetic, "mul_div_exact: {:?}", e);
}
