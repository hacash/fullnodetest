#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_faces_match_colon_form() {
        use field::Encode;
        let a = parse_amount_lit("1hac").unwrap();
        let b = parse_amount_lit("1:248").unwrap();
        assert_eq!(a.encode(), b.encode());
        let c = parse_amount_lit("1h248").unwrap();
        assert_eq!(a.encode(), c.encode());
        let z = parse_amount_lit("1zhu").unwrap();
        let z2 = parse_amount_lit("1:240").unwrap();
        assert_eq!(z.encode(), z2.encode());
    }

    #[test]
    fn mei_decimal_still_works() {
        assert!(parse_amount_lit("1.5").is_ok());
        assert!(parse_amount_lit("1").is_ok());
    }

    #[test]
    fn junk_is_directed() {
        let err = parse_amount_lit("nope").unwrap_err();
        assert!(err.contains("amount"), "{err}");
    }
}
