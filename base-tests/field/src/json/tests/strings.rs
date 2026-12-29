//! Check string escapes and binary representations against serde_json.

use super::*;

#[test]
fn quoted_decoded_agrees() {
    for s in [
        // Both accept: plain text/unicode/all escapes/surrogate pairs/edge whitespace
        "\"hello\"",
        "\"\"",
        "\"a b\"",
        "\"αβ\"",
        "\"a\\\"b\"",
        "\"a\\\\b\"",
        "\"\\\\u1234\"",
        "\"\\/\"",
        "\"\\b\\f\\n\\r\\t\"",
        "\"\\u4e2d\\u6587\"",
        "\"\\uD83D\\uDE00\"",
        "\"\\uD800\\uDC00\"",
        "\"\\u0000\"",
        "\"\\u000A\"",
        "\"\\u007f\"",
        "  \"a\"  ",
        "\"a\" ",
        // Both reject: lone surrogates/truncated escapes/invalid escapes/unclosed/bare values/control characters
        "\"\\uD800\"",
        "\"\\uDC00\"",
        "\"\\uD800x\"",
        "\"\\u12\"",
        "\"\\uZZZZ\"",
        "\"a\\qb\"",
        "\"abc",
        "abc",
        "\"a\"x",
        "'a'",
        "\"",
        "\"\\",
        "\"a\tb\"",
        "\"a\nb\"",
        // Strict-equivalence cases (previously tolerated by handwritten):
        // extra quotes before/after the value, quote before end of input
        "\"\"\"\"",
        "\"a\" \"b\"",
        "\"a\"\"",
        "\"\"a\"",
        "\"a\\\"\"",
        "\"a\"\n",
    ] {
        compare(
            "quoted_decoded",
            s,
            super::json_expect_quoted_decoded(s),
            serde_engine::quoted_decoded(s),
        );
    }
}

#[test]
fn binary_decoding_preserves_whitespace_escapes_and_hex_errors() {
    assert_eq!(
        json_decode_binary(r#""  中文  ""#).unwrap(),
        "  中文  ".as_bytes()
    );
    assert_eq!(json_decode_binary(r#""  0Xff  ""#).unwrap(), [255]);
    assert_eq!(json_decode_binary(r#""\u0030x41""#).unwrap(), b"A");
    assert_eq!(json_decode_binary(r#""b64:\u0051Q==""#).unwrap(), b"A");
    for text in ["0", "ABx1", "01é3"] {
        let error = json_decode_binary(&format!(r#""0x{text}""#)).unwrap_err();
        let expected = hex::decode(text).unwrap_err();
        assert_eq!(
            error,
            sys::errc(sys::codes::INVALID_FORMAT, expected.to_string())
        );
    }
}

/// Dynamic binary formats (`0x..`/`b64:..`), unit-qualified amounts, mixed case:
/// both engines decode the same string; `json_decode_binary` yields the same bytes.
#[test]
fn dynamic_formats_agree() {
    for s in [
        // hex / base64 binary formats (lower/upper prefixes, mixed case)
        "\"0x12\"",
        "\"0X12\"",
        "\"0xdeadBEEF00\"",
        "\"0x\"",
        "\"b64:AA==\"",
        "\"B64:AA==\"",
        "\"b64:SGVsbG8sIFdvcmxkIQ==\"",
        "\"b64:\"",
        // unit-qualified amount strings (format layer parses the unit part)
        "\"1.5HAC\"",
        "\"1000SAT\"",
        "\"2.34\"",
        // plain text (no recognized prefix stays raw bytes)
        "\"plain text\"",
        // nested dynamic formats survive structure scanning
        "{\"a\":\"0x12\",\"b\":\"b64:AA==\",\"c\":\"1.5HAC\"}",
        "[\"0xdeadBEEF00\",\"b64:SGVsbG8=\",\"0X00\"]",
    ] {
        compare(
            "quoted_decoded (dynamic formats)",
            s,
            super::super::strings::quoted_decoded(s),
            serde_engine::quoted_decoded(s),
        );
    }
    // The format layer is engine-agnostic, but pin the contract end to
    // end: identical bytes from both engines' decoded strings.
    for s in [
        "\"0xdeadBEEF00\"",
        "\"0X12\"",
        "\"b64:SGVsbG8sIFdvcmxkIQ==\"",
        "\"B64:AA==\"",
        "\"plain text\"",
        "\"1.5HAC\"",
    ] {
        let hand = super::super::strings::quoted_decoded(s).unwrap();
        let serde = serde_engine::quoted_decoded(s).unwrap();
        let hand_bytes = super::json_decode_binary(&format!("\"{hand}\"")).unwrap();
        let serde_bytes = super::json_decode_binary(&format!("\"{serde}\"")).unwrap();
        assert_eq!(hand_bytes, serde_bytes, "format layer diverged on {s:?}");
    }
}

/// The shared string escaper must match serde_json's output exactly
/// (replaces the former `serde_json::to_string` uses in API and VM layers).
#[test]
fn json_escape_matches_serde() {
    for s in [
        "",
        "plain",
        "a\"b",
        "a\\b",
        "tab\there",
        "newline\nhere",
        "cr\rhere",
        "back\u{8}space",
        "form\u{C}feed",
        "\u{01}control",
        "αβ emoji 😀",
        "mix \"\\\t\n\r\u{1F}\u{7f}end",
    ] {
        assert_eq!(
            super::json_escape(s),
            serde_json::to_string(s).unwrap(),
            "json_escape diverged on {s:?}"
        );
        let mut quoted = String::from("\"");
        quoted.push_str(&super::json_escape_raw(s));
        quoted.push('"');
        assert_eq!(quoted, super::json_escape(s));
        // And it round-trips through the engine's own decoder.
        assert_eq!(
            super::json_expect_quoted_decoded(&super::json_escape(s)).unwrap(),
            s
        );
    }
}
