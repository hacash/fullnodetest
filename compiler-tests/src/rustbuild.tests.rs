/// Test helper: probe the default rustc (`build_at` probes the validated
/// `rustc_prog` through [`version_of`] directly).
#[cfg(test)]
fn rustc_version() -> Result<String, String> {
    version_of(std::slice::from_ref(&rustc_tool()?), "rustc", None)
}

#[cfg(test)]
mod build_tests {
    use super::*;
    use crate::meta::ProfileName;

    fn key_of(
        name: &str,
        meta: &KernelMeta,
        strict: bool,
        has_input: bool,
        source: &[u8],
    ) -> String {
        key_with_env(name, meta, strict, has_input, source, env_raw, &KERNEL_ENV)
    }

    fn key_with_env(
        name: &str,
        meta: &KernelMeta,
        strict: bool,
        has_input: bool,
        source: &[u8],
        env: impl Fn(&str) -> String,
        fixed: &[(&str, &str)],
    ) -> String {
        let cap = SpaceCap::new(0);
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join(format!("{name}.rs"));
        std::fs::write(&src, source).unwrap();
        let req = KernelBuildRequest {
            name,
            source_path: &src,
            meta,
            has_input,
            cap: &cap,
            strict,
            cache_root: None,
            no_cache: false,
            rustc_pin: None,
            versions: None,
        };
        let recipe = meta.profile.recipe(strict);
        // Hold the remap argument constant across independent tempdirs.
        let mut flags = base_rustflags(Path::new("container.ld"), Path::new("kernel.rs"));
        if let Some(tf) = recipe.target_features {
            flags.push(format!("-Ctarget-feature={tf}"));
        }
        req.cache_key(
            &recipe,
            &flags.join("\x1f"),
            &("rustc 1.92.0".into(), "cargo 1.92.0".into()),
            env,
            fixed,
        )
    }

    #[test]
    fn cache_key_tracks_fixed_incremental_setting_not_parent() {
        let meta = KernelMeta::default();
        let key = |parent: &str, fixed: &[(&str, &str)]| {
            key_with_env(
                "kernel",
                &meta,
                false,
                false,
                b"fn kernel() {}",
                |name| {
                    if name == "CARGO_INCREMENTAL" {
                        parent.into()
                    } else {
                        String::new()
                    }
                },
                fixed,
            )
        };
        let pinned = key("", &KERNEL_ENV);
        assert_eq!(pinned, key("1", &KERNEL_ENV));
        assert_eq!(pinned, key("0", &KERNEL_ENV));
        assert_ne!(pinned, key("", &[]), "uncontrolled images must miss");
        assert_ne!(pinned, key("", &[("CARGO_INCREMENTAL", "1")]));
    }

    #[test]
    fn cache_key_moves_with_every_input() {
        let meta = KernelMeta::default();
        let src: &[u8] = b"pub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }";
        let base = key_of("kernel", &meta, false, true, src);

        assert_ne!(
            base,
            key_of(
                "kernel",
                &KernelMeta {
                    input_max: 64,
                    ..KernelMeta::default()
                },
                false,
                true,
                src
            ),
            "metadata change must change the key"
        );
        assert_ne!(
            base,
            key_of("kernel", &meta, true, true, src),
            "strict must change the key"
        );
        assert_ne!(
            base,
            key_of("other", &meta, false, true, src),
            "kernel name must change the key"
        );
        assert_ne!(
            base,
            key_of("kernel", &meta, false, false, src),
            "has_input must change the key (wrapper ABI differs)"
        );
        assert_ne!(
            base,
            key_of(
                "kernel",
                &meta,
                false,
                true,
                b"pub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 1 }"
            ),
            "source change must change the key"
        );
        assert_ne!(
            base,
            key_of(
                "kernel",
                &KernelMeta {
                    profile: ProfileName::Rv64imc,
                    ..KernelMeta::default()
                },
                false,
                true,
                src
            ),
            "profile change must change the key"
        );
    }

