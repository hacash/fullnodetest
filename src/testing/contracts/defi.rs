//! DeFi / protocol test contract sources: AMM, flash loan, staking,
//! vault, bridge, stable asset, oracle, governance, lottery and friends.

// --- moved verbatim from contracts/account_abstraction.rs

use std::collections::HashSet;

pub fn share_threshold_codecall_lib_contract() -> String {
    include_str!("share_threshold_codecall_lib.fitsh").to_string()
}

pub fn share_managed_asset_account_contract(managers: &[(String, u64)]) -> String {
    assert!(
        !managers.is_empty(),
        "share-managed asset account requires at least one manager address"
    );
    assert!(
        managers.len() <= 126,
        "share-managed asset account supports at most 126 managers in flat locals layout"
    );

    let mut unique_addrs = HashSet::new();
    let mut slot_assignments = String::new();
    let mut total_shares = 0u64;

    for (idx, (addr, share)) in managers.iter().enumerate() {
        assert!(
            unique_addrs.insert(addr.clone()),
            "duplicate manager address in share-managed account"
        );
        assert!(*share > 0, "manager share must be positive");

        let addr_slot = 2 + idx * 2;
        let share_slot = addr_slot + 1;
        slot_assignments.push_str(&format!(
            "        var manager_addr_{:02} ${} = {}\n",
            idx + 1,
            addr_slot,
            addr
        ));
        slot_assignments.push_str(&format!(
            "        var manager_share_{:02} ${} = {} as u64\n",
            idx + 1,
            share_slot,
            share
        ));
        total_shares += *share;
    }
    assert_eq!(
        total_shares, 100,
        "share-managed asset account requires shares to sum to 100"
    );

    let signed_slot = 2 + managers.len() * 2;
    let index_slot = signed_slot + 1;
    let threshold_shares = 66u64;

    let permit_locals = format!(
        "        $0 = MANAGER_COUNT as u64\n        $1 = THRESHOLD_SHARES as u64\n{}        var scratch_signed ${} = 0 as u64\n        var scratch_index ${} = 0 as u64\n",
        slot_assignments, signed_slot, index_slot
    );

    include_str!("share_managed_asset_account.fitsh")
        .replace("__MANAGER_COUNT__", &managers.len().to_string())
        .replace("__THRESHOLD_SHARES__", &threshold_shares.to_string())
        .replace("__PERMIT_LOCALS__", &permit_locals)
}

// --- moved verbatim from contracts/amm.rs

pub fn amm_contract() -> String {
    include_str!("amm.fitsh").to_string()
}

// --- moved verbatim from contracts/amm_asset_hac.rs

pub fn asset_codec_lib_contract() -> String {
    include_str!("asset_codec_lib.fitsh").to_string()
}

pub fn amm_math_lib_contract() -> String {
    include_str!("amm_math_lib.fitsh").to_string()
}

pub fn rent_guard_lib_contract() -> String {
    include_str!("rent_guard_lib.fitsh").to_string()
}

pub fn asset_hac_pool_core_contract() -> String {
    include_str!("asset_hac_pool_core.fitsh").to_string()
}

pub fn asset_hac_rent_mixin_contract() -> String {
    include_str!("asset_hac_rent_mixin.fitsh").to_string()
}

pub fn asset_hac_pair_template_contract() -> String {
    include_str!("asset_hac_pair_template.fitsh").to_string()
}

pub fn asset_1001_hac_pair_contract() -> String {
    include_str!("asset_1001_hac_pair.fitsh").to_string()
}

// --- moved verbatim from contracts/auction.rs

pub fn auction_contract() -> String {
    include_str!("auction.fitsh").to_string()
}

// --- moved verbatim from contracts/batch_transfer.rs

pub fn batch_transfer_contract() -> String {
    include_str!("batch_transfer.fitsh").to_string()
}

// --- moved verbatim from contracts/escrow.rs

pub fn escrow_contract() -> String {
    include_str!("escrow.fitsh").to_string()
}

// --- moved verbatim from contracts/fee_distributor.rs

