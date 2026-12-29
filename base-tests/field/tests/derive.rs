//! Exercise the generated implementations through the public crate aliases.
extern crate hacash_field as field;

use field::{BytesW1, Decode, Encode, FieldCodec, FromJSON, ToJSON, Uint1, Uint2};

#[derive(Clone, Debug, PartialEq, Eq, FieldCodec)]
#[field_codec(optional data when has_data, check = Record::checked)]
struct Record {
    kind: Uint1,
    data: BytesW1,
    count: Uint2,
}

impl Record {
    fn has_data(&self) -> bool {
        self.kind.uint() != 0
    }

    fn checked(self) -> sys::Ret<Self> {
        if self.count.uint() == 0 {
            return Err(sys::Error::fault("zero count"));
        }
        Ok(self)
    }
}

#[test]
fn field_order_and_omitted_values_survive_updates() {
    let mut value = Record::default();
    value
        .from_json(r#"{"count":42,"data":"0xff","kind":1}"#, ())
        .unwrap();
    assert_eq!(value.to_json(), r#"{"kind":1,"data":"0xff","count":42}"#);
    value.from_json(r#"{"count":7,"kind":0}"#, ()).unwrap();
    assert_eq!(value.to_json(), r#"{"kind":0,"count":7}"#);
    assert_eq!(value.data.as_ref(), &[0xff]);

    // JSON optionality does not affect the binary field order.
    let bytes = [0, 1, 0xff, 0, 7];
    assert_eq!(value.encode(), bytes);
    assert_eq!(Record::decode(&bytes, ()).unwrap(), (value, bytes.len()));
}

#[test]
fn failed_updates_preserve_the_previous_record() {
    let mut value = Record::default();
    value
        .from_json(r#"{"kind":1,"data":"0xab","count":7}"#, ())
        .unwrap();
    let before = value.clone();
    for (json, expected) in [
        (r#"{}"#, "Record JSON missing field kind"),
        (r#"{"kind":0}"#, "Record JSON missing field count"),
        (r#"{"kind":0,"kind":1}"#, "JSON field kind is duplicated"),
        (r#"{"kind":0,"other":1}"#, "JSON field other is unknown"),
        (r#"{"data":"0x02","kind":0,"count":0}"#, "zero count"),
    ] {
        assert_eq!(
            value.from_json(json, ()).unwrap_err(),
            sys::Error::fault(expected)
        );
        assert_eq!(value, before);
    }
    let e = value
        .from_json(r#"{"kind":0,"count":65536}"#, ())
        .unwrap_err();
    assert!(e.is(sys::codes::INVALID_FORMAT));
    assert_eq!(value, before);
}

#[test]
fn derive_and_lists_forward_a_borrowed_context() {
    struct Limit(u8);

    #[derive(Clone, Default)]
    struct Bounded(Uint1);
    impl Encode for Bounded {
        fn size(&self) -> usize {
            1
        }
        fn encode_to(&self, out: &mut Vec<u8>) {
            self.0.encode_to(out)
        }
    }
    impl Decode<&Limit> for Bounded {
        fn validate(&self, limit: &Limit) -> sys::Ret<()> {
            if self.0.uint() > limit.0 {
                return Err(sys::err("over limit"));
            }
            Ok(())
        }
        fn decode(buf: &[u8], limit: &Limit) -> sys::Ret<(Self, usize)> {
            let (n, used) = Uint1::decode(buf, ())?;
            let v = Self(n);
            v.validate(limit)?;
            Ok((v, used))
        }
    }
    impl ToJSON for Bounded {
        fn to_json_fmt(&self, fmt: &field::JSONFormater) -> String {
            self.0.to_json_fmt(fmt)
        }
    }
    impl FromJSON<&Limit> for Bounded {
        fn from_json(&mut self, json: &str, limit: &Limit) -> sys::Ret<()> {
            self.0.from_json(json, ())?;
            self.validate(limit)
        }
    }
    #[derive(Clone, FieldCodec)]
    #[field_codec(schema = false)]
    struct Batch {
        values: field::ListW1<Bounded>,
    }

    let (batch, _) = Batch::decode(&[1, 7], &Limit(7)).unwrap();
    assert!(Batch::decode(&[1, 7], &Limit(6)).is_err());
    assert!(batch.validate(&Limit(6)).is_err());
    let mut next = Batch::default();
    assert!(next.from_json(&batch.to_json(), &Limit(6)).is_err());
    next.from_json(&batch.to_json(), &Limit(7)).unwrap();
    assert_eq!(next.encode(), batch.encode());
}
