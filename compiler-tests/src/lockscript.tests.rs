#[cfg(test)]
mod tests {
    #[test]
    fn asset_payload_cannot_declare_a_type() {
        let src = r#"pragma fitsh 1.0.0
lockscript L {
    function bad(w: bytes, kind: u16, to: address, sat: u64) {
        require 1, kind == 12
    }
}
"#;
        let err = match crate::vm::fitshc::compile(src, &crate::test_address_policy()) {
            Ok(_) => panic!("typed asset parameter must be rejected"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("must not declare a type"), "{err}");
    }

    #[test]
    fn asset_payload_requires_a_kind_comparison() {
        let src = r#"pragma fitsh 1.0.0
lockscript L {
    function bad(w: bytes, kind: u16, to: address, sat) {
        require 1, sat <= 1
    }
}
"#;
        let err = match crate::vm::fitshc::compile(src, &crate::test_address_policy()) {
            Ok(_) => panic!("asset parameter without a kind comparison must be rejected"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("requires a comparison"), "{err}");
    }
}