    #[test]
    fn cache_key_tracks_ambient_wrapper_envs() {
        // The wrapper envs are scrubbed from the cargo child (they must not
        // reach the build), but a changed ambient wrapper still has to move
        // the key (audit A1 IA-BUILD-07).
        let meta = KernelMeta::default();
        let src: &[u8] = b"pub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }";
        let key = |wrapper: &str, workspace: &str| {
            key_with_env(
                "kernel",
                &meta,
                false,
                true,
                src,
                |name| match name {
                    "RUSTC_WRAPPER" => wrapper.into(),
                    "RUSTC_WORKSPACE_WRAPPER" => workspace.into(),
                    _ => String::new(),
                },
                &KERNEL_ENV,
            )
        };
        let base = key("", "");
        let with_wrapper = key("/bin/false", "");
        let with_both = key("/bin/false", "/usr/bin/other-wrapper");
        assert_ne!(
            base, with_wrapper,
            "RUSTC_WRAPPER must be part of the build key"
        );
        assert_ne!(
            with_wrapper, with_both,
            "RUSTC_WORKSPACE_WRAPPER must be part of the build key"
        );
    }

    #[test]
    fn dep_info_parser_handles_quoting_and_continuations() {
        // Makefile dep-info quotes paths that contain spaces; unquoted
        // entries never contain whitespace.
        let dir = Path::new("/build");
        let text = "/build/out.elf: src/main.rs \\\n  \"/path with space/kernel.rs\" \\\n  \"/quoted path/helpers.rs\" \\\n  /build/target/x/release/libcore.rlib\n";
        let deps = parse_dep_info(text, dir);
        let names: Vec<String> = deps.iter().map(|p| p.display().to_string()).collect();
        assert!(
            names.contains(&"/build/src/main.rs".to_string()),
            "{names:?}"
        );
        assert!(
            names.contains(&"/path with space/kernel.rs".to_string()),
            "{names:?}"
        );
        assert!(
            names.contains(&"/quoted path/helpers.rs".to_string()),
            "{names:?}"
        );
        assert!(
            names.contains(&"/build/target/x/release/libcore.rlib".to_string()),
            "{names:?}"
        );
    }

    #[test]
    fn deps_json_roundtrip_detects_change() {
        let dir = std::env::temp_dir().join(format!("fitshc-depstest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let helper = dir.join("helpers.rs");
        std::fs::write(&helper, b"pub const V: u8 = 1;").unwrap();
        let deps = vec![(helper.clone(), hash_of(&helper).unwrap())];
        let dj = dir.join("deps.json");
        write_deps_json(&dj, &deps).unwrap();
        assert_eq!(validated_dependencies(&dj, &helper), Some(deps.clone()));
        assert!(validated_dependencies(&dj, &dir.join("unrelated.rs")).is_none());
        for invalid in [r#"{"deps":[]}"#, "[]", "{}", "not json"] {
            std::fs::write(&dj, invalid).unwrap();
            assert!(validated_dependencies(&dj, &helper).is_none());
        }
        write_deps_json(&dj, &deps).unwrap();
        std::fs::write(&helper, b"pub const V: u8 = 2;").unwrap();
        assert!(
            validated_dependencies(&dj, &helper).is_none(),
            "changed dep must miss"
        );
        std::fs::remove_file(&helper).unwrap();
        assert!(
            validated_dependencies(&dj, &helper).is_none(),
            "deleted dep must miss"
        );
        assert!(
            validated_dependencies(&dir.join("missing.json"), &helper).is_none(),
            "no record must miss"
        );
    }

    #[test]
    fn dep_info_parser_skips_drive_and_filename_colons() {
        // Only `:` followed by whitespace separates target from deps. With an
        // empty base every absolute dependency is returned verbatim (also on
        // a non-Windows host).
        let deps = parse_dep_info(
            "C:\\build\\calc_kernel: C:\\build\\main.rs C:\\src\\helpers.rs\n",
            Path::new(""),
        );
        let names: Vec<String> = deps.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            names,
            vec![
                "C:\\build\\main.rs".to_string(),
                "C:\\src\\helpers.rs".to_string()
            ]
        );

        // A colon inside a Unix file name is not the rule separator.
        let deps = parse_dep_info("/b/out: /s/a:b.rs /s/helpers.rs\n", Path::new(""));
        let names: Vec<String> = deps.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            names,
            vec!["/s/a:b.rs".to_string(), "/s/helpers.rs".to_string()]
        );
    }

