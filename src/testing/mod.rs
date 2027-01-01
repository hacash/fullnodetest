//! Test-harness root: wires the runner, registry, types, results and
//! fixture helpers together behind one flat `testing::*` surface.
//!
//! Submodules: `runner` (the `TestRunner` facade plus its `runner/` part
//! modules), `registry` (`TestCase` trait, `TestRegistry`, `test_case!`),
//! `types` (metadata, step DSL, assertions, per-test context), `result`
//! (reports/statistics), `contracts` (fitsh source fixtures and domain
//! suites), `diamonds` (genesis diamond-name pool) and
//! `vm_exec` (in-process VM entries used by unit tests).

pub mod contracts;
pub mod diamonds;
pub mod registry;
pub mod result;
pub mod runner;
pub mod types;
pub mod vm_exec;

pub use contracts::*;
pub use registry::*;
pub use result::*;
pub use runner::*;
pub use types::*;

/// Retain the original HTTP query assertions for API compatibility checks.
pub fn keep_sandbox() -> bool {
    std::env::var("FULLNODETEST_KEEP_SANDBOX").as_deref() == Ok("1")
}
