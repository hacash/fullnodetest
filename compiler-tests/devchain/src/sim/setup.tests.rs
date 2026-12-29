#[cfg(test)]
mod state_json_tests {
    use super::*;

    /// `author` may be a NAME from the `addr` map — resolved through
    /// `resolve_state_key` (names first, readable address fallback).
    #[test]
    fn author_resolves_through_the_addr_map() {
        let names: HashMap<String, Address> = [(
            "vault".to_string(),
            Address::from_readable(
                "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                crate::test_address_policy().context(),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect();
        let json = r#"{
  "author": "vault",
  "addr": { "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" }
}"#;
        let setup = parse_state_json(json, &names, crate::test_address_policy().context())
            .expect("author by name resolves");
        assert_eq!(
            setup.author.to_readable(),
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"
        );
        // Fall back to a readable address when no name matches.
        let setup = parse_state_json(
            r#"{ "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" }"#,
            &HashMap::new(),
            crate::test_address_policy().context(),
        )
        .expect("author as address resolves");
        assert_eq!(
            setup.author.to_readable(),
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"
        );
    }

    /// Accept `addr` and `const` and direct invalid `names` fields to `addr`.
    #[test]
    fn addr_and_const_skipped_names_rejected() {
        let names: HashMap<String, Address> = HashMap::new();
        let json = r#"{
  "addr": { "x": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" },
  "const": { "K": "0x01" }
}"#;
        parse_state_json(json, &names, crate::test_address_policy().context())
            .expect("addr/const documents accepted");
        let err = parse_state_json(
            r#"{ "names": { "x": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" } }"#,
            &names,
            crate::test_address_policy().context(),
        )
        .unwrap_err();
        assert!(err.to_string().contains("'names'"), "{err}");
        assert!(err.to_string().contains("addr"), "{err}");
    }
}
