use super::*;

fn expand(src: &str) -> String {
    let input: DeriveInput = syn::parse_str(src).expect("parse struct");
    expand_field_codec(input, true)
        .expect("expand FieldCodec")
        .to_string()
}

#[test]
fn full_derive_emits_codec_json_default_and_schema() {
    let out = expand("#[derive(FieldCodec)] struct Record { key: Key, value: Value }");
    assert!(out.contains("impl :: field :: Encode for Record"), "{out}");
    assert!(
        out.contains(":: field :: Decode < __FieldContext > for Record"),
        "{out}"
    );
    assert!(out.contains("impl Default for Record"), "{out}");
    assert!(out.contains("impl :: field :: ToJSON for Record"), "{out}");
    assert!(
        out.contains(":: field :: FromJSON < __FieldContext > for Record"),
        "{out}"
    );
    assert!(out.contains("FieldWire :: Struct"), "{out}");
    assert!(
        out.contains("impl :: field :: StructSchemaProvider for Record"),
        "{out}"
    );
    assert!(
        out.contains("impl :: field :: WireElementName for Record"),
        "{out}"
    );
    assert!(out.contains("reader . used ()"), "{out}");
}

#[test]
fn json_only_skips_codec_and_default() {
    let out =
        expand("#[derive(FieldCodec)] #[field_codec(json_only)] struct Balance { total: Amount }");
    assert!(
        !out.contains("impl :: field :: Encode for Balance"),
        "{out}"
    );
    assert!(!out.contains("impl Default for Balance"), "{out}");
    assert!(out.contains("impl :: field :: ToJSON for Balance"), "{out}");
    assert!(out.contains("StructSchemaProvider"), "{out}");
}

#[test]
fn json_only_can_skip_schema() {
    let out = expand(
        "#[derive(FieldCodec)] #[field_codec(json_only, schema = false, check = AssetAmt::checked)] \
         struct AssetAmt { serial: Fold64, amount: Fold64 }",
    );
    assert!(!out.contains("StructSchemaProvider"), "{out}");
    assert!(!out.contains("FieldWireShape"), "{out}");
    assert!(out.contains("AssetAmt :: checked"), "{out}");
}

#[test]
fn optional_emits_the_condition_and_schema_flag() {
    let out = expand(
        "#[derive(FieldCodec)] #[field_codec(json_only, optional custom_message when has_custom_message)] \
         struct HacdMintData { diamond: DiamondName, custom_message: Hash }",
    );
    assert!(out.contains("has_custom_message"), "{out}");
    assert!(out.contains("FieldSchema :: optional"), "{out}");
}

#[test]
fn field_wire_override_is_emitted() {
    let out = expand(
        "#[derive(FieldCodec)] struct Sign { \
         #[field_codec(wire = Fixed(33))] publickey: Pk, \
         signature: Sig }",
    );
    assert!(out.contains("FieldWire :: Fixed (33)"), "{out}");
}
