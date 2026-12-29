/// ```
/// extern crate hacash_field as field;
///
/// use field::{Decode, Encode, FieldCodec, FromJSON, ToJSON, Uint2};
///
/// #[derive(Clone, FieldCodec)]
/// struct Record {
///     count: Uint2,
/// }
///
/// let mut record = Record::default();
/// record.from_json(r#"{"count":42}"#, ()).unwrap();
/// assert_eq!(record.encode(), [0, 42]);
/// let (decoded, used) = Record::decode(&record.encode(), ()).unwrap();
/// assert_eq!(used, 2);
/// assert_eq!(decoded.to_json(), r#"{"count":42}"#);
/// ```
#[allow(dead_code)]
struct CodecExample;
