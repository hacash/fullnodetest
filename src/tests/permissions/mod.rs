pub mod abstract_call;
pub mod account_abstraction;
pub mod ast_actions;
pub mod call_chain_edges;
pub mod call_lookup_matrix;
pub mod call_perm;
pub mod call_permission_matrix;
pub mod defer_deep;
pub mod defer_perm;
pub mod effect_matrix;
pub mod exec_mode;
pub mod guard_actions;
pub mod intent_cross;
pub mod intent_perm;
pub mod nested_boundary;
pub mod out_probe;
pub mod p2sh;
pub mod state_access;
pub mod transfer_edges;
pub mod txn_order;
pub mod update_auth;
pub mod update_cache;

use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    exec_mode::register(registry);
    abstract_call::register(registry);
    account_abstraction::register(registry);
    state_access::register(registry);
    ast_actions::register(registry);
    nested_boundary::register(registry);
    p2sh::register(registry);
    call_perm::register(registry);
    call_lookup_matrix::register(registry);
    call_permission_matrix::register(registry);

    intent_perm::register(registry);
    defer_perm::register(registry);
    call_chain_edges::register(registry);
    guard_actions::register(registry);
    transfer_edges::register(registry);
    update_auth::register(registry);
    effect_matrix::register(registry);

    defer_deep::register(registry);
    intent_cross::register(registry);
    update_cache::register(registry);
    txn_order::register(registry);
    out_probe::register(registry);
}
