use super::*;
use vmwire::rt::FinRoundPolicy;

/// One rounding vector per FinRoundPolicy through the DIV kernel faces
/// (7 / 2 = 3.5):
/// Exact faults, Floor 3, Ceil 4, HalfUp 4 (rem 1 >= threshold 1),
/// HalfEven 4 (rem == d/2 and quo 3 is odd -> 4).
#[test]
fn div_rounding_vectors_per_policy() {
    let x = Value::U64(7);
    let y = Value::U64(2);
    let cases = [
        (FinRoundPolicy::Exact, None),
        (FinRoundPolicy::Floor, Some(3u64)),
        (FinRoundPolicy::Ceil, Some(4u64)),
        (FinRoundPolicy::HalfUp, Some(4u64)),
        (FinRoundPolicy::HalfEven, Some(4u64)),
    ];
    for (round, want) in cases {
        let got = div_with_round_checked(&x, &y, round, "div");
        match want {
            Some(v) => assert_eq!(got.unwrap(), Value::U64(v), "{round:?}"),
            None => assert_eq!(got.unwrap_err().0, ItrErrCode::Arithmetic, "{round:?}"),
        }
    }
    // HalfEven ties-to-even: 5 / 2 = 2.5 -> quo 2 is even -> stays 2.
    let got = div_with_round_checked(
        &Value::U64(5),
        &Value::U64(2),
        FinRoundPolicy::HalfEven,
        "div",
    );
    assert_eq!(got.unwrap(), Value::U64(2));
    // HalfUp rounds 2.5 up to 3 (rem 1 >= threshold 1).
    let got = div_with_round_checked(
        &Value::U64(5),
        &Value::U64(2),
        FinRoundPolicy::HalfUp,
        "div",
    );
    assert_eq!(got.unwrap(), Value::U64(3));
}

/// The family dispatchers through real catalog rows.
#[test]
fn family_dispatch_rows() {
    use vmwire::rt::fin_spec_lookup;
    let spec = |f, id| fin_spec_lookup(f, id).unwrap();
    // FIN2/9 sat_add saturates at the width.
    assert_eq!(
        fin2_checked(
            spec(vmwire::rt::Bytecode::FIN2, 9),
            &Value::U8(250),
            &Value::U8(10)
        )
        .unwrap(),
        Value::U8(255)
    );
    // FIN3/22 u64_mad: base width face.
    assert_eq!(
        fin3_checked(
            spec(vmwire::rt::Bytecode::FIN3, 22),
            &Value::U64(10),
            &Value::U64(3),
            &Value::U64(4)
        )
        .unwrap(),
        Value::U64(22)
    );
    // FIN4/0 mul_add_div_exact with remainder faults: (6*7+2)/4 = 11.
    assert_eq!(
        fin4_checked(
            spec(vmwire::rt::Bytecode::FIN4, 0),
            &Value::U64(6),
            &Value::U64(7),
            &Value::U64(2),
            &Value::U64(4)
        )
        .unwrap(),
        Value::U64(11)
    );
    assert_eq!(
        fin4_checked(
            spec(vmwire::rt::Bytecode::FIN4, 0),
            &Value::U64(1),
            &Value::U64(1),
            &Value::U64(1),
            &Value::U64(4)
        )
        .unwrap_err()
        .0,
        ItrErrCode::Arithmetic
    );
    // FINP4/1 cross_lte on wide products: x*y <= z*w.
    // 3*5=15 vs 2*7=14 -> false; 3*5=15 vs 3*5=15 -> true.
    assert_eq!(
        finp4_checked(
            spec(vmwire::rt::Bytecode::FINP4, 1),
            &Value::U128(3),
            &Value::U128(5),
            &Value::U128(2),
            &Value::U128(7)
        )
        .unwrap(),
        Value::Bool(false)
    );
    assert_eq!(
        finp4_checked(
            spec(vmwire::rt::Bytecode::FINP4, 1),
            &Value::U128(3),
            &Value::U128(5),
            &Value::U128(5),
            &Value::U128(3)
        )
        .unwrap(),
        Value::Bool(true)
    );
    // FINPOW3/0 rpow_half_up: 1.02^N shape (basis 102, base 100).
    assert_eq!(
        finpow3_checked(
            spec(vmwire::rt::Bytecode::FINPOW3, 0),
            &Value::U64(102),
            &Value::U64(2),
            &Value::U64(100)
        )
        .unwrap(),
        Value::U64(104)
    );
}
