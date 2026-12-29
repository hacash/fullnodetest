//! Exercise static compilation and unsigned export without an execution backend.
#![cfg(all(feature = "build", feature = "deploy", not(feature = "online-quote")))]

use std::{fs, process::Command};

#[test]
fn offline_commands_require_a_configured_price() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(["--address-policy", "35:0:1:5"])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
    };
    let success = |args: &[&str]| {
        let output = run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let config =
        "[project]\nmain = \"App.fitsh\"\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\n";
    let source =
        "pragma fitsh 1.0.0\ncontract App { function external ping() -> u64 { return 1 } }\n";
    fs::write(root.join("fitsh.toml"), config).unwrap();
    fs::write(root.join("App.fitsh"), source).unwrap();
    success(&["build"]);
    let refused = run(&["deploy", "--unit", "App"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("protocol_cost"));
    let artifacts = root.join("target/release");
    assert!(!artifacts.join("App.tx").exists());
    fs::write(
        root.join("fitsh.toml"),
        format!("{config}protocol_cost = \"1h244\"\n"),
    )
    .unwrap();
    success(&["deploy", "--unit", "App"]);
    let deploy: serde_json::Value =
        serde_json::from_slice(&fs::read(artifacts.join("App.submit.json")).unwrap()).unwrap();
    assert_eq!(deploy["basis"], "protocol_cost");
    fs::copy(artifacts.join("App.code"), root.join("old.code")).unwrap();
    fs::write(
        root.join("App.fitsh"),
        source.replace("return 1", "return 2"),
    )
    .unwrap();
    success(&["build"]);
    success(&[
        "update",
        "--unit",
        "App",
        "--old",
        "old.code",
        "--to",
        deploy["address"].as_str().unwrap(),
    ]);
    assert!(
        !fs::read(artifacts.join("App.update.tx"))
            .unwrap()
            .is_empty()
    );
}
