#[cfg(test)]
mod tests {
    use super::*;

    /// The conf byte grammar: low 3 bits select, high bits reject.
    #[test]
    fn conf_byte_grammar() {
        assert!(CodeConf::parse(0).is_ok());
        assert!(CodeConf::parse(1).is_ok());
        assert!(CodeConf::parse(2).is_ok());
        assert!(CodeConf::parse(3).is_err(), "engine 3 unassigned");
        assert!(CodeConf::parse(8).is_err(), "reserved high bits");
        assert_eq!(CodeConf::parse(2).unwrap().code_type(), CodeType::RV64IM);
    }

    /// CodeStuff <-> CodePkg round-trips and keeps the conf byte verbatim.
    #[test]
    fn code_stuff_pkg_roundtrip() {
        let stuff = CodeStuff {
            conf: Uint1::from(1u8),
            data: BytesW2::from(vec![0xef, 0x00]).unwrap(),
        };
        let pkg = CodePkg::try_from(&stuff).unwrap();
        assert_eq!(pkg.conf, 1);
        assert_eq!(pkg.code_type().unwrap(), CodeType::IRNode);
        let back = CodeStuff::try_from(&pkg).unwrap();
        assert_eq!(back, stuff);
    }

    /// ByteView slicing bounds.
    #[test]
    fn byte_view_slicing() {
        let v = ByteView::from_vec(vec![1, 2, 3, 4]);
        assert_eq!(v.as_slice(), &[1, 2, 3, 4]);
        let s = v.slice(1, 3).unwrap();
        assert_eq!(s.as_slice(), &[2, 3]);
        assert!(v.slice(2, 9).is_err());
        assert!(v.slice(3, 1).is_err());
    }
}
