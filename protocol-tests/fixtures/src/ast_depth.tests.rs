#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_decode;

    #[test]
    fn templates_match_the_old_test_bytes() {
        // old ast.rs:600 and 602, including the big-endian kind prefix 00 19.
        assert_eq!(hex_decode(AST_SELECT_EMPTY_WIRE_HEX), vec![0, 25, 0, 0, 0]);
        assert_eq!(
            hex_decode(AST_SELECT_ONE_CHILD_PREFIX_HEX),
            vec![0, 25, 1, 1, 1]
        );
        assert_eq!(hex_decode(AST_SELECT_KIND_PREFIX_HEX), vec![0, 25]);
    }

    #[test]
    fn nested_wire_grows_five_bytes_per_level() {
        assert_eq!(hex_decode(&nested_select_wire_hex(1)).len(), 5);
        assert_eq!(hex_decode(&nested_select_wire_hex(64)).len(), 5 * 64);
        assert_eq!(hex_decode(&nested_select_wire_hex(65)).len(), 5 * 65);
        assert!(nested_select_wire_hex(65).starts_with(AST_SELECT_ONE_CHILD_PREFIX_HEX));
        assert!(nested_select_wire_hex(65).ends_with(AST_SELECT_EMPTY_WIRE_HEX));
    }

    #[test]
    fn nested_json_nests_the_documented_way() {
        assert_eq!(nested_select_json(1), AST_SELECT_EMPTY_JSON);
        assert_eq!(
            nested_select_json(2),
            format!(
                "{}{}{}",
                AST_SELECT_ONE_CHILD_JSON_PREFIX,
                AST_SELECT_EMPTY_JSON,
                AST_SELECT_ONE_CHILD_JSON_SUFFIX
            )
        );
        // Two brackets per level: depth 64 costs 128 brackets, exactly the
        // old JSON engine cap (old field/src/json.rs:369, old ast.rs:635-638).
        assert_eq!(nested_select_json(64).matches('{').count(), 64);
    }
}
