use super::*;
use field::Uint8;

/// Test section A (u64 payload).
#[derive(Clone, Debug, PartialEq)]
struct SectA {
    value: u64,
}

impl Encode for SectA {
    fn size(&self) -> usize {
        Uint8::SIZE
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        Uint8::from(self.value).encode_to(out);
    }
}

impl<C: Copy> Decode<C> for SectA {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ());
        let value: Uint8 = r.read()?;
        Ok((
            SectA {
                value: value.uint(),
            },
            r.used(),
        ))
    }
}

impl ParamSection for SectA {
    const SECTION_NAME: &'static str = "test.sect_a";
}

#[derive(Clone, Debug, PartialEq)]
struct SectAView(SectA);

impl Encode for SectAView {
    fn size(&self) -> usize {
        self.0.size()
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        self.0.encode_to(out);
    }
}

impl<C: Copy> Decode<C> for SectAView {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let (value, used) = SectA::decode(buf, ())?;
        Ok((Self(value), used))
    }
}

impl ParamSection for SectAView {
    const SECTION_NAME: &'static str = SectA::SECTION_NAME;
}

/// Test section B (byte payload).
#[derive(Clone, Debug, PartialEq)]
struct SectB {
    blob: Vec<u8>,
}

impl Encode for SectB {
    fn size(&self) -> usize {
        Uint4::SIZE + self.blob.len()
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        Uint4::from(self.blob.len() as u32).encode_to(out);
        out.extend_from_slice(&self.blob);
    }
}

impl<C: Copy> Decode<C> for SectB {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ());
        let len: Uint4 = r.read()?;
        let blob = r.read_bytes(len.uint() as usize)?.to_vec();
        Ok((SectB { blob }, r.used()))
    }
}

impl ParamSection for SectB {
    const SECTION_NAME: &'static str = "test.sect_b";
}

/// Missing section errors with `missing_param_section` — never a
/// default (D12).
#[test]
fn missing_section_is_an_error() {
    let table = ParamTable::new();
    let e = table.get::<SectA>().unwrap_err();
    assert!(e.is(codes::MISSING_PARAM_SECTION), "got {:?}", e);
}

/// Duplicate put fails; put_replace overwrites; get decodes.
#[test]
fn put_dup_and_replace() {
    let mut table = ParamTable::new();
    table.put(SectA { value: 7 }).unwrap();
    let e = table.put(SectA { value: 8 }).unwrap_err();
    assert!(e.is(codes::ALREADY_REGISTERED));

    table.put_replace(SectA { value: 9 });
    assert_eq!(table.get::<SectA>().unwrap(), SectA { value: 9 });
}

/// Two different section structs coexist; encode_all/decode_all
/// roundtrips both through the name-tagged record format.
#[test]
fn encode_decode_all_roundtrip() {
    let mut table = ParamTable::new();
    table.put(SectA { value: 123 }).unwrap();
    table
        .put(SectB {
            blob: vec![1, 2, 3],
        })
        .unwrap();
    assert_eq!(
        table.section_names(),
        vec!["test.sect_a", "test.sect_b"],
        "names come out sorted"
    );

    let bytes = table.encode_all();
    let back = ParamTable::decode_all(&bytes).unwrap();
    assert_eq!(back.get::<SectA>().unwrap(), SectA { value: 123 });
    assert_eq!(
        back.get::<SectB>().unwrap(),
        SectB {
            blob: vec![1, 2, 3]
        }
    );
    assert_eq!(back.encode_all(), bytes, "re-encoding is byte-stable");
}

#[test]
fn shared_sections_are_isolated_by_table_and_reader_type() {
    let mut table = ParamTable::new();
    table.put(SectA { value: 7 }).unwrap();
    let encoded = table.encode_all();
    let mut other = ParamTable::decode_all(&encoded).unwrap();

    let original = table.get_shared::<SectA>().unwrap();
    let projection = table.get_shared::<SectAView>().unwrap();
    let roundtrip = other.get_shared::<SectA>().unwrap();
    assert_eq!(*original, SectA { value: 7 });
    assert_eq!(*projection, SectAView(SectA { value: 7 }));
    assert_eq!(*roundtrip, *original);
    assert!(!Arc::ptr_eq(&roundtrip, &original));

    other.put_replace(SectA { value: 9 });
    assert_eq!(*other.get_shared::<SectA>().unwrap(), SectA { value: 9 });
    assert!(Arc::ptr_eq(
        &original,
        &table.get_shared::<SectA>().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &projection,
        &table.get_shared::<SectAView>().unwrap(),
    ));
    assert_eq!(table.encode_all(), encoded);

    table.put_replace(SectA { value: 11 });
    assert_eq!(*original, SectA { value: 7 });
    assert_eq!(*table.get_shared::<SectA>().unwrap(), SectA { value: 11 });
    assert_eq!(
        *table.get_shared::<SectAView>().unwrap(),
        SectAView(SectA { value: 11 }),
    );
}

#[test]
fn shared_sections_preserve_missing_and_exact_decode_errors() {
    let mut table = ParamTable::new();
    let absent = table.get_shared::<SectA>().unwrap_err();
    assert_eq!(absent, table.get::<SectA>().unwrap_err());

    table.put(SectA { value: 7 }).unwrap();
    let mut bytes = table.encode_all();
    let size_offset = Uint4::SIZE + SectA::SECTION_NAME.len();
    bytes[size_offset..size_offset + Uint4::SIZE]
        .copy_from_slice(&((Uint8::SIZE + 1) as u32).to_be_bytes());
    bytes.push(0);
    let malformed = ParamTable::decode_all(&bytes).unwrap();
    let trailing = malformed.get_shared::<SectA>().unwrap_err();
    assert_eq!(trailing, malformed.get::<SectA>().unwrap_err());
    assert!(trailing.is(codes::INVALID_FORMAT));
}

/// Corrupt record streams fail cleanly.
#[test]
fn decode_all_rejects_garbage() {
    let mut good = ParamTable::new();
    good.put(SectA { value: 1 }).unwrap();
    let bytes = good.encode_all();
    assert!(ParamTable::decode_all(&bytes[..bytes.len() - 1]).is_err());
}