    #[test]
    fn target_stem_trims_json_and_separators() {
        assert_eq!(
            target_stem("/abs/dir/riscv64im_zicclsm.json", "x"),
            "riscv64im_zicclsm"
        );
        assert_eq!(
            target_stem("riscv64imac-unknown-none-elf", "x"),
            "riscv64imac-unknown-none-elf"
        );
        assert_eq!(target_stem("", "fallback.json"), "fallback");
    }

    #[test]
    fn rustc_pin_check_names_versions_and_install_command() {
        assert!(check_rustc_pin("1.85.0", "rustc 1.85.0 (hash 2025-01-01)").is_ok());
        let err = check_rustc_pin("1.85.0", "rustc 1.86.0 (hash 2025-01-01)").unwrap_err();
        assert!(err.contains("requires 1.85.0"), "{err}");
        assert!(err.contains("1.86.0"), "{err}");
        assert!(err.contains("rustup toolchain install 1.85.0"), "{err}");
        let err = check_rustc_pin("1.85.0", "garbage").unwrap_err();
        assert!(err.contains("cannot read a version"), "{err}");
    }

    /// The live gate: probe this machine's rustc (dynamically — never hard
    /// -code a version), pin it exactly, then demand a mismatching bump.
    #[test]
    fn rustc_pin_probe_accepts_local_and_rejects_bumped_version() {
        let line = rustc_version().expect("rustc --version runs");
        let local = version_segment(&line).expect("version segment").to_string();
        // The pin must be exact major.minor.patch — the local one is.
        assert_eq!(local.split('.').count(), 3, "local rustc {local}");
        assert!(check_rustc_pin(&local, &line).is_ok());
        // Probing under RUSTUP_TOOLCHAIN=<local> (the installed default)
        // finds the same toolchain.
        let pinned = tool_version("FITSHC_RUSTC", "rustc", Some(&local))
            .expect("probing the installed toolchain works");
        assert!(check_rustc_pin(&local, &pinned).is_ok());
        // A bumped patch version is refused with all three facts.
        let mut parts = local.split('.').map(str::to_string).collect::<Vec<_>>();
        let patch = parts[2].parse::<u32>().unwrap();
        parts[2] = (patch + 1).to_string();
        let bumped = parts.join(".");
        let err = check_rustc_pin(&bumped, &line).unwrap_err();
        assert!(err.contains(&format!("requires {bumped}")), "{err}");
        assert!(err.contains(&local), "{err}");
        assert!(
            err.contains(&format!("rustup toolchain install {bumped}")),
            "{err}"
        );
    }

    #[test]
    fn scan_kernel_dir_finds_nested_rs_only() {
        let dir = std::env::temp_dir().join(format!("fitshc-scantest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("hash.rs"), b"").unwrap();
        std::fs::write(dir.join("sub/helpers.rs"), b"").unwrap();
        std::fs::write(dir.join(".git/x.rs"), b"").unwrap();
        std::fs::write(dir.join("target/y.rs"), b"").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        let found = scan_kernel_dir(&dir);
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"hash.rs".to_string()));
        assert!(names.contains(&"helpers.rs".to_string()));
        assert!(!names.iter().any(|n| n == "x.rs" || n == "y.rs"));
    }

    // ---- B1 cache gate: the FITSHC_NO_CACHE value set, the shared-entry
    // hit path and the private rebuild faces. ONE test: it is this
    // process's sole FITSHC_NO_CACHE mutator and the only test that runs
    // builds (which read the variable), so the ambient-env race the SAFETY
    // comments below name is closed by construction.

    /// A plain-Rust kernel with only lexer-friendly tokens (no `#`, no
    /// `..` — the file is scanned for its `// fitshc:` header) on the
    /// builtin-target profile (`rv64imc`, non-strict — no build-std), so
    /// the probe build compiles just the wrapper crate.
    const CACHE_PROBE_KERNEL: &str = "\
// fitshc: profile = rv64imc
pub fn kernel(input: &[u8], out: &mut [u8]) -> usize {
    let n = if input.len() < out.len() { input.len() } else { out.len() };
    let mut i = 0;
    while i < n {
        out[i] = input[i];
        i += 1;
    }
    n
}
";

