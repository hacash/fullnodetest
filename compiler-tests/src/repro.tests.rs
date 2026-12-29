#[test]
fn dependency_paths_are_relative_only_within_the_project() {
    let root = Path::new("/projects/demo");
    assert_eq!(
        dependency_path(&root.join("calc/hash.rs"), root),
        "calc/hash.rs"
    );
    let external = Path::new("/projects/demo-shared/helpers.rs");
    assert_eq!(
        dependency_path(external, root),
        external.display().to_string()
    );
}

#[cfg(test)]
mod repro_tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fitshc-t9-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn comments_do_not_confuse_the_scanner() {
        let code = r#"
// mod ghost;
/* mod also_ghost; */
/// doc comment mod docmod;
pub fn kernel(_: &[u8], out: &mut [u8]) -> usize { out[0] = 1; 1 }
"#;
        assert!(declared_targets(&strip_rust_comments(code)).is_empty());
    }

    #[test]
    fn string_literals_are_kept_but_only_existing_files_list() {
        // String contents survive the comment strip (an `include!` argument
        // lives in one), so a `mod name;` *inside* a string is scanned like
        // a real declaration — but the walk only lists files that exist, so
        // a made-up name introduces nothing.
        let code = r#"const S: &str = "mod made_up_name;"; pub fn k() {}"#;
        let dir = tmp("scan-str");
        let kernel = dir.join("k.rs");
        std::fs::write(&kernel, code).unwrap();
        assert!(scan_rust_deps(&kernel).is_empty());
        assert_eq!(declared_targets(&strip_rust_comments(code)).len(), 1);
    }

    #[test]
    fn mod_include_and_path_attr_are_found() {
        let code = "mod helpers;\npub(crate) mod deep;\nmod inline { }\n#[path = \"alt/x.rs\"]\nmod over;\ninclude!(\"data/table.rs\");\n";
        let targets = declared_targets(code);
        let labels: Vec<String> = targets
            .iter()
            .map(|t| match t {
                DeclTarget::Mod(n) => format!("mod:{n}"),
                DeclTarget::Path(p) => format!("path:{p}"),
            })
            .collect();
        assert_eq!(
            labels,
            vec![
                "mod:helpers".to_string(),
                "mod:deep".to_string(),
                "path:alt/x.rs".to_string(),
                "path:data/table.rs".to_string(),
            ]
        );
    }

    #[test]
    fn nested_mod_dir_is_followed_recursively() {
        let dir = tmp("scan");
        std::fs::create_dir_all(dir.join("helpers")).unwrap();
        std::fs::write(
            dir.join("hash.rs"),
            "// fitshc: profile = rv64im\nmod helpers;\npub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        std::fs::write(
            dir.join("helpers/mod.rs"),
            "mod util;\ninclude!(\"tbl.txt\");",
        )
        .unwrap();
        std::fs::write(dir.join("helpers/util.rs"), "pub const A: u8 = 1;").unwrap();
        std::fs::write(dir.join("helpers/tbl.txt"), "1,2,3").unwrap();
        let found = scan_rust_deps(&dir.join("hash.rs"));
        let names: BTreeSet<String> = found
            .iter()
            .map(|p| p.strip_prefix(&dir).unwrap().display().to_string())
            .collect();
        assert_eq!(
            names,
            BTreeSet::from([
                "helpers/mod.rs".to_string(),
                "helpers/util.rs".to_string(),
                "helpers/tbl.txt".to_string(),
            ])
        );
    }

    #[test]
    fn missing_mod_targets_are_skipped() {
        let dir = tmp("scan-missing");
        std::fs::write(
            dir.join("hash.rs"),
            "#[cfg(test)]\nmod tests;\npub fn hash(_: &[u8], _: &mut [u8]) -> usize { 0 }",
        )
        .unwrap();
        assert!(scan_rust_deps(&dir.join("hash.rs")).is_empty());
    }

    #[test]
    fn sources_entry_first_then_sorted_and_outside_rejected() {
        let dir = tmp("manifest");
        let entry = dir.join("zz.fitsh");
        std::fs::write(&entry, "pragma").unwrap();
        std::fs::write(dir.join("a.fi"), "a").unwrap();
        std::fs::write(dir.join("m.fi"), "m").unwrap();
        let kernel = dir.join("k.rs");
        std::fs::write(&kernel, "mod helpers;\nfn k() {}").unwrap();
        std::fs::write(dir.join("helpers.rs"), "pub const V: u8 = 1;").unwrap();

        let sources =
            collect_sources(&entry, &[dir.join("a.fi"), dir.join("m.fi")], &[kernel]).unwrap();
        let paths: Vec<&str> = sources.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["zz.fitsh", "a.fi", "helpers.rs", "k.rs", "m.fi"]
        );
        assert_eq!(sources[0].sha256, sha256_file(&entry).unwrap());

        // A body file outside the entry directory is rejected.
        let outside = tmp("outside");
        let ext = outside.join("x.fi");
        std::fs::write(&ext, "x").unwrap();
        let err = collect_sources(&entry, &[ext], &[]).unwrap_err();
        assert!(err.contains("outside the entry directory"), "{err}");
    }

    #[test]
    fn first_difference_sections_in_plan_order() {
        let a = ContractSto::default();
        let mut b = ContractSto::default();
        assert_eq!(first_code_difference(&a, &b, |_| None), None);
        b.metas.revision = field::Uint2::from(3);
        assert!(
            first_code_difference(&a, &b, |_| None)
                .unwrap()
                .contains("metas")
        );
        let mut c = ContractSto::default();
        c.morextend = field::Uint8::from(9);
        assert!(
            first_code_difference(&a, &c, |_| None)
                .unwrap()
                .contains("tail")
        );
    }
}
