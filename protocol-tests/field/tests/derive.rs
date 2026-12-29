//! Both public derives in one consumer. Each entry keeps its own default.
use field::{
    Decode, Encode, FieldCodec, FieldWire, FieldWireShape, FromJSON, StructSchemaProvider, ToJSON,
    Uint2, WireElementName,
};

#[derive(Clone, hacash_field::FieldCodec)]
struct Basic {
    amount: Uint2,
}

// A handwritten layout would conflict with an accidentally generated one.
impl FieldWireShape for Basic {
    const WIRE: FieldWire = FieldWire::U2;
}

#[derive(Clone, FieldCodec)]
#[field_codec(optional amount when present)]
struct Record {
    amount: Uint2,
}

impl Record {
    fn present(&self) -> bool {
        self.amount.uint() > 0
    }
}

#[derive(Clone, Default, FieldCodec)]
#[field_codec(json_only, schema = false)]
struct Manual {
    amount: Uint2,
}

impl Encode for Manual {
    fn size(&self) -> usize {
        2
    }
    fn encode_to(&self, buf: &mut Vec<u8>) {
        self.amount.encode_to(buf);
    }
}

#[derive(Clone, hacash_field::FieldCodec)]
#[field_codec(schema = true)]
struct Explicit {
    amount: Uint2,
}

#[test]
fn codec_defaults_and_explicit_options_are_independent() {
    let (basic, used) = Basic::decode(&[0, 42], ()).unwrap();
    assert_eq!(used, 2);
    assert_eq!(basic.to_json(), r#"{"amount":42}"#);
    let mut record = Record::default();
    assert_eq!(record.to_json(), "{}");
    record.from_json(&basic.to_json(), ()).unwrap();
    assert_eq!(record.encode(), basic.encode());
    assert_eq!(Record::WIRE, FieldWire::Struct("Record"));
    assert_eq!(Record::NAME, "Record");
    assert!(Record::STRUCT_SCHEMA.fields[0].optional);
    assert_eq!(Explicit::STRUCT_SCHEMA.fields[0].wire, FieldWire::U2);
    let mut manual = Manual::default();
    manual.from_json(&basic.to_json(), ()).unwrap();
    assert_eq!(manual.encode(), [0, 42]);
}