    /// The build cap the real kernel path uses (`format_space_cap`):
    /// engine-max memory, u16 IO ceilings.
    fn probe_cap() -> SpaceCap {
        let mut cap = SpaceCap::new(0);
        cap.calc_mem_kib_max = crate::vm::calc::container::CALC_MEM_KIB_ENGINE_MAX;
        cap.calc_image_max = u16::MAX as usize;
        cap.call_data_size = u16::MAX as usize;
        cap.value_size = u16::MAX as usize;
        cap
    }

    fn probe_request<'a>(
        src: &'a Path,
        cap: &'a SpaceCap,
        meta: &'a KernelMeta,
        cache_root: Option<PathBuf>,
        no_cache: bool,
    ) -> KernelBuildRequest<'a> {
        KernelBuildRequest {
            name: "kernel",
            source_path: src,
            meta,
            has_input: true,
            cap,
            strict: false,
            cache_root,
            no_cache,
            rustc_pin: None,
            versions: None,
        }
    }

    #[test]
    fn cache_gate_env_values_second_build_hits_and_flag_rebuilds_privately() {
        // The env value set (the `--no-cache` twin): exactly the truthy
        // spellings gate, everything else (incl. `0`/`false`/empty) does
        // not — and an unset variable leaves the shared cache on.
        let meta = KernelMeta {
            profile: ProfileName::Rv64imc,
            ..KernelMeta::default()
        };
        assert!(!no_cache_value(None), "unset must keep the cache on");
        for v in ["1", "true", "TRUE", "yes", "YES", " true "] {
            assert!(no_cache_value(Some(v)), "truthy {v:?} must gate");
        }
        for v in ["0", "false", "", "True", "Yes", "on", "  "] {
            assert!(!no_cache_value(Some(v)), "non-truthy {v:?} must not gate");
        }

        // One real build trio over one cache root: cold miss publishes the
        // entry, the second build hits it byte-identically, and the
        // `--no-cache` flag rebuilds in a private throwaway tree (no hit,
        // nothing published — the env gate rides the same branch).
        let root = std::env::temp_dir().join(format!("fitshc-b1-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let src_dir = std::env::temp_dir().join(format!("fitshc-b1-src-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&src_dir);
        std::fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("kernel.rs");
        std::fs::write(&src, CACHE_PROBE_KERNEL).unwrap();
        let cap = probe_cap();

        let first = probe_request(&src, &cap, &meta, Some(root.clone()), false)
            .build()
            .expect("cold kernel build runs");
        assert!(!first.cache_hit, "cold build must miss");
        assert!(first.build_dir_retained, "the entry is published");
        let entry = root.join(format!("k-{}", first.cache_key));
        assert!(entry.join("out").join("cache.key").is_file());
        assert!(entry.join("out").join("deps.json").is_file());
        assert!(entry.join("out").join("kernel.hcf1").is_file());
        assert!(
            root.join("target").is_dir(),
            "shared target dir lives in the cache root"
        );

        let second = probe_request(&src, &cap, &meta, Some(root.clone()), false)
            .build()
            .expect("warm kernel build runs");
        assert!(
            second.cache_hit,
            "the second build must hit the shared entry"
        );
        assert_eq!(
            second.elf_sha256, first.elf_sha256,
            "hit returns the stored image"
        );
        assert!(!first.deps.is_empty());
        assert_eq!(
            second.deps, first.deps,
            "warm builds retain the full manifest"
        );
        assert_eq!(second.cache_key, first.cache_key);
        assert_eq!(
            second.build_dir, entry,
            "the hit resolves to the shared entry"
        );

        let flagged = probe_request(&src, &cap, &meta, Some(root.clone()), true)
            .build()
            .expect("no-cache build runs");
        assert!(
            !flagged.cache_hit,
            "--no-cache must not read the shared entry"
        );
        assert!(
            !flagged.build_dir_retained,
            "--no-cache keeps a private throwaway tree"
        );
        assert_ne!(
            flagged.build_dir, entry,
            "the private build never resolves to the shared entry"
        );
        assert!(
            flagged.build_dir.starts_with(std::env::temp_dir()),
            "the throwaway tree lives under the system temp dir"
        );

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&src_dir);
    }
}
