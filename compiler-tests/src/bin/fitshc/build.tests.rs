#[cfg(test)]
mod burn_record_pin {
    use super::*;

    /// Plan task 10: the burn record's four hashes + resolved binding values
    /// land in build.json's `burn` section through the same writer the
    /// build loop uses.
    #[test]
    fn burn_record_writes_the_four_field_section() {
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-record-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let record = fitshc::burn_wire::BurnRecord {
            unit: "C".to_string(),
            template_sha256: "aa".repeat(32),
            relocation_sha256: "bb".repeat(32),
            source_sha256: "dd".repeat(32),
            bindings: vec![("X".to_string(), "5".to_string())],
            output_sha256: "cc".repeat(32),
            recompiled: false,
            reason: None,
        };
        let mut txn = fitshc::publish::Publish::new();
        write_build_json_staged(
            &mut txn,
            &dir,
            "C",
            &FitshToml::default(),
            &[],
            &[],
            b"artifact-bytes",
            None,
            false,
            false,
            false,
            false,
            fitshc::vm::lang::syntax::GuardLevel::L2,
            false,
            false,
            // No relocation section here (the pin targets the record).
            None,
            Some(&record),
        )
        .unwrap();
        txn.commit().unwrap();
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("C.build.json")).unwrap())
                .unwrap();
        let burn = doc.get("burn").expect("the burn section rides build.json");
        assert_eq!(burn.get("unit").and_then(|v| v.as_str()), Some("C"));
        assert_eq!(
            burn.get("template_sha256").and_then(|v| v.as_str()),
            Some(&"aa".repeat(32)[..])
        );
        assert_eq!(
            burn.get("relocation_sha256").and_then(|v| v.as_str()),
            Some(&"bb".repeat(32)[..])
        );
        assert_eq!(
            burn.get("output_sha256").and_then(|v| v.as_str()),
            Some(&"cc".repeat(32)[..])
        );
        assert_eq!(
            burn.get("recompiled").and_then(|v| v.as_bool()),
            Some(false)
        );
        let bindings = burn.get("bindings").and_then(|v| v.as_array()).unwrap();
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].get("name").and_then(|v| v.as_str()), Some("X"));
        assert_eq!(bindings[0].get("value").and_then(|v| v.as_str()), Some("5"));
    }
}

#[cfg(test)]
mod burn_loop_pin {
    use super::*;

    /// A build whose bindings BURN ships the template pass — the
    /// wire-B face declared the hand-off (`template_compile`) but never
    /// assigned it, so every burning build panicked at the take(). Pinned
    /// end to end: the burning build succeeds and its bytes equal the
    /// variant-source build (the differential law through the CLI surface).
    #[test]
    fn a_burning_build_ships_the_template_pass() {
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-burn-loop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("c.fitsh");
        std::fs::write(
            &src,
            r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 200
    function external f(a: u64) -> u64 {
        var t = 0
        if a > X { t = X + a } else { t = a - 1 }
        return t + X
    }
}
"#,
        )
        .unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(&var, SRC.replace("const X: u64 = 200", "const X: u64 = 5")).unwrap();
        let tgt = dir.join("tgt");
        cmd_build(
            &[
                src.display().to_string(),
                "--const".to_string(),
                "X=5".to_string(),
                "--target".to_string(),
                tgt.display().to_string(),
            ],
            &crate::test_address_policy(),
        )
        .expect("the burning build succeeds");
        let burned = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        // The variant build (same target dir) overwrites C.code with the
        // recompile's bytes — they must agree.
        cmd_build(
            &[
                var.display().to_string(),
                "--target".to_string(),
                tgt.display().to_string(),
            ],
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "the burned build equals the variant build");
    }

    const SRC: &str = r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 5
    function external f(a: u64) -> u64 {
        var t = 0
        if a > X { t = X + a } else { t = a - 1 }
        return t + X
    }
}
"#;
}

#[cfg(test)]
mod default_addr_face_pin {
    use super::*;

