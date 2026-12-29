#[cfg(test)]
mod lockfile_tests {
    use super::*;

    fn header() -> LockHeader {
        LockHeader {
            params_hash: "abcd1234abcd1234".to_string(),
            height: 100000,
            kernels: vec!["aabb".to_string(), "ccdd".to_string()],
            guard_level: crate::vm::lang::syntax::GuardLevel::L2,
            burn: Vec::new(),
        }
    }

    #[cfg(feature = "simulation")]
    #[test]
    fn receipt_requires_measured_gas_on_failed_transaction() {
        let mut current = LockFile::new(header());
        let mut step = LockEntry::new("case::multi".into());
        step.height(17);
        step.gas(123, 91, 17);
        step.push(r#"failure = {"code":651,"exit":"fault","origin":5,"stage":"vm"}"#.into());
        current.entries.push(step);
        let text = current.render();
        let measured = LockFile::parse(&text).unwrap();
        assert_eq!(current, measured);
        let historical = LockFile::parse(&text.replace(
            "compute 123 resource 91 storage 17",
            "compute 27 resource 10 storage 4",
        ))
        .unwrap();
        assert!(!compare(&current, &historical, true).is_empty());
        let forged =
            LockFile::parse(&historical.render().replace("compute 27", "compute 0")).unwrap();
        assert!(!compare(&current, &forged, true).is_empty());
    }

    #[test]
    fn structured_failures_compare_json_fields_and_check_code_width() {
        let mut lock = LockFile::new(header());
        let mut step = LockEntry::new("case::bad".into());
        step.push(r#"failure = {"code":703,"exit":"fault","origin":5,"stage":"vm"}"#.into());
        lock.entries.push(step);
        let text = lock.render();
        let reordered = text.replace(
            r#""code":703,"exit":"fault""#,
            r#""exit": "fault", "code": 703"#,
        );
        assert_ne!(text, reordered);
        assert_eq!(LockFile::parse(&reordered).unwrap(), lock);
        assert!(LockFile::parse(&text.replace("703", "65536")).is_err());
        let nested = text.replace(
            r#""code":703"#,
            r#""code":604,"host":{"action":13,"origin":5,"code":703,"revert":false}"#,
        );
        assert!(LockFile::parse(&nested).is_ok());
        assert!(LockFile::parse(&nested.replace("703", "65536")).is_err());
        assert!(LockFile::parse(&text.replace("703", r#"703,"value":{"data":1}"#)).is_err());
        assert!(LockFile::parse(&text.replace("failure =", "revert =")).is_err());
    }

    #[test]
    fn render_parse_roundtrip_is_stable() {
        let mut lf = LockFile::new(header());
        let mut e = LockEntry::new("in_or_out::do_swap".to_string());
        e.result_ok();
        e.gas(900, 34, 300);
        e.log("Pool", &["0x01".to_string(), "0x0a".to_string()]);
        e.change("hac", "alice", "100:248", "99:248");
        e.change_storage("Pool", "0x01", "1000", "900");
        lf.entries.push(e);
        let mut e2 = LockEntry::new("in_or_out::do_swap#2".to_string());
        e2.result_err("require failed: 401");
        e2.height(100002);
        e2.push(r#"failure = {"code":651,"exit":"revert","origin":5,"stage":"vm"}"#.into());
        lf.entries.push(e2);
        lf.sort();
        let text = lf.render();
        let back = LockFile::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(back.render(), text);
        assert_eq!(back.entries, lf.entries);
        assert!(text.starts_with("# fitshc test lock\n# fitshc params mainnet abcd1234abcd1234  height 100000  kernels aabb, ccdd  guard L2\n"));
    }

    #[test]
    fn sort_puts_steps_in_numeric_order_and_sections_lexicographic() {
        let mut lf = LockFile::new(header());
        for id in ["b::t#10", "b::t#2", "a::z", "b::t", "a::t#1"] {
            lf.entries.push(LockEntry::new(id.to_string()));
        }
        lf.sort();
        let ids: Vec<&str> = lf.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["a::t#1", "a::z", "b::t", "b::t#2", "b::t#10"]);
    }

    #[test]
    fn compare_reports_header_entry_and_line_changes() {
        let mut locked = LockFile::new(header());
        locked.entries.push({
            let mut e = LockEntry::new("s::t".to_string());
            e.result_ok();
            e.gas(1, 2, 3);
            e
        });
        let same = LockFile::parse(&locked.render()).unwrap();
        assert!(compare(&same, &locked, true).is_empty());

        // gas changed
        let mut changed = locked.clone();
        changed.entries[0].lines[1] = "gas = compute 1 resource 2 storage 4".to_string();
        let problems = compare(&changed, &locked, false);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("[s::t] changed"), "{problems:?}");

        // header change counts
        let mut h = locked.clone();
        h.header.height = 200000;
        assert!(compare(&h, &locked, false)[0].contains("header changed"));

        // new entry: ok by default, failure with --locked
        let mut with_new = locked.clone();
        with_new.entries.push(LockEntry::new("s::u".to_string()));
        assert!(compare(&with_new, &locked, false).is_empty());
        assert!(!compare(&with_new, &locked, true).is_empty());

        // stale entry in lock
        let mut missing = locked.clone();
        missing.entries.clear();
        let problems = compare(&missing, &locked, false);
        assert!(
            problems[0].contains("locked but this run produced no result"),
            "{problems:?}"
        );
    }

    #[test]
    fn parse_rejects_bad_magic_and_orphan_lines() {
        assert!(LockFile::parse("nope\n").is_err());
        let valid = LockFile::new(header()).render();
        for bad in [
            valid.replace(MAGIC, "# unrecognized"),
            valid.replace("  guard L2", ""),
            valid.replace("  guard L2", "  guard L2  guard L3"),
            valid.replace("  kernels aabb, ccdd", ""),
            format!("{valid}result = ok\n"),
        ] {
            assert!(LockFile::parse(&bad).is_err(), "{bad}");
        }
    }

    /// a selector-scoped bless keeps the unselected entries byte
    /// for byte and replaces the selected base ids wholesale (a step-count
    /// change re-keys the `#N` blocks cleanly).
    #[test]
    fn merge_selected_keeps_unselected_and_replaces_selected() {
        let mut old = LockFile::new(header());
        let mk = |id: &str, line: &str, lf: &mut LockFile| {
            let mut e = LockEntry::new(id.to_string());
            e.push(line.to_string());
            e.result_ok();
            lf.entries.push(e);
        };
        mk("s::a", "gas = compute 1 resource 1 storage 1", &mut old);
        mk("s::b#1", "gas = compute 2 resource 2 storage 2", &mut old);
        mk("s::b#2", "gas = compute 3 resource 3 storage 3", &mut old);
        mk("t::c", "hac alice = 5:248", &mut old);
        old.sort();

        // Fresh run covers only s::a and s::b (b now one step, not two).
        let mut current = LockFile::new({
            let mut h = header();
            h.height = 200000;
            h
        });
        mk("s::a", "gas = compute 9 resource 9 storage 9", &mut current);
        mk("s::b", "gas = compute 8 resource 8 storage 8", &mut current);
        current.sort();

        let sel: BTreeSet<String> = ["s::a".to_string(), "s::b".to_string()].into();
        let merged = merge_selected(&current, &old, Some(&sel), &BTreeSet::new(), false);
        // Header from the current run.
        assert_eq!(merged.header.height, 200000);
        // Selected base ids replaced wholesale.
        assert_eq!(merged.entries.iter().filter(|e| e.id == "s::a").count(), 1);
        assert_eq!(merged.entries.iter().filter(|e| e.id == "s::b").count(), 1);
        assert!(
            merged
                .entries
                .iter()
                .all(|e| e.id != "s::b#1" && e.id != "s::b#2"),
            "old step blocks must not survive: {:?}",
            merged.entries.iter().map(|e| &e.id).collect::<Vec<_>>()
        );
        // Unselected entries byte for byte.
        let c = merged
            .entries
            .iter()
            .find(|e| e.id == "t::c")
            .expect("t::c kept");
        assert_eq!(
            c.lines,
            old.entries.iter().find(|e| e.id == "t::c").unwrap().lines
        );
        // Sorted union order.
        let ids: Vec<&str> = merged.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["s::a", "s::b", "t::c"]);

        // An empty selection degrades to the additive merge: old entries
        // survive only where the current run has no entry for their base id
        // (the union never duplicates; `t::c` was not in this run).
        let full = merge_selected(
            &current,
            &old,
            Some(&BTreeSet::new()),
            &BTreeSet::new(),
            false,
        );
        let ids2: Vec<&str> = full.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids2, ["s::a", "s::b", "t::c"]);
    }

    #[test]
    fn execution_parameters_affect_comparison() {
        let mut locked = LockFile::new(header());
        let mut e = LockEntry::new("s::t".to_string());
        e.result_ok();
        e.gas(1, 2, 3);
        locked.entries.push(e);

        // params_hash still compares.
        let mut params = locked.clone();
        params.header.params_hash = "ffffffffffffffff".to_string();
        let problems = compare(&params, &locked, false);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("header changed"), "{problems:?}");
        assert!(
            problems[0].contains("mainnet ffffffffffffffff"),
            "{problems:?}"
        );

        // height and kernels still compare.
        let mut height = locked.clone();
        height.header.height = 1;
        assert!(compare(&height, &locked, false)[0].contains("header changed"));
        let mut kernels = locked.clone();
        kernels.header.kernels = vec!["eeee".to_string()];
        assert!(compare(&kernels, &locked, false)[0].contains("header changed"));
    }
}
