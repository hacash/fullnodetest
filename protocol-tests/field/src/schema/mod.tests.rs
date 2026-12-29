#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_wire_tags_use_bit_width() {
        assert_eq!(FieldWire::U8.js_wire_tag(), "u8");
        assert_eq!(FieldWire::U2.js_wire_tag(), "u16");
        assert_eq!(FieldWire::U4.js_wire_tag(), "u32");
        assert_eq!(FieldWire::U5.js_wire_tag(), "u40");
        assert_eq!(FieldWire::Bool.js_wire_tag(), "bool");
        assert_eq!(FieldWire::U8.js_handler(), Some("raw_u8"));
        assert_eq!(FieldWire::Bool.js_handler(), Some("bool"));
        // There is no `u1` tag: 1-byte unsigned integers are `u8`.
        for tag in [
            FieldWire::U8.js_wire_tag(),
            FieldWire::U2.js_wire_tag(),
            FieldWire::U4.js_wire_tag(),
            FieldWire::U5.js_wire_tag(),
            FieldWire::Bool.js_wire_tag(),
        ] {
            assert_ne!(tag, "u1");
        }
    }
}
