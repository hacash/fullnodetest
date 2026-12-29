#[cfg(test)]
mod burn_command_tests {
    use super::*;
    use serde_json::Value;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fitshc-burn-cmd-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    const SRC: &str = r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 200
    library [Callee]
    function external f(a: u64) -> u64 {
        var t = 0
        if a > X { t = X + a } else { t = a - 1 }
        return t + X
    }
}
"#;

    fn variant_src(x: &str, addr: &str) -> String {
        SRC.replace("const X: u64 = 200", &format!("const X: u64 = {x}"))
            .replace("library [Callee]", &format!("library [Callee: {addr}]"))
    }

    /// The task-12 face end to end: `fitshc burn C@prod` writes ONLY
    /// `<target>/<flavor>/C@prod.code` (no contractmap, no build.json) and
    /// the bytes equal the variant-source `fitshc build` (the differential
    /// law through the CLI surface).
    #[test]
    fn burn_writes_the_instance_code_equal_to_the_variant_build() {
        let dir = scratch("code");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(&var, variant_src("5", "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS")).unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@prod",
                "--const",
                "X=5",
                "--addr",
                "Callee=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("burn succeeds");
        let burned = std::fs::read(tgt.join("release").join("C@prod.code")).unwrap();
        assert!(!burned.is_empty());
        // ONLY the instance artifact — no side products.
        assert!(
            !tgt.join("release").join("C@prod.contractmap.json").exists(),
            "no contractmap for a burn instance"
        );
        assert!(
            !tgt.join("release").join("C@prod.build.json").exists(),
            "no build.json for a burn instance (the record prints to stdout)"
        );
        // The variant-source build lands on the same bytes.
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "burn C@prod == the variant build");
    }

    /// A lockscript instance writes `.lockscript` — the burned merkle equals
    /// the variant source's build.
    #[test]
    fn burn_writes_the_lockscript_instance() {
        const LKS: &str = r#"pragma fitsh 1.0.0
lockscript lks {
    const K: u64 = 200
    library [Dep]
    function claim(w: bytes, kind: u16, to: address, sat) {
        require 1, kind == K
        require 1, sat <= 100
        codecall Dep.guard
        end
    }
}
"#;
        let dir = scratch("lks");
        let src = dir.join("lks.fitsh");
        std::fs::write(&src, LKS).unwrap();
        let var = dir.join("lksvar.fitsh");
        std::fs::write(
            &var,
            LKS.replace("const K: u64 = 200", "const K: u64 = 9")
                .replace(
                    "library [Dep]",
                    "library [Dep: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
                ),
        )
        .unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "lks@p2",
                "--const",
                "K=9",
                "--addr",
                "Dep=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("lockscript burn succeeds");
        let burned = std::fs::read(tgt.join("release").join("lks@p2.lockscript")).unwrap();
        // D7 ruling (2026-12-07): the instance also writes the manifest
        // (unit-named + address-named) so `unlock --unit u@i` can read it.
        let manifest = tgt.join("release").join("lks@p2.lockscript.json");
        let text = std::fs::read_to_string(&manifest).expect("instance manifest");
        let doc: Value = serde_json::from_str(&text).expect("manifest JSON");
        let addr = doc["address"].as_str().expect("manifest address");
        assert!(
            tgt.join("release")
                .join(format!("{addr}.lockscript.json"))
                .exists(),
            "the address-named manifest archive is written too"
        );
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("lks.lockscript")).unwrap();
        assert_eq!(
            burned, plain,
            "the burned lockscript equals the variant build"
        );
    }

    /// D6 ruling: the persisted record carries the source hash, the compiler
    /// version and the REQUESTED binding face, and `verify` parses it back
    /// through the ONE override grammar.
    #[test]
    fn record_roundtrips_the_requested_bindings() {
        let rec = fitshc::burn_wire::BurnRecord {
            unit: "C@i".to_string(),
            template_sha256: "aa".repeat(32),
            relocation_sha256: "bb".repeat(32),
            source_sha256: "dd".repeat(32),
            bindings: vec![
                (
                    "Dup".to_string(),
                    "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS".to_string(),
                ),
                ("X".to_string(), "7".to_string()),
            ],
            output_sha256: "cc".repeat(32),
            recompiled: true,
            reason: Some("binding 'U' hits a non-burnable value slot".to_string()),
        };
        let text = serde_json::to_string_pretty(&rec.to_json()).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["fitshc"], env!("CARGO_PKG_VERSION"));
        assert_eq!(doc["source_sha256"], "dd".repeat(32));
        let (consts, addrs) =
            super::record_bindings_from_json("t", &text, &crate::test_address_policy()).unwrap();
        assert_eq!(addrs.len(), 1);
        assert_eq!(addrs[0].0, "Dup");
        assert_eq!(
            consts
                .iter()
                .find(|(n, _)| n == "X")
                .map(|(_, v)| format!("{v:?}")),
            Some("Int(7)".to_string())
        );
    }

    /// The binding chain folds fitsh.toml < --state < --const/--addr: the
    /// state layer alone lands the same bytes as the variant build, and the
    /// CLI layer overrides it.
    #[test]
    fn burn_folds_the_state_layer_into_the_chain() {
        let dir = scratch("state");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(&var, variant_src("5", "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS")).unwrap();
        let state = dir.join("state.json");
        std::fs::write(
            &state,
            r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": {},
    "const": { "X": 5 },
    "addr": { "Callee": "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS" }
}"#,
        )
        .unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@st",
                "--state",
                state.to_str().unwrap(),
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("state-layer burn succeeds");
        let burned = std::fs::read(tgt.join("release").join("C@st.code")).unwrap();
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "the state layer rides the chain");
    }

    /// A binding that cannot burn marks the output: the command still
    /// succeeds (the artifact comes from the recompile), and the bytes equal
    /// the variant build.
    #[test]
    fn burn_marks_the_recompile_fallback_face() {
        const UNTYPED: &str = r#"pragma fitsh 1.0.0
contract C {
    const X = 200
    function external f(a: u64) -> u64 { return a + X }
}
"#;
        let dir = scratch("fallback");
        let src = dir.join("u.fitsh");
        std::fs::write(&src, UNTYPED).unwrap();
        let var = dir.join("uvar.fitsh");
        std::fs::write(&var, UNTYPED.replace("const X = 200", "const X = 7")).unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@fb",
                "--const",
                "X=7",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("the fallback still serves an artifact");
        let burned = std::fs::read(tgt.join("release").join("C@fb.code")).unwrap();
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "the fallback equals the variant build");
    }

    /// An unbound bare-name address slot has no source default: the build
    /// law refuses here too — no placeholder instance ships.
    #[test]
    fn burn_refuses_an_unbound_address_slot() {
        let dir = scratch("unbound");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let tgt = dir.join("tgt");
        let err = cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@bad",
                "--const",
                "X=5",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("unbound address slot must fail");
        assert!(err.contains("unbound address slot"), "{err}");
        assert!(
            !tgt.join("release").join("C@bad.code").exists(),
            "no artifact ships"
        );
    }

    /// The instance spec is directed: `--unit` without `@instance` fails
    /// before anything compiles.
    #[test]
    fn burn_requires_the_instance_spec() {
        let dir = scratch("spec");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let err = cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C",
                "--target",
                &dir.join("tgt").display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("a bare --unit must fail");
        assert!(err.contains("Unit@instance"), "{err}");
        let err = cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@a@b",
                "--target",
                &dir.join("tgt").display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("a double-@ spec must fail");
        assert!(err.contains("Unit@instance"), "{err}");
    }

    /// The unified unbound-address-slot gate (fsr/c9d), lockscript face: a
    /// name-only lib slot with no chain binding refuses — no placeholder
    /// instance ships (the contract lane's law, one gate over both lanes'
    /// default_addr faces).
    #[test]
    fn burn_refuses_an_unbound_lockscript_lib_slot() {
        const LKS: &str = r#"pragma fitsh 1.0.0
lockscript lks {
    const K: u64 = 200
    library [Dep]
    function claim(w: bytes, kind: u16, to: address, sat) {
        require 1, kind == K
        require 1, sat <= 100
        codecall Dep.guard
        end
    }
}
"#;
        let dir = scratch("lks-unbound");
        let src = dir.join("lks.fitsh");
        std::fs::write(&src, LKS).unwrap();
        let tgt = dir.join("tgt");
        let err = cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "lks@bad",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("the unbound lib slot must fail");
        assert!(err.contains("unbound address slot(s) [Dep]"), "{err}");
        assert!(
            !tgt.join("release").join("lks@bad.lockscript").exists(),
            "no artifact ships"
        );
        // An INLINE lib slot carries its source default: no binding needed,
        // the burn serves the pristine template face.
        let inline = LKS.replace(
            "library [Dep]",
            "library [Dep: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
        );
        let src_i = dir.join("lksi.fitsh");
        std::fs::write(&src_i, inline).unwrap();
        cmd_burn(
            &args(&[
                src_i.to_str().unwrap(),
                "--unit",
                "lks@inline",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("an inline lib slot needs no binding");
        assert!(tgt.join("release").join("lks@inline.lockscript").exists());
    }

    /// B1 (fsr/c9d): bindings that hit NO slot of the unit serve the
    /// pristine template with a REAL record (the empty-hash placeholder
    /// used to panic the lock-line printer after the artifact committed).
    #[test]
    fn burn_zero_binding_serves_the_pristine_template_with_a_record() {
        let dir = scratch("zero-hit");
        let src = dir.join("c.fitsh");
        let tgt = dir.join("tgt");
        // Chain that misses entirely (no slots named Q on this unit) AND a
        // unit whose only address slot is inline — no panic, exit ok.
        let inline_src = SRC.replace(
            "library [Callee]",
            "library [Callee: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
        );
        std::fs::write(&src, &inline_src).unwrap();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@quiet",
                "--const",
                "Q=1",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the zero-hit burn serves the template face");
        let burned = std::fs::read(tgt.join("release").join("C@quiet.code")).unwrap();
        // The pristine template equals the no-bindings build of the source.
        let plain_dir = dir.join("plain");
        std::fs::write(dir.join("plain.fitsh"), &inline_src).unwrap();
        super::build::cmd_build(
            &args(&[
                dir.join("plain.fitsh").to_str().unwrap(),
                "--target",
                &plain_dir.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("plain build");
        let plain = std::fs::read(plain_dir.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "the zero-hit artifact is the template");
    }

    /// The definition-dependency gate through the CLI (fsr/c9d): binding the
    /// fold source takes the recompile fallback whose bytes equal the
    /// variant build (the pre-fix face silently burned a stale fold).
    #[test]
    fn burn_definition_dependent_const_recompiles_to_the_same_bytes() {
        const DEP: &str = r#"pragma fitsh 1.0.0
contract C {
    const A: u64 = 3
    const B: u64 = A + 1
    function external f(a: u64) -> u64 {
        return a + A + B
    }
}
"#;
        let dir = scratch("def-dep");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, DEP).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(&var, DEP.replace("const A: u64 = 3", "const A: u64 = 5")).unwrap();
        let tgt = dir.join("tgt");
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@dep",
                "--const",
                "A=5",
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("the fallback serves an artifact");
        let burned = std::fs::read(tgt.join("release").join("C@dep.code")).unwrap();
        super::build::cmd_build(
            &args(&[
                var.to_str().unwrap(),
                "--target",
                &tgt.display().to_string(),
            ]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(burned, plain, "the recompile fallback equals the variant");
    }

    /// fsr/c9d review D1(b): an Address value riding the CONST chain
    /// (`--const Callee=<contract addr>`) binds the address slot through the
    /// value road — the unified table. No "unbound address slot" refusal,
    /// and the bytes equal the variant inline build.
    #[test]
    fn burn_const_address_binds_the_address_slot() {
        let dir = scratch("unified-addr");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(&var, variant_src("5", "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS")).unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@u",
                "--const",
                "X=5",
                "--const",
                "Callee=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("the --const address value binds the address slot");
        let burned = std::fs::read(tgt.join("release").join("C@u.code")).unwrap();
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(
            burned, plain,
            "the value-road address binding equals the variant build"
        );
    }

    /// fsr/c9d review D4: the burn record persists as
    /// `<unit>@<instance>.burn.json` next to the artifact — output hash,
    /// burned|recompiled face, resolved bindings. A fallback marks itself in
    /// the FILE (the stderr warning is transient).
    #[test]
    fn burn_record_persists_next_to_the_artifact() {
        let dir = scratch("record-file");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@p",
                "--const",
                "X=5",
                "--addr",
                "Callee=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("the burn succeeds");
        let burned = std::fs::read(tgt.join("release").join("C@p.code")).unwrap();
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("C@p.burn.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            doc.get("output_sha256").and_then(|v| v.as_str()),
            Some(&fitshc::burn_wire::sha256_hex(&burned)[..]),
            "the record's output hash is the artifact's"
        );
        assert_eq!(doc.get("recompiled").and_then(|v| v.as_bool()), Some(false));
        let bindings = doc.get("bindings").and_then(|v| v.as_array()).unwrap();
        assert!(
            bindings
                .iter()
                .any(|b| b.get("name").and_then(|v| v.as_str()) == Some("X"))
        );
        assert!(
            bindings
                .iter()
                .any(|b| b.get("name").and_then(|v| v.as_str()) == Some("Callee")),
            "the record renders the address binding too"
        );
        // The fallback face: the FILE says recompiled (the stderr warning
        // alone used to be the only trace).
        const UNTYPED: &str = r#"pragma fitsh 1.0.0
contract C {
    const X = 200
    function external f(a: u64) -> u64 { return a + X }
}
"#;
        let src_u = dir.join("u.fitsh");
        std::fs::write(&src_u, UNTYPED).unwrap();
        cmd_burn(
            &args(&[
                src_u.to_str().unwrap(),
                "--unit",
                "C@fb",
                "--const",
                "X=7",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("the fallback serves");
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("C@fb.burn.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            doc.get("recompiled").and_then(|v| v.as_bool()),
            Some(true),
            "the persisted record marks the recompile face"
        );
        // fsr/c9d review P3: the reason rides the persisted record too (the
        // stderr warning alone used to be the only trace of WHY).
        assert!(
            doc.get("reason")
                .map(|r| r.is_string() && r.as_str().map(|s| !s.is_empty()).unwrap_or(false))
                .unwrap_or(false),
            "the persisted record carries the fallback reason: {doc}"
        );
    }

    /// fsr/c9d review D5: `--require-burn` refuses the recompile fallback,
    /// the zero-hit pristine-template face and unmatched bindings — no
    /// artifact ships; the happy path still burns.
    #[test]
    fn require_burn_refuses_fallback_zero_hit_and_unmatched() {
        const UNTYPED: &str = r#"pragma fitsh 1.0.0
contract C {
    const X = 200
    function external f(a: u64) -> u64 { return a + X }
}
"#;
        let dir = scratch("require-burn");
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        // Fallback face.
        let src_u = dir.join("u.fitsh");
        std::fs::write(&src_u, UNTYPED).unwrap();
        let err = cmd_burn(
            &args(&[
                src_u.to_str().unwrap(),
                "--unit",
                "C@fb",
                "--const",
                "X=7",
                "--require-burn",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("--require-burn refuses the fallback");
        assert!(err.contains("--require-burn"), "{err}");
        assert!(!tgt.join("release").join("C@fb.code").exists());
        // Zero-hit face (the slot set is inline; Q misses entirely) — the
        // unmatched gate catches it before the burn law runs, so the
        // refusal names the binding.
        let src_i = dir.join("ci.fitsh");
        std::fs::write(
            &src_i,
            SRC.replace(
                "library [Callee]",
                "library [Callee: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
            ),
        )
        .unwrap();
        let err = cmd_burn(
            &args(&[
                src_i.to_str().unwrap(),
                "--unit",
                "C@zero",
                "--const",
                "Q=1",
                "--require-burn",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("--require-burn refuses the zero-hit face");
        assert!(err.contains("hit no slot"), "{err}");
        assert!(!tgt.join("release").join("C@zero.code").exists());
        // Unmatched binding.
        let err = cmd_burn(
            &args(&[
                src_i.to_str().unwrap(),
                "--unit",
                "C@miss",
                "--addr",
                "Ghost=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--require-burn",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("--require-burn refuses unmatched bindings");
        assert!(err.contains("hit no slot"), "{err}");
        // The happy path still burns under the flag.
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@ok",
                "--const",
                "X=5",
                "--addr",
                "Callee=emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
                "--require-burn",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("the happy path burns under --require-burn");
        assert!(tgt.join("release").join("C@ok.code").exists());
    }

    /// fsr/c9d review D6: the inline-spelling face is PER-UNIT. A later
    /// block's name-only re-declaration cannot erase an earlier inline
    /// default, and a later inline cannot fake one for an earlier name-only
    /// block (the file-level last-wins map used to ship a placeholder
    /// instance in exactly that direction).
    #[test]
    fn multi_block_inline_spelling_stays_per_unit() {
        const ORDER_A_FIRST: &str = r#"pragma fitsh 1.0.0
contract A {
    const KA: u64 = 1
    library [Dep: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]
    function external f(a: u64) -> u64 { return a + KA }
}
contract B {
    const KB: u64 = 2
    library [Dep]
    function external g(a: u64) -> u64 { return a + KB }
}
"#;
        let dir = scratch("per-unit-inline");
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        // Order 1: inline first, name-only second. A's own spelling is
        // inline — no --addr needed for A; B still refuses unbound.
        let src = dir.join("ab.fitsh");
        std::fs::write(&src, ORDER_A_FIRST).unwrap();
        cmd_burn(
            &args(&[src.to_str().unwrap(), "--unit", "A@i", "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("unit A's inline default survives unit B's name-only spelling");
        assert!(tgt.join("release").join("A@i.code").exists());
        let err = cmd_burn(
            &args(&[src.to_str().unwrap(), "--unit", "B@b", "--target", &target]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("unit B's name-only slot refuses unbound");
        assert!(err.contains("unbound address slot"), "{err}");
        // Order 2: name-only first, inline second. The dangerous direction:
        // the file-level map used to hand B a fake `default_addr` (its own
        // placeholder!) and SHIP the placeholder instance.
        let src2 = dir.join("ba.fitsh");
        std::fs::write(&src2, swap_block_order(ORDER_A_FIRST)).unwrap();
        let err = cmd_burn(
            &args(&[src2.to_str().unwrap(), "--unit", "B@b", "--target", &target]),
            &crate::test_address_policy(),
        )
        .err()
        .expect("the name-only first block refuses unbound even with a later inline");
        assert!(err.contains("unbound address slot"), "{err}");
    }

    /// fsr/c9d review D7(a): the instance label is strictly charset-bound
    /// (the spec names a file); the unit part stays path-safe.
    #[test]
    fn instance_spec_charset_is_directed() {
        let dir = scratch("spec-charset");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, SRC).unwrap();
        for bad in ["C@../evil", "C@a/b", "C@.hid", "C@x\\y"] {
            let err = cmd_burn(
                &args(&[
                    src.to_str().unwrap(),
                    "--unit",
                    bad,
                    "--target",
                    &dir.join("tgt").display().to_string(),
                ]),
                &crate::test_address_policy(),
            )
            .err()
            .expect("the spec's path structure must fail");
            assert!(
                err.contains("path separators")
                    || err.contains("must not start with")
                    || err.contains("charset"),
                "{bad}: {err}"
            );
        }
    }

    /// Swap the two contract blocks of [`ORDER_A_FIRST`] so the name-only
    /// block parses first (the D6 dangerous direction), keeping the pragma.
    fn swap_block_order(src: &str) -> String {
        let a_start = src.find("contract A {").unwrap();
        let b_start = src.find("contract B {").unwrap();
        let head = &src[..a_start];
        let block_a = &src[a_start..b_start];
        let block_b = &src[b_start..];
        format!("{head}{block_b}{block_a}")
    }

    /// fsr/c9d review D2 ruling (option c): the compiler never second-guesses
    /// the author — a binding that truncates at an `as u8` site BURNS (the
    /// former gate refused it into a recompile fallback that baked the same
    /// truncating bytes). The burned bytes equal the variant build, and the
    /// record says `burned`, not `recompiled`.
    #[test]
    fn truncating_cast_site_binding_burns_as_written() {
        const CAST_SRC: &str = r#"pragma fitsh 1.0.0
contract C {
    const X: u64 = 200
    function external f(a: u64) -> u64 {
        var t = X as u8
        return a + t as u64
    }
}
"#;
        let dir = scratch("cast-truncate");
        let src = dir.join("c.fitsh");
        std::fs::write(&src, CAST_SRC).unwrap();
        let var = dir.join("cvar.fitsh");
        std::fs::write(
            &var,
            CAST_SRC.replace("const X: u64 = 200", "const X: u64 = 300"),
        )
        .unwrap();
        let tgt = dir.join("tgt");
        let target = tgt.display().to_string();
        cmd_burn(
            &args(&[
                src.to_str().unwrap(),
                "--unit",
                "C@cut",
                "--const",
                "X=300",
                "--target",
                &target,
            ]),
            &crate::test_address_policy(),
        )
        .expect("a value that truncates at the as-u8 site burns as written");
        let burned = std::fs::read(tgt.join("release").join("C@cut.code")).unwrap();
        // The record says BURNED — the former gate would have marked a
        // recompile fallback here.
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(tgt.join("release").join("C@cut.burn.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(doc.get("recompiled").and_then(|v| v.as_bool()), Some(false));
        // And the bytes equal the variant build (the differential law).
        super::build::cmd_build(
            &args(&[var.to_str().unwrap(), "--target", &target]),
            &crate::test_address_policy(),
        )
        .expect("variant build");
        let plain = std::fs::read(tgt.join("release").join("C.code")).unwrap();
        assert_eq!(
            burned, plain,
            "the truncating burn equals the variant build"
        );
    }
}
