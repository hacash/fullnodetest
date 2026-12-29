//! Regenerate the complete Hacash action set outside the original crate.
pub const CHAIN_ID: u32 = 7718;

hacash_params::mainnet_actions! {
    bind: hvm::bind_actions,
    enum: Action,
    bindings: MirrorBinding,
    tx_ext: hvm::HvmTx,
    host: true,
    exec_params: protocol::exec::exec_params,
    exec: { HacdMint = mainnet::execute_hacd_mint },
}

mainnet::bind_hacd_mint!(Action);
pub type Engine = mainnet::DerivedEngine<Action>;
pub type Config = fullnode::DerivedConfig<Engine>;

#[path = "../../preset.rs"]
mod preset;
pub use preset::{genesis_block, make_engine, run};

const _: () = hvm::hosts::assert_hosts(Action::HOST_ACTIONS);
