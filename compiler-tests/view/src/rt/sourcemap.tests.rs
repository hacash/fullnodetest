#[cfg(test)]
mod sourcemap_tests {
    use super::*;

    #[test]
    fn register_slot_defaults_to_let_until_mutated() {
        let mut map = SourceMap::default();
        map.register_slot(7, "x".to_string()).unwrap();
        assert!(map.slot_is_let(7));
        assert!(!map.slot_is_var(7));
        map.mark_slot_mutated(7);
        assert!(map.slot_is_var(7));
        assert!(!map.slot_is_let(7));
    }

    #[test]
    fn json_roundtrip_preserves_all_sections() {
        let mut map = SourceMap::default();
        map.register_lib(
            1,
            "lib.a".to_string(),
            Some(
                Address::from_readable(
                    "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                    crate::test_address_policy().context(),
                )
                .unwrap(),
            ),
        )
        .unwrap();
        map.register_lib(2, "lib.b".to_string(), None).unwrap();
        map.register_func([0x01, 0x02, 0x03, 0x04], "my_func".to_string())
            .unwrap();
        map.register_slot(0, "x".to_string()).unwrap();
        map.register_slot(2, "y".to_string()).unwrap();
        map.mark_slot_mutated(2);
        map.register_param_names(vec!["a".to_string(), "b".to_string()])
            .unwrap();
        map.register_param_prelude_count(2).unwrap();
        map.register_const("MAX".to_string(), "100".to_string())
            .unwrap();

        let json = map.to_json().unwrap();
        let parsed = SourceMap::from_json(&json, &crate::test_address_policy()).unwrap();

        assert_eq!(parsed.libs.len(), 2);
        assert_eq!(parsed.lib(1).unwrap().name, "lib.a");
        assert!(parsed.lib(1).unwrap().address.is_some());
        assert_eq!(parsed.lib(2).unwrap().name, "lib.b");
        assert!(parsed.lib(2).unwrap().address.is_none());
        assert_eq!(parsed.func(&[0x01, 0x02, 0x03, 0x04]).unwrap(), "my_func");
        assert_eq!(parsed.slot(0).unwrap(), "x");
        assert_eq!(parsed.slot(2).unwrap(), "y");
        assert!(parsed.slot_is_let(0));
        assert!(parsed.slot_is_var(2));
        assert_eq!(
            parsed.param_names().unwrap(),
            &vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(parsed.param_prelude_count(), Some(2));
        assert_eq!(parsed.get_const_value("MAX").unwrap(), "100");
        assert_eq!(parsed.get_const_name("100").unwrap(), "MAX");
    }

    #[test]
    fn empty_map_roundtrips() {
        let map = SourceMap::default();
        let json = map.to_json().unwrap();
        assert_eq!(json, "{}", "empty map must serialize without padding");
        let parsed = SourceMap::from_json(&json, &crate::test_address_policy()).unwrap();
        assert_eq!(parsed.to_json().unwrap(), json);
    }

    #[test]
    fn to_json_omits_empty_sections() {
        // Typical maincall shape: one lib, one func, one slot, no
        // lets/vars/params/prelude/consts — the omitted padding used to
        // dominate the payload.
        let mut map = SourceMap::default();
        map.register_lib(1, "AMM".to_string(), None).unwrap();
        map.register_func([0xaa, 0xbb, 0xcc, 0xdd], "swap".to_string())
            .unwrap();
        map.register_slot(0, "out".to_string()).unwrap();
        let json = map.to_json().unwrap();
        // register_slot defaults the slot to `let`, so lets travels with it.
        assert_eq!(
            json,
            "{\"libs\":[{\"idx\":1,\"name\":\"AMM\",\"address\":null}],\
             \"funcs\":[{\"sig\":\"aabbccdd\",\"name\":\"swap\"}],\
             \"slots\":[\"out\"],\"lets\":[0]}"
        );
        for absent in ["vars", "params", "param_prelude_count", "consts"] {
            assert!(!json.contains(absent), "{absent} must be omitted: {json}");
        }
        // Roundtrip through the compact form loses nothing.
        let parsed = SourceMap::from_json(&json, &crate::test_address_policy()).unwrap();
        assert_eq!(parsed.to_json().unwrap(), json);
        assert_eq!(parsed.lib(1).unwrap().name, "AMM");
        assert_eq!(parsed.slot(0).unwrap(), "out");
    }

    #[test]
    fn from_json_accepts_legacy_full_shape() {
        // Pre-optimization producers always emitted every section, including
        // the empty ones; those payloads must keep parsing identically.
        let legacy = r#"{"libs":[],"funcs":[],"slots":[],"lets":[],"vars":[],"params":[],"param_prelude_count":null,"consts":[]}"#;
        let parsed = SourceMap::from_json(legacy, &crate::test_address_policy()).unwrap();
        assert_eq!(parsed.to_json().unwrap(), "{}");

        let legacy_partial = r#"{"libs":[{"idx":1,"name":"AMM","address":null}],"funcs":[],"slots":["out"],"lets":[],"vars":[0],"params":[],"param_prelude_count":null,"consts":[]}"#;
        let parsed = SourceMap::from_json(legacy_partial, &crate::test_address_policy()).unwrap();
        assert_eq!(parsed.slot(0).unwrap(), "out");
        assert!(parsed.slot_is_var(0));
        assert_eq!(
            parsed.to_json().unwrap(),
            "{\"libs\":[{\"idx\":1,\"name\":\"AMM\",\"address\":null}],\"slots\":[\"out\"],\"vars\":[0]}"
        );
    }

    #[test]
    fn from_json_rejects_hostile_payloads() {
        // Unknown field.
        assert!(SourceMap::from_json(r#"{"evil":1}"#, &crate::test_address_policy()).is_err());
        // Truncated / garbage.
        assert!(SourceMap::from_json("{", &crate::test_address_policy()).is_err());
        assert!(SourceMap::from_json("", &crate::test_address_policy()).is_err());
        assert!(SourceMap::from_json("null", &crate::test_address_policy()).is_err());
        // Deep nesting is rejected by the shared JSON engine depth cap, not by
        // recursion.
        let deep = format!("{}{}", "[[".repeat(200), "]]".repeat(200));
        assert!(
            SourceMap::from_json(
                &format!("{{\"slots\":{}}}", deep),
                &crate::test_address_policy()
            )
            .is_err()
        );
        // Duplicate lib index inside one array is a hard error (no silent override).
        assert!(SourceMap::from_json(
            r#"{"libs":[{"idx":1,"name":"a","address":null},{"idx":1,"name":"b","address":null}]}"#
        , &crate::test_address_policy())
        .is_err());
        // Bad selector width / non-hex.
        assert!(
            SourceMap::from_json(
                r#"{"funcs":[{"sig":"zz","name":"f"}]}"#,
                &crate::test_address_policy()
            )
            .is_err()
        );
        assert!(
            SourceMap::from_json(
                r#"{"funcs":[{"sig":"aabbccddee","name":"f"}]}"#,
                &crate::test_address_policy()
            )
            .is_err()
        );
        // Slot index beyond u8.
        assert!(
            SourceMap::from_json(
                &format!("{{\"slots\":[{}]}}", vec!["\"x\""; 300].join(",")),
                &crate::test_address_policy()
            )
            .is_err()
        );
        // lets item not a number / out of range.
        assert!(SourceMap::from_json(r#"{"lets":[300]}"#, &crate::test_address_policy()).is_err());
        assert!(SourceMap::from_json(r#"{"lets":["a"]}"#, &crate::test_address_policy()).is_err());
        // param_prelude_count out of range.
        assert!(
            SourceMap::from_json(
                r#"{"param_prelude_count":256}"#,
                &crate::test_address_policy()
            )
            .is_err()
        );
    }

    #[test]
    fn from_json_uppercase_selector_sig_normalizes() {
        // Wire consumers may send uppercase hex sigs; hex::decode accepts both
        // and to_json always re-emits lowercase, so the canonical form is stable.
        let parsed = SourceMap::from_json(
            r#"{"funcs":[{"sig":"AABBCCDD","name":"f"}]}"#,
            &crate::test_address_policy(),
        )
        .unwrap();
        let json = parsed.to_json().unwrap();
        assert!(json.contains("\"sig\":\"aabbccdd\""), "{json}");
        assert_eq!(parsed.func(&[0xaa, 0xbb, 0xcc, 0xdd]).unwrap(), "f");
    }
}