    fn face(tag: &str, src: &str) -> Value {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-build-addr-face-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("c.fitsh"), src).unwrap();
        std::fs::write(dir.join("fitsh.toml"), toml_of()).unwrap();
        cmd_build(
            &[
                dir.join("c.fitsh").display().to_string(),
                "--target".to_string(),
                dir.join("tgt").display().to_string(),
            ],
            &crate::test_address_policy(),
        )
        .expect("build succeeds");
        serde_json::from_str(
            &std::fs::read_to_string(dir.join("tgt").join("release").join("C.build.json")).unwrap(),
        )
        .unwrap()
    }

    fn toml_of() -> String {
        "[const]\nX = 5\n[addr]\nCallee = \"emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS\"\n".to_string()
    }

    const FACE_SRC: &str = r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 200
    library [Callee]
    function external f(a: u64) -> u64 { if a > X { return X } return a }
}
"#;

    fn callee_default(doc: &Value) -> &Value {
        doc.get("burn_relocation")
            .and_then(|r| r.get("addrs"))
            .and_then(|a| a.as_array())
            .and_then(|list| {
                list.iter()
                    .find(|a| a.get("name").and_then(|v| v.as_str()) == Some("Callee"))
            })
            .and_then(|a| a.get("default_addr"))
            .expect("the Callee addr face in build.json")
    }

    /// Negative pin: a NAME-ONLY `library [Callee]` records
    /// `default_addr: null` in build.json — the `[addr]` value that resolved
    /// it is a binding, not a default — and the burn record carries the
    /// resolved binding value (the [const] X=5 face).
    #[test]
    fn name_only_slot_records_null_default_and_the_bound_value() {
        let doc = face("name-only", FACE_SRC);
        assert!(
            callee_default(&doc).is_null(),
            "name-only default_addr must be null: {}",
            callee_default(&doc)
        );
        let bindings = doc
            .get("burn")
            .and_then(|b| b.get("bindings"))
            .and_then(|v| v.as_array())
            .expect("the burn record's bindings");
        assert!(
            bindings.iter().any(|b| {
                b.get("name").and_then(|v| v.as_str()) == Some("X")
                    && b.get("value").and_then(|v| v.as_str()) == Some("5")
            }),
            "the record carries the resolved binding value: {bindings:?}"
        );
    }

    /// Positive pin: an INLINE `library [Callee: <addr>]` records the
    /// address itself as the default.
    #[test]
    fn inline_slot_records_the_address_as_the_default() {
        let inline_src = FACE_SRC.replace(
            "library [Callee]",
            "library [Callee: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
        );
        let doc = face("inline", &inline_src);
        assert_eq!(
            callee_default(&doc).as_str(),
            Some("emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS"),
            "the inline address is the recorded default"
        );
    }
}

#[cfg(test)]
mod c9d_pins {
    use super::*;

