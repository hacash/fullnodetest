//! Independent execution enum using the exact action definition used by
//! derived-wallet. Its additional action writes a public marker to state.
use derived_actions::LocalAction;
pub use derived_actions::CHAIN_ID;

hacash_params::mainnet_actions! {
    bind: hvm::bind_actions,
    enum: Action,
    bindings: LocalBinding,
    tx_ext: hvm::HvmTx,
    host: true,
    exec_params: protocol::exec::exec_params,
    exec: { HacdMint = mainnet::execute_hacd_mint },
    items: { action LocalAction },
}

mainnet::bind_hacd_mint!(Action);
pub type Engine = mainnet::DerivedEngine<Action>;
pub type Config = fullnode::DerivedConfig<Engine>;

#[path = "../../preset.rs"]
mod preset;
pub use preset::{genesis_block, make_engine, run};

const _: () = hvm::hosts::assert_hosts(Action::HOST_ACTIONS);
