#[cfg(test)]
mod teststate_tests {
    use super::*;

    #[test]
    fn parses_the_plan_example() {
        let text = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": {
    "alice": { "hac": "100:248", "sat": 0, "diamonds": ["WTYUIA"],
               "assets": [{ "serial": 1, "amount": 1000 }] },
    "bob": { "hac": "10:248" },
    "caller": { "hac": "10:248" }
  },
  "storage": { "AmmBase": [{ "key": "0x01", "value": "10" }] }
}"#;
        let st =
            parse_state_json(text, &crate::test_address_policy()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(st.height, 100000);
        assert!(st.author.is_some());
        assert_eq!(st.balances.len(), 3);
        let alice = &st.balances[0];
        assert_eq!(alice.who, "alice");
        assert_eq!(alice.hac.as_deref(), Some("100:248"));
        assert_eq!(alice.sat, Some(0));
        assert_eq!(alice.diamonds.as_deref(), Some(&["WTYUIA".to_string()][..]));
        assert_eq!(alice.assets, [(1, "1000".to_string())]);
        assert_eq!(st.storage.len(), 1);
        assert_eq!(st.storage[0].contract, "AmmBase");
        assert_eq!(st.storage[0].key, ArgLiteral::Bytes([0x01].to_vec()));
        assert_eq!(st.storage[0].value, ArgLiteral::Int(10));
    }

    #[test]
    fn parses_asset_metas_with_names_and_string_caps() {
        let text = r#"{
  "asset_metas": {
    "1028": { "issuer": "vault", "cap": 1677721600000000, "decimals": 8 },
    "1001": { "issuer": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
              "cap": "1000000000000000000", "decimals": 6,
              "ticket": "HUSD", "name": "Hacash Labs USD" }
  }
}"#;
        let st =
            parse_state_json(text, &crate::test_address_policy()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(st.asset_metas.len(), 2);
        let m0 = &st.asset_metas[0];
        assert_eq!(
            (m0.serial, m0.cap, m0.decimals),
            (1028, 1677721600000000, 8)
        );
        assert_eq!(m0.issuer, "vault");
        assert_eq!(m0.ticket, None);
        let m1 = &st.asset_metas[1];
        assert_eq!(m1.cap, 1_000_000_000_000_000_000);
        assert_eq!(m1.decimals, 6);
        assert_eq!(m1.ticket.as_deref(), Some("HUSD"));
        assert_eq!(m1.name.as_deref(), Some("Hacash Labs USD"));
    }

    #[test]
    fn asset_meta_bad_values_carry_lines() {
        // non-canonical serial key
        let err = parse_state_json(
            r#"{ "asset_metas": { "0128": {} } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("canonical decimal serial"),
            "{err}"
        );
        // serial zero
        let err = parse_state_json(
            r#"{ "asset_metas": {
            "0": { "issuer": "v", "cap": 1, "decimals": 8 } } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 2") && err.contains("serial cannot be zero"),
            "{err}"
        );
        // missing issuer
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "cap": 100, "decimals": 8 }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("missing 'issuer'"),
            "{err}"
        );
        // bad cap
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "issuer": "p", "cap": 0, "decimals": 8 }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("greater than zero"),
            "{err}"
        );
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "issuer": "p", "cap": "abc", "decimals": 8 }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("not a valid u64"),
            "{err}"
        );
        // decimals bound
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "issuer": "p", "cap": 5, "decimals": 17 }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("cannot exceed 16"),
            "{err}"
        );
        // unknown field inside an entry
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "issuer": "p", "cap": 5, "decimals": 8, "nope": 1 }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("unknown field 'nope'"),
            "{err}"
        );
        // ticket too long
        let err = parse_state_json(
            r#"{
  "asset_metas": {
    "11": { "issuer": "p", "cap": 5, "decimals": 8, "ticket": "0123456789A" }
  }
}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("ticket length"),
            "{err}"
        );
    }

    #[test]
    fn defaults_and_unknown_fields() {
        let st = parse_state_json("{}", &crate::test_address_policy()).unwrap();
        assert_eq!(st.height, 0);
        assert!(st.author.is_none());
        let err = parse_state_json(r#"{"nope": 1}"#, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("unknown field 'nope'"), "{err}");
        let err = parse_state_json(
            r#"{"balances": {"a": {"nope": 1}}}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unknown field 'nope'"), "{err}");
        let err = parse_state_json(
            r#"{"storage": {"C": [{"key": "0x01", "value": "1", "x": 0}]}}"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unknown field 'x'"), "{err}");
        // line numbers on unknown fields
        let err =
            parse_state_json("{\n  \"nope\": 1\n}", &crate::test_address_policy()).unwrap_err();
        assert!(err.starts_with("state.json: line 2:"), "{err}");
        // duplicate keys are rejected (stricter than serde_json)
        let err = parse_state_json(
            "{\n  \"height\": 1,\n  \"height\": 2\n}",
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("duplicate object key"),
            "{err}"
        );
    }

    #[test]
    fn parses_addr_in_json_order_with_both_forms() {
        let mut cbytes = [1u8; field::Address::SIZE]; // contract-version anchor
        cbytes[1] = 7;
        let canchor = field::Address::from(cbytes);
        let text = format!(
            r#"{{
  "addr": {{
    "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "wacct": {{ "pass": "world-pass" }},
    "canchor": "{}"
  }}
}}"#,
            canchor.to_readable()
        );
        let st = parse_state_json(&text, &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("{e}"));
        let names: Vec<&str> = st.addr.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(
            names,
            ["vault", "wacct", "canchor"],
            "JSON order = semantic order"
        );
        assert!(matches!(&st.addr[0].form, WorldAddrForm::Anchor(a)
            if a.to_readable() == "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"));
        assert!(matches!(&st.addr[1].form, WorldAddrForm::Pass(p) if p == "world-pass"));
        assert!(matches!(&st.addr[2].form, WorldAddrForm::Anchor(a) if *a == canchor));
        // lines carry (key lines: 3/4/5)
        assert_eq!(
            (st.addr[0].line, st.addr[1].line, st.addr[2].line),
            (3, 4, 5)
        );
    }

    #[test]
    fn names_field_is_retired_with_a_directed_error() {
        let err = parse_state_json(
            r#"{ "names": { "x": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("unknown field 'names'") && err.contains("into 'addr'"),
            "{err}"
        );
    }

    #[test]
    fn addr_entry_bad_values_carry_lines() {
        // not an address
        let err = parse_state_json(
            r#"{ "addr": { "x": "not-an-addr" } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("not a readable address"),
            "{err}"
        );
        // unknown field inside a pass object
        let err = parse_state_json(
            r#"{ "addr": { "x": { "pass": "p", "nope": 1 } } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("unknown field 'nope'"),
            "{err}"
        );
        // missing pass
        let err = parse_state_json(r#"{ "addr": { "x": { } } }"#, &crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("must carry a 'pass'"),
            "{err}"
        );
        // wrong entry shape (integer)
        let err = parse_state_json(r#"{ "addr": { "x": 5 } }"#, &crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("readable address string"),
            "{err}"
        );
        // addr itself must be an object
        let err = parse_state_json(r#"{ "addr": [] }"#, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("addr must be an object"), "{err}");
    }

    #[test]
    fn addr_field_absent_by_default() {
        let st = parse_state_json("{}", &crate::test_address_policy()).unwrap();
        assert!(st.addr.is_empty());
        assert!(st.consts.is_empty());
    }

    #[test]
    fn const_entries_parse_through_the_unified_grammar() {
        let text = r#"{
  "const": {
    "FLAG": "true",
    "N": "42",
    "OWNER": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "RAW": "0x0a0b",
    "EMPTY": "0x",
    "NATURAL": 7,
    "NATURAL_BOOL": false
  }
}"#;
        let st =
            parse_state_json(text, &crate::test_address_policy()).unwrap_or_else(|e| panic!("{e}"));
        use crate::vm::fitshc::ConstOverride;
        let get = |n: &str| {
            st.consts
                .iter()
                .find(|c| c.name == n)
                .map(|c| c.value.clone())
                .unwrap_or_else(|| panic!("missing const {n}"))
        };
        assert_eq!(get("FLAG"), ConstOverride::Bool(true));
        assert_eq!(get("N"), ConstOverride::Int(42));
        assert!(matches!(get("OWNER"), ConstOverride::Address(_)));
        assert_eq!(get("RAW"), ConstOverride::Bytes(vec![0x0a, 0x0b]));
        assert_eq!(get("EMPTY"), ConstOverride::Bytes(Vec::new()));
        assert_eq!(get("NATURAL"), ConstOverride::Int(7));
        assert_eq!(get("NATURAL_BOOL"), ConstOverride::Bool(false));
        // JSON object order preserved.
        let names: Vec<&str> = st.consts.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "FLAG",
                "N",
                "OWNER",
                "RAW",
                "EMPTY",
                "NATURAL",
                "NATURAL_BOOL"
            ]
        );
    }

    #[test]
    fn const_entry_bad_values_carry_lines() {
        let err = parse_state_json(
            r#"{ "const": { "X": "nope" } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("is not a bool"),
            "{err}"
        );
        let err = parse_state_json(
            r#"{ "const": { "X": 1.5 } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("must be a literal string"), "{err}");
        let err = parse_state_json(
            r#"{ "const": { "X": "0x1" } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("not valid 0x-prefixed hex"), "{err}");
        // const itself must be an object
        let err =
            parse_state_json(r#"{ "const": [] }"#, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("const must be an object"), "{err}");
    }

    #[test]
    fn author_stays_raw_text() {
        let st = parse_state_json(
            r#"{ "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9", "addr": { "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" } }"#,
        &crate::test_address_policy())
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            st.author.as_deref(),
            Some("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9")
        );
        // A NAME from the addr map is accepted raw (resolved chain-side).
        let st = parse_state_json(
            r#"{ "author": "vault", "addr": { "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" } }"#,
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(st.author.as_deref(), Some("vault"));
        let err =
            parse_state_json(r#"{ "author": 5 }"#, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("author must be a name from addr"), "{err}");
    }

    #[test]
    fn arg_text_forms() {
        assert_eq!(
            parse_arg_text("1000", &crate::test_address_policy()),
            Some(ArgLiteral::Int(1000))
        );
        assert_eq!(
            parse_arg_text("0x01ff", &crate::test_address_policy()),
            Some(ArgLiteral::Bytes([1, 255].to_vec()))
        );
        assert!(matches!(
            parse_arg_text(
                "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                &crate::test_address_policy()
            ),
            Some(ArgLiteral::Address(_))
        ));
        assert_eq!(parse_arg_text("0x1", &crate::test_address_policy()), None);
        // PLAN §value: bare `0x` = the empty byte string.
        assert_eq!(
            parse_arg_text("0x", &crate::test_address_policy()),
            Some(ArgLiteral::Bytes(Vec::new()))
        );
        assert_eq!(parse_arg_text("", &crate::test_address_policy()), None);
        assert_eq!(parse_arg_text("1.5", &crate::test_address_policy()), None);
    }
}
