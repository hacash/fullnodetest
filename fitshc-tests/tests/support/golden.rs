use std::process::Command;

/// Kernel images, compiler metadata and deployment costs are committed together.
/// Select their reference compiler only for this child process.
pub fn fitshc() -> Command {
    let toolchain = std::env::var("FITSHC_TEST_TOOLCHAIN").unwrap_or_else(|_| "1.92.0".into());
    let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"));
    child.args(["--address-policy", "35:0:1:5"]);
    child.env("RUSTUP_TOOLCHAIN", toolchain);
    child
}
