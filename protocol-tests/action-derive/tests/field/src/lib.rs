//! Mock `field` for the action-derive integration tests. Mirrors the pinned
//! API surface the real (c1-ported) field crate provides: the old-trait
//! `Encode`/`Decode` pair with consumed-length `Decode`, the `Reader` cursor,
//! `ToJSON`/`FromJSON` with `JSONFormater`, the `Json` writer the generated
//! `to_json` targets, and the JSON engine entry points the macros emit
//! (`json_object_entries`, `json_split_array`, `json_expect_uint_text`).
//!
//! Simplified against the real crate where the macros cannot see it: the
//! engine validates structure and duplicates but not full JSON number
//! grammar, and the type set is limited to what the mock actions use.

mod codec;
mod json;
mod types;

pub use codec::{AddressPolicy, Cursor, Decode, DecodeContext, Encode, FromJSON, Reader, ToJSON};
pub use json::{
    json_expect_quoted_decoded, json_expect_uint_text, json_object_entries, json_split_array,
    JSONBinaryFormat, JSONFormater, Json,
};
pub use types::{ActionSchema, AddrOrPtr, Address, Amount, Hash, Uint1, Uint2};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uint_roundtrips() {
        let u = Uint2(0x0102);
        let bytes = u.encode();
        assert_eq!(bytes, vec![1, 2]);
        let (back, used) = Uint2::decode(&bytes, ()).unwrap();
        assert_eq!(back, u);
        assert_eq!(used, 2);
    }

    #[test]
    fn object_entries_reject_duplicates_and_keep_order() {
        let pairs = json_object_entries(r#"{"a":1,"b":2}"#).unwrap();
        assert_eq!(pairs, vec![("a", "1"), ("b", "2")]);
        assert!(json_object_entries(r#"{"a":1,"a":2}"#).is_err());
        assert!(json_object_entries(r#"{"a":1,}"#).is_err());
    }

    #[test]
    fn array_split_is_quote_aware() {
        let items = json_split_array(r#"[{"k":1},[2,3],"a,b"]"#).unwrap();
        assert_eq!(items, vec![r#"{"k":1}"#, "[2,3]", "\"a,b\""]);
    }

    #[test]
    fn uint_text_lax_forms() {
        assert_eq!(json_expect_uint_text("12").unwrap(), "12");
        assert_eq!(json_expect_uint_text("\"12\"").unwrap(), "12");
        assert_eq!(json_expect_uint_text("\"012\"").unwrap(), "012");
        assert!(json_expect_uint_text("012").is_err());
        assert!(json_expect_uint_text("-1").is_err());
    }
}
