#[test]
fn business_errors_round_trip_every_single_byte() {
    use field::Encode;
    for n in 0..=255u8 {
        let code = ErrorResponse { code: n.into() };
        assert_eq!(ErrorResponse::from_failure(code.failure()).encode(), [n]);
    }
}
