//! Shared fitsh source fixtures and helpers: pragma normalization
//! (`use pragma 0.1.0` -> `pragma fitsh 1.0.0`), the `simple_contract` /
//! `storage_contract` templates (extra ops wrapped in a ready-made
//! storage get/set/del surface) and `ContractSource` factories. The domain
//! suites (`opcodes`, `permissions`, `defi`, `privacy`, `fact_hacash`) are
//! re-exported flat so the pre-split aggregation surface is unchanged.
//!
//! These are test fixtures, not deployment logic: compilation and
//! deployment semantics live in `runner/compile.rs` and `runner/deploy.rs`.

use super::types::ContractSource;

// Domain part modules (structure split IMPC-S1): the former monolithic
// contracts.rs body was grouped by domain — `opcodes` (VM/opcode/language
// generators + VM surface suites), `permissions` (permit/call-permission
// generators + suites), `defi` (protocol suites) and `privacy` (privacy
// suites). The re-exports below preserve the pre-split aggregation surface
// unchanged: every name stays reachable flat through this module.
pub mod defi;
pub mod fact_hacash;
pub mod opcodes;
pub mod permissions;
pub mod privacy;

#[allow(unused_imports)]
pub use defi::*;
#[allow(unused_imports)]
pub use opcodes::*;
#[allow(unused_imports)]
pub use permissions::*;
#[allow(unused_imports)]
pub use privacy::{
    privacy_commit_reveal_contract, privacy_merkle_registry_contract,
    privacy_nullifier_registry_contract, privacy_private_voting_contract,
    privacy_sealed_bid_contract, privacy_selective_disclosure_contract,
    privacy_stealth_registry_contract, privacy_voucher_core_contract,
    privacy_voucher_pool_a_contract, privacy_voucher_pool_b_contract,
    privacy_voucher_template_contract,
};

pub fn normalize_fitsh_source(source: &str) -> String {
    source
        .trim_start()
        .replacen("use pragma 0.1.0", "pragma fitsh 1.0.0", 1)
}

pub fn simple_contract(name: &str, body: &str) -> String {
    format!(
        r#"
pragma fitsh 1.0.0

contract {} {{
    {}
}}
"#,
        name, body
    )
}

pub fn storage_contract(name: &str, storage_ops: &str) -> String {
    let contract_name = if name.is_empty() { "StorageTest" } else { name };
    format!(
        r#"
pragma fitsh 1.0.0

contract {} {{
    function external ircode set_value(key: bytes, value: bytes) -> u32 {{
        var __sv_1_k = key
        var __sv_1_v = value
        var __sv_1_old = storage_load(__sv_1_k)
        if __sv_1_old is nil {{
            storage_new(__sv_1_k, __sv_1_v, 100)
        }} else {{
            storage_edit(__sv_1_k, __sv_1_v)
        }}
        return 0
    }}
    
    function external ircode get_value(key: bytes) -> bytes {{
        var v = storage_load(key)
        if v is nil {{
            return ""
        }}
        return v
    }}
    
    function external ircode get_value_missing() -> bytes {{
        var v = storage_load("__nonexistent_key__")
        if v is nil {{
            return ""
        }}
        return v
    }}
    
    function external ircode del_value(key: bytes) -> u32 {{
        storage_del(key)
        return 0
    }}
    
    {}
}}
"#,
        contract_name, storage_ops
    )
}

pub fn make_contract_source(name: &str, code: &str) -> ContractSource {
    ContractSource::new(name, code)
}
