#[cfg(test)]
mod posjson_tests {
    use super::*;

    #[test]
    fn parses_scalars_objects_arrays_with_lines() {
        let n = parse("{\n  \"a\": 1,\n  \"b\": [true, null, \"x\"]\n}").unwrap();
        let obj = n.as_obj().unwrap();
        assert_eq!(n.line, 1);
        let a = Entry::find(obj, "a").unwrap();
        assert_eq!(a.key_line, 2);
        assert_eq!(a.val.as_u64(), Some(1));
        assert_eq!(a.val.line, 2);
        let b = Entry::find(obj, "b").unwrap();
        assert_eq!(b.key_line, 3);
        let arr = b.val.as_arr().unwrap();
        assert_eq!(arr[0].as_bool(), Some(true));
        assert!(matches!(arr[1].value, PValue::Null));
        assert_eq!(arr[2].as_str(), Some("x"));
    }

    #[test]
    fn line_numbers_count_values_on_later_lines() {
        let n = parse("{\n  \"a\": {\n    \"b\": 7\n  }\n}").unwrap();
        let a = Entry::find(n.as_obj().unwrap(), "a").unwrap();
        let b = Entry::find(a.val.as_obj().unwrap(), "b").unwrap();
        assert_eq!(b.key_line, 3);
        assert_eq!(b.val.line, 3);
        assert_eq!(b.val.as_u64(), Some(7));
    }

    #[test]
    fn numbers_keep_u64_semantics() {
        let n = parse("[0, 42, -1, 1.5, 1e3, 18446744073709551615, 18446744073709551616]").unwrap();
        let arr = n.as_arr().unwrap();
        assert_eq!(arr[0].as_u64(), Some(0));
        assert_eq!(arr[1].as_u64(), Some(42));
        assert_eq!(arr[2].as_u64(), None, "negative is not a u64");
        assert_eq!(arr[3].as_u64(), None, "float is not a u64");
        assert_eq!(arr[4].as_u64(), None, "exponent is not a u64");
        assert_eq!(arr[5].as_u64(), Some(u64::MAX));
        assert_eq!(arr[6].as_u64(), None, "beyond u64::MAX");
    }

    #[test]
    fn duplicate_keys_and_syntax_errors_carry_lines() {
        let err = parse("{\n  \"a\": 1,\n  \"a\": 2\n}").unwrap_err();
        assert!(err.starts_with("line 3:"), "{err}");
        assert!(err.contains("duplicate object key 'a'"), "{err}");
        let err = parse("{\n  \"a\": }\n}").unwrap_err();
        assert!(err.starts_with("line 2:"), "{err}");
        let err = parse("{\"a\": 1} trailing").unwrap_err();
        assert!(err.contains("trailing"), "{err}");
    }

    #[test]
    fn string_escapes_roundtrip() {
        let n = parse(r#""a\"b\\c\/d\n\tA😀""#).unwrap();
        assert_eq!(n.as_str(), Some("a\"b\\c/d\n\tA😀"));
        let err = parse(r#""\q""#).unwrap_err();
        assert!(err.contains("unknown escape"), "{err}");
        let err = parse(r#""abc"#).unwrap_err();
        assert!(err.contains("unterminated"), "{err}");
    }

    /// Regression: the integer branch of `parse_number` stopped after a
    /// leading `0` without checking what follows, so `"01"` parsed as `1` —
    /// more permissive than `serde_json`, which rejects leading zeros. A
    /// mistyped `"height": 00100` in state.json now errors like every other
    /// syntax slip in this parser instead of silently taking a value.
    #[test]
    fn leading_zero_integer_parts_are_rejected_like_serde_json() {
        for bad in ["01", "00", "-01", "-00", r#"{"height": 00100}"#] {
            let err = parse(bad).unwrap_err();
            assert!(err.contains("invalid number"), "{bad}: {err}");
        }
        // The legal zero forms keep parsing exactly as before.
        let n = parse("[0, 0.5, 0e1, 10]").unwrap();
        let arr = n.as_arr().unwrap();
        assert_eq!(arr[0].as_u64(), Some(0));
        assert!(matches!(arr[1].value, PValue::Num(Num::Other)));
        assert!(matches!(arr[2].value, PValue::Num(Num::Other)));
        assert_eq!(arr[3].as_u64(), Some(10));
    }
}
