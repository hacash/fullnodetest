#[test]
fn width_errors_keep_the_contract_visible_value_type() {
    // FitSH negative-test receipts and locked error strings contain this text.
    let err = Value::U128(u64::MAX as u128 + 1)
        .cast_width(64)
        .unwrap_err();
    assert_eq!(err.0, ItrErrCode::CastFail);
    assert_eq!(err.1, "cannot cast U128(18446744073709551616) to U64");
}
