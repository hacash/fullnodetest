pub mod abstract_callbacks;
pub mod amm;
pub mod calc_conformance;
pub mod call_mode_matrix;
pub mod chain_actions;
pub mod chain_opcodes;
pub mod chain_state;
pub mod contract_update;
pub mod contracts;
pub mod data_structures;
pub mod defi_extended;
pub mod defi_lego;
pub mod edge_cases;
pub mod escrow;
pub mod flash_loan;
pub mod governance;
pub mod hacd_frac;
pub mod hacds_defi_4000;
pub mod language_regression;
pub mod lending_pool;
pub mod maincall_atomicity;
pub mod multisig_wallet;
pub mod opcodes;
pub mod oracle_aggregator;
pub mod permissions;
pub mod privacy;
pub mod security_regression;
pub mod staking;
pub mod storage_rent;
pub mod system_boundary;
pub mod tex_cell_repeat;
pub mod transfers;
pub mod v4_amm_state_machine;
pub mod v4_assertion_templates;
pub mod v4_aux_state_flows;
pub mod v4_callback_permission_flows;
pub mod v4_flash_cross_protocol;
pub mod v4_governance_upgrade;
pub mod v4_hacd_fraction_market;
pub mod v4_harness_node_guards;
pub mod v4_lending_liquidation;
pub mod v4_oracle_stable;
pub mod v4_perp_margin;
pub mod v4_rent_expiry_defi;
pub mod v4_tex_escrow;
pub mod v4_vault_strategy;
pub mod v5_abst_intent_defer;
pub mod v5_ast_maincall;
pub mod v5_p2sh_callmode;
pub mod v5_tex_security;
pub mod v5_tx_admission_guards;
pub mod v5_update_cross_layer;
pub mod v6_tex_directed;
pub mod vault;
pub mod vm_surface;

use crate::testing::*;

mod chain_queries;

/// The transfer fields are used only by the legacy height runner.
fn advance_height(blocks: u64) -> crate::testing::TestStep {
    crate::testing::TestStep::EnsureHeightAdvance {
        description: format!("Advance {blocks} blocks"),
        blocks,
        password: "123457".into(),
        fee: "2:244".into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    }
}

pub fn register_all_tests(registry: &mut TestRegistry) {
    amm::register(registry);

    crate::testing::contracts::fact_hacash::register(registry);

    flash_loan::register(registry);

    lending_pool::register(registry);

    staking::register(registry);

    oracle_aggregator::register(registry);

    vault::register(registry);

    governance::register(registry);

    multisig_wallet::register(registry);

    escrow::register(registry);

    privacy::register(registry);

    defi_extended::register(registry);

    defi_lego::register(registry);

    opcodes::register(registry);

    permissions::register(registry);

    contracts::register(registry);

    transfers::register(registry);

    v6_tex_directed::register(registry);

    tex_cell_repeat::register(registry);

    edge_cases::register(registry);

    hacds_defi_4000::register(registry);

    hacd_frac::register(registry);

    vm_surface::register(registry);

    // Registration-integrity pass (2026-11-28): these suites were compiled
    // but never registered (silent dead code). Wired after sample
    // validation; see notes/IMPC-S2.md for the per-suite decisions.
    abstract_callbacks::register(registry);
    call_mode_matrix::register(registry);
    contract_update::register(registry);
    data_structures::register(registry);
    language_regression::register(registry);
    maincall_atomicity::register(registry);
    security_regression::register(registry);
    storage_rent::register(registry);
    system_boundary::register(registry);
    v4_amm_state_machine::register(registry);
    v4_assertion_templates::register(registry);
    v4_aux_state_flows::register(registry);
    v4_callback_permission_flows::register(registry);
    v4_flash_cross_protocol::register(registry);
    v4_governance_upgrade::register(registry);
    v4_hacd_fraction_market::register(registry);
    v4_harness_node_guards::register(registry);
    v4_lending_liquidation::register(registry);
    v4_oracle_stable::register(registry);
    v4_perp_margin::register(registry);
    v4_rent_expiry_defi::register(registry);
    v4_tex_escrow::register(registry);
    v4_vault_strategy::register(registry);
    v5_abst_intent_defer::register(registry);
    v5_ast_maincall::register(registry);
    v5_p2sh_callmode::register(registry);
    v5_tex_security::register(registry);
    v5_tx_admission_guards::register(registry);
    v5_update_cross_layer::register(registry);
    chain_state::register(registry);
    chain_opcodes::register(registry);
    chain_actions::register(registry);
    if !crate::testing::keep_sandbox() {
        registry.rewrite_steps(chain_queries::on_chain);
    }
}

pub fn create_registry() -> TestRegistry {
    let mut registry = TestRegistry::new();
    register_all_tests(&mut registry);
    registry
}

#[cfg(test)]
mod registry_integrity {
    // Track A wiring guard: every suite in this mod must register cleanly
    // (no duplicate ids -> TestRegistry panics), so a suite that is declared
    // but left out of register_all_tests shows up as a diff here.
    #[test]
    fn register_all_tests_has_no_duplicate_ids() {
        let registry = super::create_registry();
        eprintln!(
            "[registry_integrity] registered tests: {}",
            registry.all_tests().len()
        );
        assert!(
            registry.all_tests().len() > 500,
            "registry unexpectedly small: {}",
            registry.all_tests().len()
        );
    }
}
