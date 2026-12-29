//! Compare collection parsing, duplicate keys and nesting limits.

use super::*;

#[test]
fn split_object_agrees() {
    for s in [
        // Both accept: nesting/escaped values/duplicate keys/unicode keys/numbers and booleans
        "{}",
        "{ }",
        "{\"a\":1}",
        "{\"a\":1,\"b\":2}",
        "{ \"a\" : 1 , \"b\" : 2 }",
        "{\"a\":1,\"a\":2}",
        "{\"a\":{\"x\":1},\"b\":[1,2]}",
        "{\"a\":\"x,y\",\"b\":\"z\\\"w\"}",
        "{\"a\":\"{x}\",\"b\":1}",
        "{\"a\":\"\"}",
        "{\"a\":[1,{\"b\":2}]}",
        "{\"αβ\":1}",
        "{\"\":1}",
        "{\"a\":-1}",
        "{\"a\":-0}",
        "{\"a\":0}",
        "{\"a\":null}",
        "{\"a\":1.5e10}",
        "{\"a\":1E5}",
        "{\"a\":0.5e-2}",
        "{\"a\":true}",
        "{\"a\":\"\\u4e2d\"}",
        "{\"a\":\"\\uD83D\\uDE00\"}",
        "{\"a\":\"0x12\",\"b\":\"b64:AA==\"}",
        "{\"a\":[]}",
        "{\"a\":[1,2,3]}",
        "{ \"a\" : { \"b\" : [ 1 , 2 ] } }",
        "{\"a\":  \"x\"  }",
        // Both reject: missing brackets/wrong brackets/trailing garbage
        "{",
        "{\"a\":1",
        "[1,2]",
        "{\"a\":1} trailing",
        "{ } x",
        "{\"a\":1}{",
        // Strict-equivalence cases (previously tolerated): escaped/unquoted keys,
        // trailing commas, empty items, bad/duplicated colons, empty values, invalid numbers, missing commas
        "{\"\\u0061\":1}",
        "{\"a\\\\b\":1}",
        "{a:1}",
        "{\"a\":1,}",
        "{\"a\":1,,}",
        "{\"a\":1,,\"b\":2}",
        "{\"a\":1,\"b\":2,}",
        "{\"a\":}",
        "{\"a\" 1}",
        "{\"a\"::1}",
        "{\"a\"::1,\"b\":2}",
        "{\"a\":01}",
        "{\"a\":-01}",
        "{\"a\":1.}",
        "{\"a\":.5}",
        "{\"a\":+1}",
        "{\"a\":1e}",
        "{\"a\":1e+}",
        "{\"a\":1 2}",
        "{\"a\":1 \"b\":2}",
        "{\"a\":tru}",
        "{\"a\":True}",
        "{\"a\":NaN}",
        "{\"a\":Infinity}",
        "{\"a\":\"1\" \"2\"}",
        "{\"a\":[1,2]}",
        "{\"a\":[1,2}",
        "{\"a\":{\"b\":1}}",
        "{\"a\":{\"b\":1}",
        // Nested-content cases: the raw-value path allows escaped keys inside
        // nested structures, while root map keys stay unescaped-only.
        "{\"a\":{\"\\u0061\":1}}",
        "{\"a\":{\"a\\\\b\":1}}",
        "{\"a\":{\"b\":[1,2]}}",
        "{\"a\":{\"b\":1 2}}",
        "{\"a\":[1,,2]}",
        "{\"a\":{\"b\":01}}",
        "{\"a\":{\"b\":tru}}",
        "{\"a\":[1,]}",
        "{\"a\":{\"b\" 1}}",
        "{\"a\":{b:1}}",
        "{\"a\":[truex]}",
        "{\"a\":\"abc}",
        "{\"a\":{\"b\":\"abc}",
        "{\"a\":[1 2]}",
        "{\"a\":{\"b\":1}{\"c\":2}}",
        "{\"a\":{\"b\":1,\"c\":2,\"d\":}}",
    ] {
        compare(
            "split_object",
            s,
            handwritten_engine::split_object(s),
            serde_engine::split_object(s),
        );
    }
}

#[test]
fn split_array_agrees() {
    for s in [
        // Both accept: mixed types/nesting/escaped strings
        "[]",
        "[1]",
        "[1,2,3]",
        "[\"a\",\"b\"]",
        "[1,\"a\",[2,{\"x\":3}]]",
        "[{}]",
        "[ ]",
        "[1, 2]",
        "[true,false,null]",
        "[1.5]",
        "[\"0x12\",\"b64:AA==\"]",
        "[\"\\u4e2d\"]",
        "[\"\\uD83D\\uDE00\"]",
        "[1,2,3] ",
        // Both reject: missing brackets/wrong brackets/trailing garbage
        "[",
        "[1,2",
        "{\"a\":1}",
        "[]x",
        // Strict-equivalence cases (previously tolerated): trailing commas,
        // empty items, missing commas, invalid numbers, unterminated strings
        "[1,]",
        "[1,,2]",
        "[1 2]",
        "[\"a\" \"b\"]",
        "[01]",
        "[1.]",
        "[+1]",
        "[tru]",
        "[\"abc]",
        "[1,2]x",
        "[[]",
        // Nested-content cases (see split_object): escaped keys inside
        // nested objects are allowed on the raw-value path.
        "[{\"\\u0061\":1}]",
        "[{\"b\":1 2}]",
        "[[1,,2]]",
        "[{\"a\":1},]",
        "[{\"b\":\"abc}",
    ] {
        compare(
            "split_array",
            s,
            handwritten_engine::split_array(s),
            serde_engine::split_array(s),
        );
    }
}

