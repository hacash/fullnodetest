// Test library for fullnode: in-process integration tests + simulated-chain automation tests.

pub mod automation;
pub mod deploy;
pub mod mining;
pub mod minter;
pub mod testing;
pub mod tests;
pub mod web;

include!("./test.rs");
include!("./fullnode.rs");
pub mod wire;
