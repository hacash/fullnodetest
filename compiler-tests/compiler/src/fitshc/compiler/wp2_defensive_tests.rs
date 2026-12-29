//! Shared debug and release regions emit each warning only once.

#[test]
fn dual_pass_warnings_are_deduplicated() {
    // The patch-version warning fires on every pass (the pragma is in
    // both artifacts); the debug/release markers force pass 2 to run.
    let src = "pragma fitsh 1.0.7\ncontract C {\n    function f(x: u64) -> u64 {\n        debug log('d', x)\n        release x = x + 1\n        return x\n    }\n}\n";
    let (_, warnings) =
        crate::fitshc::compile_with_warnings(src, &crate::test_address_policy()).unwrap();
    let patch_warnings = warnings
        .iter()
        .filter(|w| w.contains("patch version"))
        .count();
    assert_eq!(
        patch_warnings, 1,
        "the dual-pass warning must be deduplicated: {warnings:?}"
    );
    assert!(!warnings.is_empty(), "the warning itself must survive");
}