/// Nesting depth: the handwritten engine caps recursion at `MAX_DEPTH` (DoS guard),
/// the one intentional divergence — serde's raw-value oracle has no recursion limit.
#[test]
fn recursion_depth_boundary_agrees() {
    for n in [100usize, 126, 127, 128, 129] {
        let arr = format!("{}1{}", "[".repeat(n), "]".repeat(n));
        assert!(
            handwritten_engine::split_array(&arr).is_ok(),
            "handwritten must accept {n}-deep arrays (below MAX_DEPTH)"
        );
        let obj = format!("{}1{}", "{\"a\":".repeat(n), "}".repeat(n));
        assert!(
            handwritten_engine::split_object(&obj).is_ok(),
            "handwritten must accept {n}-deep objects (below MAX_DEPTH)"
        );
    }
    // At and beyond the cap the handwritten engine rejects (DoS guard);
    // serde's raw-value oracle still accepts (documented divergence).
    for n in [130usize, 200] {
        let arr = format!("{}1{}", "[".repeat(n), "]".repeat(n));
        assert!(handwritten_engine::split_array(&arr).is_err());
        assert!(serde_engine::split_array(&arr).is_ok());
        let obj = format!("{}1{}", "{\"a\":".repeat(n), "}".repeat(n));
        assert!(handwritten_engine::split_object(&obj).is_err());
        assert!(serde_engine::split_object(&obj).is_ok());
    }
}
#[test]
fn object_entries_reject_duplicate_keys_without_filtering_dynamic_fields() {
    let entries = super::json_object_entries(r#"{"kind":1,"amount":2}"#).unwrap();
    assert_eq!(entries, vec![("kind", "1"), ("amount", "2")]);
    assert!(super::json_object_entries(r#"{"kind":1,"kind":2}"#).is_err());
}

#[test]
fn object_pairs_prefix_context_and_reject_unknown_sets_code() {
    let pairs = super::json_object_pairs(r#"{"kind":1,"amount":2}"#, "request").unwrap();
    assert_eq!(pairs, vec![("kind", "1"), ("amount", "2")]);

    let dup = super::json_object_pairs(r#"{"kind":1,"kind":2}"#, "request").unwrap_err();
    assert_eq!(dup.msg, "request field kind is duplicated");

    let not_obj = super::json_object_pairs("[]", "request").unwrap_err();
    assert!(
        not_obj.msg.starts_with("request is not a JSON object:"),
        "{}",
        not_obj.msg
    );

    super::json_reject_unknown(&pairs, &["kind", "amount"], "request").unwrap();
    let unknown = super::json_reject_unknown(&pairs, &["kind"], "request").unwrap_err();
    assert_eq!(unknown.msg, "request field amount is unknown");
}

#[test]
fn structural_errors_precede_member_errors_and_external_callbacks() {
    for (s, expected) in [
        (r#"{"k":01,"v":2,}"#, "json has a trailing comma"),
        (r#"{"k":[01,2,]}"#, "json has a trailing comma"),
        (r#"{"k":1,"v":[01,2]}"#, "json number has leading zeros"),
        (r#"{"k":1,"v":2,,}"#, "json has an empty item"),
    ] {
        let mut visits = 0;
        let error = json_object_fields(s, &["k", "v"], &mut |_, _| {
            visits += 1;
            Ok(())
        })
        .unwrap_err();
        assert_eq!(visits, 0);
        assert_eq!(error.msg, expected);
        assert_eq!(error, sys::Error::fault(expected));
    }
}

#[test]
fn object_policies_preserve_error_order_and_raw_values() {
    let text = r#"{"k":"中","k":{"a":[1, 2]}}"#;
    assert_eq!(
        json_split_object(text).unwrap(),
        [("k", r#""中""#), ("k", r#"{"a":[1, 2]}"#)]
    );
    let mut visited = Vec::new();
    let e = json_object_fields(text, &["k"], &mut |_, v| {
        visited.push(v);
        Ok(())
    })
    .unwrap_err();
    assert_eq!(visited, [r#""中""#]);
    assert_eq!(e, sys::Error::fault("JSON field k is duplicated"));
    let e = json_object_fields(text, &[], &mut |_, _| panic!("unexpected field")).unwrap_err();
    assert_eq!(e, sys::Error::fault("JSON field k is unknown"));
    let e =
        json_object_fields(text, &["k"], &mut |_, _| Err(sys::Error::fault("first"))).unwrap_err();
    assert_eq!(e, sys::Error::fault("first"));
}
