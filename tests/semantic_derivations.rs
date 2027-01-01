//! Run bounded arithmetic and graph predictions separately from the node.
//! The Python standard library supplies arbitrary precision integers.
#[test]
fn predictions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let status = std::process::Command::new("python3")
        .current_dir(root)
        .args(["-B", "tests/semantic/projections/run.py"])
        .env_remove("PYTHONOPTIMIZE")
        .status()
        .expect("python3 (3.10 or newer) is required for the independent projections");
    assert!(status.success(), "Unresolved projection discrepancy");
}
