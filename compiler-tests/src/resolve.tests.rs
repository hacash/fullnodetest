#[cfg(test)]
mod resolve_tests {
    use super::*;
    use std::fs;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fitshc-resolve-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn req(name: &str, has_input: bool) -> CalcRequest {
        CalcRequest {
            body_spans: Vec::new(),
            name: name.to_string(),
            has_input,
            arg_name: has_input.then(|| "data".to_string()),
            body: None,
        }
    }

    #[test]
    fn rs_wins_over_hcf1_and_elf() {
        let d = tmpdir("priority");
        fs::write(
            d.join("hash.rs"),
            "// fitshc: profile = rv64im\npub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        fs::write(d.join("hash.hcf1"), b"stale").unwrap();
        fs::write(d.join("hash.elf"), b"\x7fELFstub").unwrap();
        let out = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            false,
        )
        .unwrap();
        assert!(matches!(out[0].1, Resolution::Rs { .. }));
    }

    #[test]
    fn calc_subdir_is_searched() {
        let d = tmpdir("subdir");
        fs::create_dir_all(d.join("calc")).unwrap();
        fs::write(
            d.join("calc/hash.rs"),
            "pub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        let out = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            false,
        )
        .unwrap();
        let Resolution::Rs { path, meta, .. } = &out[0].1 else {
            panic!("expected Rs");
        };
        assert!(path.ends_with("calc/hash.rs"));
        assert_eq!(meta.profile, ProfileName::Rv64im);
    }

    #[test]
    fn prefer_artifacts_prefers_artifacts_and_falls_through_to_sources() {
        let d = tmpdir("usecache-elf");
        fs::write(
            d.join("hash.rs"),
            "pub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        fs::write(d.join("hash.elf"), b"\x7fELFstub").unwrap();
        let out = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            true,
        )
        .unwrap();
        assert!(matches!(out[0].1, Resolution::Elf { .. }));

        let d2 = tmpdir("usecache-hcf");
        fs::write(
            d2.join("hash.rs"),
            "pub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        fs::write(d2.join("hash.hcf1"), b"HCF1").unwrap();
        let out2 = resolve_requests(
            &d2.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            true,
        )
        .unwrap();
        assert!(matches!(out2[0].1, Resolution::Container(_)));
    }

    #[test]
    fn prefer_artifacts_without_artifacts_still_compiles_the_rs_source() {
        let d = tmpdir("usecache-rs-only");
        fs::write(
            d.join("hash.rs"),
            "pub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        let out = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            true,
        )
        .unwrap();
        assert!(matches!(out[0].1, Resolution::Rs { .. }));
    }

    #[test]
    fn override_beats_everything() {
        let d = tmpdir("override");
        fs::write(
            d.join("hash.rs"),
            "pub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        let ext = tmpdir("override-ext");
        let extpath = ext.join("packed.hcf1");
        fs::write(&extpath, b"HCF1").unwrap();
        let mut ov = BTreeMap::new();
        ov.insert("hash".to_string(), extpath.clone());
        let out = resolve_requests(&d.join("c.fitsh"), &[req("hash", true)], &ov, false).unwrap();
        assert!(matches!(&out[0].1, Resolution::Container(p) if *p == extpath));
    }

    #[test]
    fn missing_kernel_lists_searched_paths_and_signature() {
        let d = tmpdir("missing");
        let err = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", false)],
            &BTreeMap::new(),
            false,
        )
        .unwrap_err();
        assert!(err.contains("hash.rs"), "{err}");
        assert!(err.contains("calc/hash.rs"), "{err}");
        assert!(err.contains("hash.hcf1"), "{err}");
        assert!(
            err.contains("pub fn hash(out: &mut [u8]) -> usize"),
            "{err}"
        );
        assert!(err.contains("--calc hash="), "{err}");
    }

    #[test]
    fn meta_errors_from_rs_carry_through() {
        let d = tmpdir("badmeta");
        fs::write(
            d.join("hash.rs"),
            "// fitshc: profile = mips\npub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        let err = resolve_requests(
            &d.join("c.fitsh"),
            &[req("hash", true)],
            &BTreeMap::new(),
            false,
        )
        .unwrap_err();
        assert!(err.contains("unknown profile"), "{err}");
    }

    #[test]
    fn pack_hints_follow_reasons_and_ignore_words_in_names() {
        let meta = KernelMeta::default();
        let cap = SpaceCap::new(0);
        for source in [
            ElfSource::File(Path::new("relocation section.elf")),
            ElfSource::RustKernel("unknown opcode"),
        ] {
            let failure = source.pack(b"invalid", &meta, &cap).unwrap_err();
            assert!(!failure.contains("hint:"), "{failure}");
            for reason in [
                PackReason::Relocation,
                PackReason::Linkage,
                PackReason::SegmentLayout,
                PackReason::IsaProfile,
                PackReason::Instruction,
                PackReason::Memory,
                PackReason::ImageSize,
            ] {
                assert!(source.hint(reason, &meta, &cap).is_some(), "{reason:?}");
            }
        }
    }
}
