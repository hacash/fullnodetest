//! Check all FitSH packages and the independent compatibility harness.

use std::path::Path;
use std::process::Command;

#[test]
fn fitshc_and_compat_are_rustfmt_clean() {
    let compat = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fitshc = compat.join("../../fitshc");
    // cargo fmt --all also walks path dependencies outside these repositories.
    for (root, packages) in [
        (
            fitshc.as_path(),
            &["fitshc", "fitsh-compiler", "fitsh-view", "devchain"][..],
        ),
        (compat, &["fitshc-tests"][..]),
    ] {
        let out = Command::new(env!("CARGO"))
            .arg("fmt")
            .args(packages.iter().flat_map(|pkg| ["--package", *pkg]))
            .arg("--check")
            .current_dir(root)
            .output()
            .unwrap_or_else(|e| panic!("cannot run cargo fmt in {}: {e}", root.display()));
        assert!(
            out.status.success(),
            "rustfmt check failed in {}:\n{}{}",
            root.display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