    ///  (fsr/c9d): the build lane burns LOCKSCRIPTS too — one burn
    /// infrastructure. The burned merkle equals the variant-source build
    /// byte for byte (the differential law through the build CLI), and
    /// build.json's `burn` section marks the burned face.
    #[test]
    fn build_burns_the_lockscript_equal_to_the_variant() {
        const LKS: &str = r#"pragma fitsh 1.0.0
lockscript lks {
    const K: u64 = 200
    library [Dep: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]
    function claim(w: bytes, kind: u16, to: address, sat) {
        require 1, kind == K
        require 1, sat <= 100
        codecall Dep.guard
        end
    }
}
"#;
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-lks-burn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("lks.fitsh");
        std::fs::write(&src, LKS).unwrap();
        let var = dir.join("lksvar.fitsh");
        std::fs::write(&var, LKS.replace("const K: u64 = 200", "const K: u64 = 9")).unwrap();
        let tgt = dir.join("tgt");
        cmd_build(
            &args_of(&[
                src.to_str().unwrap(),
                "--const",
                "K=9",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the burning lockscript build succeeds");
        let burned = std::fs::read(tgt.join("release").join("lks.lockscript")).unwrap();
        // The record face: burned, real hashes, the resolved binding. Read
        // BEFORE the variant build below — a no-bindings build rewrites
        // build.json without a burn section.
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("lks.build.json")).unwrap(),
        )
        .unwrap();
        let burn = doc.get("burn").expect("the burn section rides build.json");
        assert_eq!(
            burn.get("recompiled").and_then(|v| v.as_bool()),
            Some(false)
        );
        assert_eq!(
            burn.get("output_sha256").and_then(|v| v.as_str()),
            Some(&fitshc::burn_wire::sha256_hex(&burned)[..])
        );
        cmd_build(
            &args_of(&[
                var.to_str().unwrap(),
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("lks.lockscript")).unwrap();
        assert_eq!(burned, plain, "the burned lockscript equals the variant");

        // The fallback face: an untyped const cannot burn — the warning
        // fires and the artifact equals the variant, with `recompiled`.
        const UNTYPED: &str = r#"pragma fitsh 1.0.0
lockscript lks {
    const K = 200
    function claim() {
        var g $20 = K
        end
    }
}
"#;
        let src_u = dir.join("lksu.fitsh");
        std::fs::write(&src_u, UNTYPED).unwrap();
        let var_u = dir.join("lksuvar.fitsh");
        std::fs::write(&var_u, UNTYPED.replace("const K = 200", "const K = 9")).unwrap();
        let tgt_u = dir.join("tgt_u");
        cmd_build(
            &args_of(&[
                src_u.to_str().unwrap(),
                "--const",
                "K=9",
                "--target",
                &tgt_u.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the fallback lockscript build succeeds");
        let plain_u = std::fs::read(tgt_u.join("release").join("lks.lockscript")).unwrap();
        // The recompiled face — read before the variant build overwrites
        // build.json (same trap as above).
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt_u.join("release").join("lks.build.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            doc.get("burn")
                .and_then(|b| b.get("recompiled"))
                .and_then(|v| v.as_bool()),
            Some(true),
            "the output says the artifact came from the recompile"
        );
        cmd_build(
            &args_of(&[
                var_u.to_str().unwrap(),
                "--target",
                &tgt_u.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let var_u_bytes = std::fs::read(tgt_u.join("release").join("lks.lockscript")).unwrap();
        assert_eq!(plain_u, var_u_bytes, "the fallback equals the variant");
    }

    /// unit bucketing through the build CLI (fsr/c9d): a multi-unit file
    /// builds each unit independently — the pre-bucketing face died with a
    /// "no code container (compiler bug)" error for any binding.
    #[test]
    fn build_multi_unit_file_burns_each_unit_independently() {
        const TWO: &str = r#"pragma fitsh 1.0.0
contract A {
    const X: u64 = 1
    function external f(a: u64) -> u64 { return a + X }
}
contract B {
    const Y: u64 = 2
    function external g(a: u64) -> u64 { return a * Y }
}
"#;
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-multi-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("multi.fitsh");
        std::fs::write(&src, TWO).unwrap();
        let var = dir.join("multivar.fitsh");
        std::fs::write(&var, TWO.replace("const X: u64 = 1", "const X: u64 = 5")).unwrap();
        let tgt = dir.join("tgt");
        // Unit A burns X=5 and equals the variant.
        cmd_build(
            &args_of(&[
                src.to_str().unwrap(),
                "--unit",
                "A",
                "--const",
                "X=5",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("unit A's burning build succeeds");
        let burned_a = std::fs::read(tgt.join("release").join("A.code")).unwrap();
        cmd_build(
            &args_of(&[
                var.to_str().unwrap(),
                "--unit",
                "A",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("variant A build");
        let plain_a = std::fs::read(tgt.join("release").join("A.code")).unwrap();
        assert_eq!(burned_a, plain_a, "A's burn equals its variant");
        // Unit B with the same chain: X is no slot of B — the artifact is
        // the plain compile (no chimera, no hard error).
        cmd_build(
            &args_of(&[
                src.to_str().unwrap(),
                "--unit",
                "B",
                "--const",
                "X=5",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("unit B's build succeeds");
        let burned_b = std::fs::read(tgt.join("release").join("B.code")).unwrap();
        cmd_build(
            &args_of(&[
                src.to_str().unwrap(),
                "--unit",
                "B",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("plain B build");
        let plain_b = std::fs::read(tgt.join("release").join("B.code")).unwrap();
        assert_eq!(burned_b, plain_b, "B stays byte-still under A's binding");
    }

    fn args_of(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }
}

#[cfg(test)]
mod unified_table_pins {
    //! fsr/c9d review D1(b) / D3(c) / D5: the unified binding table through
    //! the real build loop — the const chain's Address values bind address
    //! slots, the template pass bakes placeholder addresses (the burn
    //! rewrites them), and `--require-burn` refuses the recompile fallback.

    use super::*;

    fn args_of(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    const ADDR_SRC: &str = r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 200
    library [Callee]
    function external f(a: u64) -> u64 { if a > X { return X } return a }
}
"#;

    /// D1(b): an Address value riding the CONST chain (`[const]`/`--const`)
    /// binds the address slot through the value road — the unified table.
    /// The burned `.code` equals the variant inline build and the record
    /// renders the resolved address.
    #[test]
    fn const_chain_address_binds_the_address_slot() {
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-unified-addr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("fitsh.toml"),
            "[const]\nX = 5\nCallee = \"emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("c.fitsh"), ADDR_SRC).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(
            &var,
            ADDR_SRC
                .replace("const X: u64 = 200", "const X: u64 = 5")
                .replace(
                    "library [Callee]",
                    "library [Callee: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
                ),
        )
        .unwrap();
        let tgt = dir.join("tgt");
        cmd_build(
            &args_of(&[
                dir.join("c.fitsh").to_str().unwrap(),
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the unified-table build succeeds");
        let burned = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        // Read BEFORE the variant build overwrites build.json.
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("C.build.json")).unwrap(),
        )
        .unwrap();
        let bindings = doc
            .get("burn")
            .and_then(|b| b.get("bindings"))
            .and_then(|v| v.as_array())
            .expect("the burn record's bindings");
        assert!(
            bindings
                .iter()
                .any(|b| b.get("name").and_then(|v| v.as_str()) == Some("Callee")),
            "the record carries the address binding: {bindings:?}"
        );
        cmd_build(
            &args_of(&[
                var.to_str().unwrap(),
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(
            burned, plain,
            "the unified-table burn equals the variant build"
        );
    }

    /// D3(c): a name-only slot the chain cannot cover refuses the build —
    /// no placeholder instance ships (the task-12 build law, over the
    /// template's own `default_addr` face).
    #[test]
    fn unbound_name_only_slot_refuses_the_build() {
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-unbound-slot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fitsh.toml"), "[const]\nX = 5\n").unwrap();
        std::fs::write(dir.join("c.fitsh"), ADDR_SRC).unwrap();
        let err = cmd_build(
            &args_of(&[
                dir.join("c.fitsh").to_str().unwrap(),
                "--target",
                &dir.join("tgt").display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("the unbound slot refuses the build");
        assert!(err.contains("unbound address slot"), "{err}");
    }

    /// D3(c) multi-unit improvement: ANOTHER unit's unbound slot no longer
    /// blocks the build — the gate reads the TARGET unit's slots only.
    #[test]
    fn multi_unit_build_ignores_another_units_unbound_slot() {
        const TWO: &str = r#"pragma fitsh 1.0.0
contract A {
    const X: u64 = 1
    library [Dep]
    function external f(a: u64) -> u64 { return a + X }
}
contract B {
    const Y: u64 = 2
    function external g(a: u64) -> u64 { return a * Y }
}
"#;
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-multi-unbound-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("multi.fitsh"), TWO).unwrap();
        let tgt = dir.join("tgt");
        // Building B: A's `library [Dep]` is unbound, but the gate reads B's
        // slots — the build succeeds and B burns its own binding.
        cmd_build(
            &args_of(&[
                dir.join("multi.fitsh").to_str().unwrap(),
                "--unit",
                "B",
                "--const",
                "Y=9",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("unit B's build ignores unit A's unbound slot");
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("B.build.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            doc.get("burn")
                .and_then(|b| b.get("recompiled"))
                .and_then(|v| v.as_bool()),
            Some(false),
            "B's own binding burned"
        );
    }

    /// `--require-burn` refuses the recompile fallback — the untyped
    /// const cannot burn, so the command fails and ships nothing (without
    /// the flag the fallback serves the variant-equal artifact as before).
    #[test]
    fn require_burn_refuses_the_recompile_fallback() {
        const UNTYPED: &str = r#"pragma fitsh 1.0.0
contract C {
    const X = 200
    function external f(a: u64) -> u64 { return a + X }
}
"#;
        let dir =
            std::env::temp_dir().join(format!("fitshc-build-require-burn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("u.fitsh"), UNTYPED).unwrap();
        let tgt = dir.join("tgt");
        let err = cmd_build(
            &args_of(&[
                dir.join("u.fitsh").to_str().unwrap(),
                "--const",
                "X=7",
                "--require-burn",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("--require-burn refuses the fallback");
        assert!(err.contains("--require-burn"), "{err}");
        assert!(
            !tgt.join("release").join("C.code").exists(),
            "no artifact ships under --require-burn"
        );
        // Without the flag the fallback still serves (the task-8 law).
        cmd_build(
            &args_of(&[
                dir.join("u.fitsh").to_str().unwrap(),
                "--const",
                "X=7",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the fallback still serves without the flag");
        assert!(tgt.join("release").join("C.code").exists());
    }
}
