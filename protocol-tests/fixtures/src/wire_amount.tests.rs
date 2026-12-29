#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_decode;

    #[test]
    fn case_lengths_match_the_old_tests() {
        assert_eq!(hex_decode(WIRE_AMOUNT_CANONICAL_ZERO_HEX).len(), 2);
        assert_eq!(hex_decode(WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX).len(), 3);
        assert_eq!(hex_decode(WIRE_AMOUNT_SEMANTIC_ZERO_UNIT_ONLY_HEX).len(), 2);
        assert_eq!(
            hex_decode(WIRE_AMOUNT_SEMANTIC_ZERO_PADDED_MANTISSA_HEX).len(),
            3
        );
        assert_eq!(hex_decode(WIRE_AMOUNT_REJECT_LEADING_ZERO_HEX).len(), 4);
        assert_eq!(
            hex_decode(WIRE_AMOUNT_REJECT_MULTIBYTE_ALL_ZERO_HEX).len(),
            4
        );
        assert_eq!(hex_decode(WIRE_AMOUNT_REJECT_DIST_MIN_HEX).len(), 2);
    }

    #[test]
    fn declared_len_matches_consumed_lengths_locked_by_the_old_tests() {
        // Consumed lengths asserted at old amount.rs:1539, 1560 and 1567.
        assert_eq!(
            amount_wire_declared_len(WIRE_AMOUNT_CANONICAL_ZERO_HEX),
            Some(2)
        );
        assert_eq!(
            amount_wire_declared_len(WIRE_AMOUNT_SEMANTIC_ZERO_UNIT_ONLY_HEX),
            Some(2)
        );
        assert_eq!(
            amount_wire_declared_len(WIRE_AMOUNT_SEMANTIC_ZERO_PADDED_MANTISSA_HEX),
            Some(3)
        );
        assert_eq!(
            amount_wire_declared_len(WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX),
            Some(3)
        );
        assert_eq!(
            amount_wire_declared_len(WIRE_AMOUNT_REJECT_DIST_MIN_HEX),
            None
        );
        assert_eq!(amount_wire_declared_len("00"), None);
    }

    #[test]
    fn canonical_one_decodes_to_unit_248_dist_1() {
        let bytes = hex_decode(WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX);
        assert_eq!(bytes[0], 248);
        assert_eq!(bytes[1], 1);
        assert_eq!(&bytes[2..], &[1]);
    }
}
