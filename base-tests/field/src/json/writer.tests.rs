#[cfg(test)]
mod json_writer_tests {
    use super::*;
    use crate::{JSONBinaryFormat, Uint2};

    #[test]
    fn fields_are_comma_separated_and_object_closes_once() {
        let mut out = Json::new();
        out.field("kind", &Uint2::from(1));
        out.field("item", &Uint2::from(244));
        out.finish();
        out.finish(); // idempotent
        assert_eq!(out.to_string(), "{\"kind\":1,\"item\":244}");
    }

    #[test]
    fn empty_object_and_raw_and_nested_fields() {
        let mut out = Json::new();
        out.finish();
        assert_eq!(out.to_string(), "{}");

        let mut out = Json::new();
        out.field("kind", &Uint2::from(9));
        out.raw_field("items", "[1,\"a\"]");
        out.object_field("inner", |child| {
            child.field("value", &Uint2::from(23));
        });
        out.finish();
        assert_eq!(
            out.to_string(),
            "{\"kind\":9,\"items\":[1,\"a\"],\"inner\":{\"value\":23}}"
        );
    }

    #[test]
    fn formater_flows_into_field_values() {
        let fmt = JSONFormater {
            binary: JSONBinaryFormat::Base64,
            unit: "zhu".to_owned(),
            ..Default::default()
        };
        let mut out = Json::with_formater(fmt);
        out.field("blob", &crate::BytesW1::from(vec![0u8, 255, 0x40]).unwrap());
        out.finish();
        assert_eq!(out.to_string(), "{\"blob\":\"b64:AP9A\"}");
    }

    #[test]
    fn into_string_finishes_and_keys_are_escaped() {
        let mut out = Json::new();
        out.field("kind", &Uint2::from(3));
        out.finish();
        assert_eq!(out.into_string(), "{\"kind\":3}");

        let mut out = Json::new();
        out.raw_field("a\nb", "1");
        out.finish();
        assert_eq!(out.to_string(), "{\"a\\nb\":1}");
    }
}
