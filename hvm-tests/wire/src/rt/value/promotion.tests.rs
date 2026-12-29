#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_operands_are_checked_before_any_promotion() {
        use Value::*;
        let (mut a, mut b, mut c, mut d) = (U8(1), U32(2), U16(3), Bool(false));
        let err = Value::cast_same_uint_width4(&mut a, &mut b, &mut c, &mut d).unwrap_err();
        assert_eq!(err.0, ItrErrCode::CastFail);
        assert!(matches!(
            (&a, &b, &c, &d),
            (U8(1), U32(2), U16(3), Bool(false))
        ));
        Value::cast_same_uint_width3(&mut a, &mut b, &mut c).unwrap();
        assert!(matches!((&a, &b, &c), (U32(1), U32(2), U32(3))));
        let mut d = U128(4);
        Value::cast_same_uint_width4(&mut a, &mut b, &mut c, &mut d).unwrap();
        assert!(matches!((a, b, c, d), (U128(1), U128(2), U128(3), U128(4))));
    }
}