pub fn fee_distributor_contract() -> String {
    include_str!("fee_distributor.fitsh").to_string()
}

// --- moved verbatim from contracts/flash_loan.rs

pub fn flash_loan_contract() -> String {
    include_str!("flash_loan.fitsh").to_string()
}

// --- moved verbatim from contracts/flash_loan_pool.rs

pub fn flash_loan_pool_contract() -> String {
    include_str!("flash_loan_pool.fitsh").to_string()
}

// --- moved verbatim from contracts/governance.rs

pub fn governance_contract() -> String {
    include_str!("governance.fitsh").to_string()
}

// --- moved verbatim from contracts/hacashbridge_fact.rs

pub fn asset_pair_cpmm_base_contract() -> String {
    include_str!("AssetPairCpmmBase.fitsh").to_string()
}

pub fn flash_loan_base_contract() -> String {
    include_str!("FlashLoanBase.fitsh").to_string()
}

pub fn hacds_fragment_contract() -> String {
    include_str!("HacdsFragment.fitsh").to_string()
}

// --- moved verbatim from contracts/hacd_frac.rs

pub fn hacd_frac_contract() -> String {
    include_str!("hacd_frac.fitsh").to_string()
}

// --- moved verbatim from contracts/hacd_protocol.rs

//
#[cfg(test)]
pub fn hacd_protocol_parser_contract() -> String {
    include_str!("hacd_protocol_parser.fitsh").to_string()
}

pub fn hacd_protocol_parser_optimized_contract() -> String {
    include_str!("hacd_protocol_parser_optimized.fitsh").to_string()
}

// --- moved verbatim from contracts/insurance_pool.rs

pub fn insurance_pool_contract() -> String {
    include_str!("insurance_pool.fitsh").to_string()
}

// --- moved verbatim from contracts/liquidity_mining.rs

pub fn liquidity_mining_contract() -> String {
    include_str!("liquidity_mining.fitsh").to_string()
}

// --- moved verbatim from contracts/lottery.rs

pub fn lottery_contract() -> String {
    include_str!("lottery.fitsh").to_string()
}

// --- moved verbatim from contracts/options.rs

pub fn options_contract() -> String {
    include_str!("options.fitsh").to_string()
}

// --- moved verbatim from contracts/oracle_aggregator.rs

pub fn oracle_aggregator_contract() -> String {
    include_str!("oracle_aggregator.fitsh").to_string()
}

// --- moved verbatim from contracts/perp_position.rs

pub fn perp_position_contract() -> String {
    include_str!("perp_position.fitsh").to_string()
}

// --- moved verbatim from contracts/price_feed.rs

pub fn price_feed_contract() -> String {
    include_str!("price_feed.fitsh").to_string()
}

// --- moved verbatim from contracts/stable_asset_asset.rs

pub fn stable_asset_math_lib_contract() -> String {
    include_str!("stable_asset_math_lib.fitsh").to_string()
}

pub fn stable_asset_pool_core_contract() -> String {
    include_str!("stable_asset_pool_core.fitsh").to_string()
}

pub fn stable_asset_rent_mixin_contract() -> String {
    include_str!("stable_asset_rent_mixin.fitsh").to_string()
}

pub fn stable_asset_pair_template_contract() -> String {
    include_str!("stable_asset_pair_template.fitsh").to_string()
}

pub fn stable_usd_1001_1012_pair_contract() -> String {
    include_str!("stable_usd_1001_1012_pair.fitsh").to_string()
}

pub fn stable_usd_1001_1020_pair_contract() -> String {
    include_str!("stable_usd_1001_1020_pair.fitsh").to_string()
}

// --- moved verbatim from contracts/staking.rs

pub fn staking_contract() -> String {
    include_str!("staking.fitsh").to_string()
}

// --- moved verbatim from contracts/vault.rs

pub fn vault_contract() -> String {
    include_str!("vault.fitsh").to_string()
}

// --- moved verbatim from contracts/vesting.rs

pub fn vesting_contract() -> String {
    include_str!("vesting.fitsh").to_string()
}
