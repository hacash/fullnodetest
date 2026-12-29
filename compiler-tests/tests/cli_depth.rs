#![cfg(feature = "cli")]

use std::{fs, process::Command};

#[test]
fn parser_guard_is_reached_before_native_stack_exhaustion() {
    let dir = tempfile::tempdir().unwrap();
    for (depth, expected) in [(512, 0), (768, 1)] {
        let expr = format!("{}x{}", "(".repeat(depth), ")".repeat(depth));
        fs::write(
            dir.path().join("Deep.fitsh"),
            format!(
                "pragma fitsh 1.0.0\ncontract Deep {{\n    function external ping(x: u64) -> u64 {{\n        return {expr}\n    }}\n}}\n"
            ),
        )
        .unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(["--address-policy", "35:0:1:5"])
            .current_dir(dir.path())
            .args(["build", "Deep.fitsh"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(expected), "depth {depth}: {err}");
        if expected != 0 {
            assert!(
                err.starts_with("fitshc: ") && err.contains("depth"),
                "{err}"
            );
        }
    }
}

#[test]
fn cli_requires_explicit_admitted_versions() {
    for args in [
        vec!["build"],
        vec!["--address-policy", "35:0:1:3", "build"],
        vec!["--address-policy", "35", "build"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("address"));
    }
}

#[test]
fn custom_chain_scaffolds_compile_and_execute() {
    for kind in ["contract", "lockscript"] {
        let dir = tempfile::tempdir().unwrap();
        for args in [
            &["init", "--kind", kind][..],
            &["build"],
            &["test", "--locked"],
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
                .args(["--address-policy", "896:7:8:9"])
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{kind} {args:?}: {} {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}
