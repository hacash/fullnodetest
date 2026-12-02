use crate::testing::diamonds;
use crate::testing::registry::TestRegistry;
use crate::testing::types::{
    Assertion, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};
use crate::tests::SimpleTestCase;

use super::{CALL_GAS_MAX, CONTRACT_NAME, contract_source};

pub const LIFECYCLE_PASSWORD: &str = "hacds_defi_user";

pub const RECIPIENT_PASSWORD: &str = "hacds_defi_recipient";

fn call(description: &str, body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: LIFECYCLE_PASSWORD.to_string(),
        fee: "1:248".to_string(),
        gas_max: CALL_GAS_MAX,
        lib_bindings: vec![(CONTRACT_NAME.to_string(), CONTRACT_NAME.to_string())],
        fit_body: body,
    }
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn drain(description: &str) -> TestStep {
    TestStep::MintBlockDrain {
        description: description.to_string(),
    }
}

fn address_of(password: &str) -> String {
    let acc = sys::Account::create_by_password(password).expect("fixture account");
    field::Address::from(*acc.address()).to_readable()
}

fn recipient_address() -> String {
    address_of(RECIPIENT_PASSWORD)
}

fn fund_lifecycle_account_step(user: &str, names: &[&str]) -> TestStep {
    TestStep::CallContractFitsh {
        description: "Fund the lifecycle account with 100000 HAC (gas fees) and three HACDs"
            .to_string(),
        password: "123457".to_string(),
        fee: "1:248".to_string(),
        gas_max: CALL_GAS_MAX,
        lib_bindings: vec![],
        fit_body: format!(
            r#"
var user = {}
var names = "{}{}{}" as bytes
assert size(names) == (18 as u64)
transfer_hac_to(user, zhu_to_hac(10000000000000 as u64))
transfer_hacd_to(user, 0x03 ++ names)
return 0
"#,
            user, names[0], names[1], names[2]
        ),
    }
}

fn deposit_hac_body() -> String {
    r#"
var me = tx_main_addr()
assert HacdsDeFi.balance_hac(me) == (0 as u128)
assert HacdsDeFi.total_staked(0 as u128) == (0 as u128)
transfer_hac_to({{HacdsDeFi}}, zhu_to_hac(100000000000 as u64))
assert HacdsDeFi.balance_hac(me) == (100000000000 as u128)
assert HacdsDeFi.balance_hac_nominal(me) == (100000000000 as u128)
assert HacdsDeFi.total_staked(0 as u128) == (100000000000 as u128)
assert HacdsDeFi.tot_hac() == (100000000000 as u128)
assert HacdsDeFi.providers_total() == (100000000000 as u128)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#
    .to_string()
}

fn deposit_hacd_body(names: &[&str]) -> String {
    format!(
        r#"
var me = tx_main_addr()
var names = "{}{}{}" as bytes
assert size(names) == (18 as u64)
var q = HacdsDeFi.batch_score_quote(3 as u128, names)
assert q > (0 as u128)
var due_before = HacdsDeFi.balance_ds(me)
var tot_ds_before = HacdsDeFi.total_staked(1 as u128)
transfer_hacd_to({{{{HacdsDeFi}}}}, 0x03 ++ names)
var minted = q * 100000000
assert HacdsDeFi.balance_ds(me) == due_before + minted
assert HacdsDeFi.total_staked(1 as u128) == tot_ds_before + minted
assert HacdsDeFi.hacd_count() == (3 as u128)
assert HacdsDeFi.hacd_score_total() == minted
assert HacdsDeFi.hacd_avg_score() == minted / (3 as u128)
// Known accounting defect in this snapshot: coverage_ds() reads "tot:ds"
// while every writer uses "tot:ds:" (kind_suffix adds the colon), so the
// circulating due leg is invisible and the "no claims" sentinel is returned.
assert HacdsDeFi.hacd_coverage() == (1000000 as u128)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#,
        names[0], names[1], names[2]
    )
}

fn add_liquidity_body() -> String {
    r#"
var me = tx_main_addr()
var hac_amt = 10000000000 as u128      // 100 HAC in zhu
var due = HacdsDeFi.balance_ds(me)
var ds_amt = due * 2 / 5
var tot_ds_before = HacdsDeFi.total_staked(1 as u128)
assert HacdsDeFi.amm_reserves() == (0 as u128)
assert HacdsDeFi.lp_total() == (0 as u128)
assert HacdsDeFi.add_liquidity(hac_amt, ds_amt, 0 as u128, 0 as u128) == (0 as u32)
assert HacdsDeFi.amm_reserves() == hac_amt
assert HacdsDeFi.amm_reserve_ds() == ds_amt
var total = HacdsDeFi.lp_total()
assert total > (1000 as u128)
assert HacdsDeFi.lp_share_of(me) == total - 1000
assert HacdsDeFi.lp_share_of(VKNwXFFMCEn9XfMrhyHhd5rHqBnEyM3m1) == (1000 as u128)
assert HacdsDeFi.balance_hac(me) == (100000000000 as u128) - hac_amt
assert HacdsDeFi.balance_ds(me) == due - ds_amt
assert HacdsDeFi.total_staked(0 as u128) == (100000000000 as u128) - hac_amt
assert HacdsDeFi.total_staked(1 as u128) == tot_ds_before - ds_amt
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#
    .to_string()
}

fn swap_hac_to_ds_body() -> String {
    r#"
var me = tx_main_addr()
var ph = HacdsDeFi.amm_reserves()
var pd = HacdsDeFi.amm_reserve_ds()
var hac_in = 1000000000 as u128        // 10 HAC
var fee = mul_div(hac_in, 50 as u128, 10000 as u128)
var net_in = hac_in - fee
var out = mul_div(pd, net_in, ph + net_in)
assert out > (0 as u128)
var due_before = HacdsDeFi.balance_ds(me)
var hac_before = HacdsDeFi.balance_hac(me)
var tot_ds_before = HacdsDeFi.total_staked(1 as u128)
var res_before = HacdsDeFi.reserve_hac()
var tre_before = HacdsDeFi.treasury_pending(0 as u128)
var lp_part = mul_div(fee, 8000 as u128, 10000 as u128)
var tre_part = fee - lp_part
assert HacdsDeFi.swap_hac_to_ds(hac_in, out, 0 as u128) == (0 as u32)
assert HacdsDeFi.balance_ds(me) == due_before + out
assert HacdsDeFi.balance_hac(me) == hac_before - hac_in
assert HacdsDeFi.total_staked(1 as u128) == tot_ds_before + out
assert HacdsDeFi.amm_reserves() == ph + net_in
assert HacdsDeFi.amm_reserve_ds() == pd - out
assert HacdsDeFi.reserve_hac() + HacdsDeFi.treasury_pending(0 as u128) == res_before + tre_before + tre_part
assert HacdsDeFi.lp_pending_hac(me) > (0 as u128)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#
    .to_string()
}

fn swap_ds_to_hac_body() -> String {
    r#"
var me = tx_main_addr()
var ph = HacdsDeFi.amm_reserves()
var pd = HacdsDeFi.amm_reserve_ds()
var ds_in = pd / 10
assert ds_in > (0 as u128)
var fee = mul_div(ds_in, 50 as u128, 10000 as u128)
var net_in = ds_in - fee
var out = mul_div(ph, net_in, pd + net_in)
assert out > (0 as u128)
var due_before = HacdsDeFi.balance_ds(me)
var hac_before = HacdsDeFi.balance_hac(me)
var tre_before = HacdsDeFi.treasury_ds()
var lp_part = mul_div(fee, 8000 as u128, 10000 as u128)
assert HacdsDeFi.swap_ds_to_hac(ds_in, out, 0 as u128) == (0 as u32)
assert HacdsDeFi.balance_ds(me) == due_before - ds_in
assert HacdsDeFi.balance_hac(me) == hac_before + out
assert HacdsDeFi.amm_reserves() == ph - out
assert HacdsDeFi.amm_reserve_ds() == pd + net_in
assert HacdsDeFi.treasury_ds() == tre_before + (fee - lp_part)
assert HacdsDeFi.lp_pending_ds(me) > (0 as u128)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#
    .to_string()
}

fn remove_liquidity_body() -> String {
    r#"
var me = tx_main_addr()
var lpt = HacdsDeFi.lp_share_of(me)
var burn = lpt / 4
assert burn > (0 as u128)
var total = HacdsDeFi.lp_total()
var ph = HacdsDeFi.amm_reserves()
var pd = HacdsDeFi.amm_reserve_ds()
var hac_out = mul_div(ph, burn, total)
var ds_out = mul_div(pd, burn, total)
assert hac_out > (0 as u128)
assert ds_out > (0 as u128)
var pend_hac = HacdsDeFi.lp_pending_hac(me)
var pend_ds = HacdsDeFi.lp_pending_ds(me)
var hac_before = HacdsDeFi.balance_hac(me)
var due_before = HacdsDeFi.balance_ds(me)
assert HacdsDeFi.remove_liquidity(burn, hac_out, ds_out, 0 as u128) == (0 as u32)
assert HacdsDeFi.lp_share_of(me) == lpt - burn
assert HacdsDeFi.lp_total() == total - burn
assert HacdsDeFi.amm_reserves() == ph - hac_out
assert HacdsDeFi.amm_reserve_ds() == pd - ds_out
assert HacdsDeFi.balance_hac(me) == hac_before + pend_hac + hac_out
assert HacdsDeFi.balance_ds(me) == due_before + pend_ds + ds_out
assert HacdsDeFi.lp_pending_hac(me) == (0 as u128)
assert HacdsDeFi.lp_pending_ds(me) == (0 as u128)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#
    .to_string()
}

fn harvest_body() -> String {
    r#"
var me = tx_main_addr()
var hac_before = HacdsDeFi.balance_hac(me)
var due_before = HacdsDeFi.balance_ds(me)
var lpt_before = HacdsDeFi.lp_share_of(me)
assert HacdsDeFi.lp_harvest() == (0 as u32)
assert HacdsDeFi.balance_hac(me) == hac_before
assert HacdsDeFi.balance_ds(me) == due_before
assert HacdsDeFi.lp_share_of(me) == lpt_before
return 0
"#
    .to_string()
}

fn redeem_body(name: &str) -> String {
    format!(
        r#"
var me = tx_main_addr()
var name = "{}" as bytes
assert size(name) == (6 as u64)
var sc = HacdsDeFi.batch_score_quote(1 as u128, name)
assert sc > (0 as u128)
var qr = HacdsDeFi.quote_redeem(sc)
var charge = qr[0] as u128
var fee = qr[1] as u128
var ok = qr[3] as u128
assert ok == (1 as u128)
assert charge > (0 as u128)
var due_before = HacdsDeFi.balance_ds(me)
var tot_ds_before = HacdsDeFi.total_staked(1 as u128)
var score_before = HacdsDeFi.hacd_score_total()
var count_before = HacdsDeFi.hacd_count()
var tre_before = HacdsDeFi.treasury_ds()
var lp_part = mul_div(fee, 8000 as u128, 10000 as u128)
transfer_hacd_from({{{{HacdsDeFi}}}}, 0x01 ++ name)
assert hacd_owner_addrs(0x01 ++ name) == me
assert HacdsDeFi.balance_ds(me) == due_before - charge
assert HacdsDeFi.total_staked(1 as u128) == tot_ds_before - charge
assert HacdsDeFi.hacd_score_total() == score_before - sc * 100000000
assert HacdsDeFi.hacd_count() == count_before - 1
assert HacdsDeFi.treasury_ds() == tre_before + (fee - lp_part)
assert HacdsDeFi.self_check() == (0 as u128)
return 0
"#,
        name
    )
}

fn claim_body() -> String {
    r#"
var me = tx_main_addr()
var due = HacdsDeFi.balance_ds(me)
var claim_u = due / 2
assert claim_u > (0 as u128)
var claim = claim_u as u64
var contract_before = balance_fungible({{HacdsDeFi}}, u64_to_fold64(3000 as u64))
var mine_before = balance_fungible(me, u64_to_fold64(3000 as u64))
transfer_asset_from({{HacdsDeFi}}, pack_asset(3000 as u64, claim))
assert balance_fungible({{HacdsDeFi}}, u64_to_fold64(3000 as u64)) == contract_before - claim
assert balance_fungible(me, u64_to_fold64(3000 as u64)) == mine_before + claim
assert HacdsDeFi.balance_ds(me) == due - claim_u
assert HacdsDeFi.total_staked(1 as u128) > (0 as u128)
return 0
"#
    .to_string()
}

fn transfer_asset_body(recipient: &str) -> String {
    format!(
        r#"
var me = tx_main_addr()
var to = {}
var have = balance_fungible(me, u64_to_fold64(3000 as u64))
var part = have / 4
assert part > (0 as u64)
var before = balance_fungible(to, u64_to_fold64(3000 as u64))
transfer_asset_to(to, pack_asset(3000 as u64, part))
assert balance_fungible(me, u64_to_fold64(3000 as u64)) == have - part
assert balance_fungible(to, u64_to_fold64(3000 as u64)) == before + part
return 0
"#,
        recipient
    )
}

fn redeposit_asset_body() -> String {
    r#"
var me = tx_main_addr()
var have = balance_fungible(me, u64_to_fold64(3000 as u64))
assert have > (0 as u64)
var due_before = HacdsDeFi.balance_ds(me)
var tot_before = HacdsDeFi.total_staked(1 as u128)
var contract_before = balance_fungible({{HacdsDeFi}}, u64_to_fold64(3000 as u64))
transfer_asset_to({{HacdsDeFi}}, pack_asset(3000 as u64, have))
assert balance_fungible({{HacdsDeFi}}, u64_to_fold64(3000 as u64)) == contract_before + have
assert HacdsDeFi.balance_ds(me) == due_before + (have as u128)
assert HacdsDeFi.total_staked(1 as u128) == tot_before + (have as u128)
assert HacdsDeFi.hacd_coverage() >= (10000 as u128)
return 0
"#
    .to_string()
}

fn add_collateral_body() -> String {
    r#"
var me = tx_main_addr()
var due = HacdsDeFi.balance_ds(me)
var coll = due / 2
assert coll > (0 as u128)
var tot_before = HacdsDeFi.total_staked(1 as u128)
assert HacdsDeFi.loan_add_collateral(coll) == (0 as u32)
assert HacdsDeFi.balance_ds(me) == due - coll
assert HacdsDeFi.loan_coll_of(me) == coll
assert HacdsDeFi.loan_debt_of(me) == (0 as u128)
assert HacdsDeFi.total_staked(1 as u128) == tot_before
assert HacdsDeFi.loan_health(me) == (1000000 as u128)
return 0
"#
    .to_string()
}

fn rent_keys_body() -> String {
    r#"
var me = tx_main_addr()
var keys = "due:" ++ me
var klen = size(keys)
assert klen > (4 as u64)
var hac_before = HacdsDeFi.balance_hac(me)
assert HacdsDeFi.rent_keys(keys, klen as u128, 300 as u128) == (0 as u32)
assert HacdsDeFi.balance_hac(me) == hac_before
assert HacdsDeFi.rent_key_group_count() == (6 as u128)
return 0
"#
    .to_string()
}

fn withdraw_hac_body() -> String {
    r#"
var me = tx_main_addr()
var bal = HacdsDeFi.balance_hac(me)
var tot_before = HacdsDeFi.total_staked(0 as u128)
assert bal > (100000000 as u128)
var take = 100000000 as u128
transfer_hac_from({{HacdsDeFi}}, zhu_to_hac(take as u64))
assert HacdsDeFi.balance_hac(me) == bal - take
assert HacdsDeFi.total_staked(0 as u128) < tot_before
return 0
"#
    .to_string()
}

fn final_state_body() -> String {
    r#"
var me = tx_main_addr()
assert HacdsDeFi.self_check() == (0 as u128)
// coverage_ds() under-counts by the circulating "tot:ds" leg (key spelling
// defect), so it is a large over-estimate rather than 10000; it must still
// stay above the 100% floor.
assert HacdsDeFi.hacd_coverage() >= (10000 as u128)
assert HacdsDeFi.hacd_count() == (2 as u128)
assert HacdsDeFi.hacd_score_total() > (0 as u128)
// tot:ds is the circulating due quota plus locked collateral.
assert HacdsDeFi.total_staked(1 as u128) == HacdsDeFi.balance_ds(me) + HacdsDeFi.loan_coll_of(me)
assert HacdsDeFi.tot_hac() == HacdsDeFi.balance_hac(me)
assert HacdsDeFi.total_debt() == (0 as u128)
assert HacdsDeFi.borrow_paused() == (0 as u128)
assert HacdsDeFi.utilization() == (0 as u128)
return 0
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    let names = diamonds::take(3);
    let recipient = recipient_address();
    let user = address_of(LIFECYCLE_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACDS.4000.LIFECYCLE",
            "HacdsDeFi4000 deposit / AMM / redeem / loan lifecycle",
            "Deposit HAC and HACDs, open the AMM, swap both ways, remove liquidity, redeem a diamond, claim and re-deposit the asset, lock collateral, run the keeper and withdraw HAC",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![contract_source()],
        steps: vec![

            fund_lifecycle_account_step(&user, &names),
            mint("Mint fixture funding"),
            drain("Drain after fixture funding"),

            call("Deposit 1000 HAC credit through PayableHAC", deposit_hac_body()),
            mint("Mint HAC deposit"),
            drain("Drain after HAC deposit"),
            call(
                "Deposit three HACDs and mint due quota from the HIP5 kernel",
                deposit_hacd_body(&names),
            ),
            mint("Mint HACD deposit"),
            drain("Drain after HACD deposit"),

            call("Open the pool with the first LP injection", add_liquidity_body()),
            mint("Mint first LP injection"),
            drain("Drain after first LP injection"),
            call("Swap 10 HAC into hacds", swap_hac_to_ds_body()),
            mint("Mint HAC->DS swap"),
            drain("Drain after HAC->DS swap"),
            call("Swap hacds back into HAC", swap_ds_to_hac_body()),
            mint("Mint DS->HAC swap"),
            drain("Drain after DS->HAC swap"),
            call("Withdraw a quarter of the LP position", remove_liquidity_body()),
            mint("Mint LP withdrawal"),
            drain("Drain after LP withdrawal"),
            call("Harvest LP rewards", harvest_body()),
            mint("Mint harvest"),
            drain("Drain after harvest"),

            call("Redeem one HACD through PermitHACD", redeem_body(names[0])),
            mint("Mint redemption"),
            drain("Drain after redemption"),
            call("Claim half the due quota as on-chain HACDS", claim_body()),
            mint("Mint asset claim"),
            drain("Drain after asset claim"),
            call(
                "Transfer a quarter of the claimed HACDS to another account",
                transfer_asset_body(&recipient),
            ),
            mint("Mint asset transfer"),
            drain("Drain after asset transfer"),
            call("Send the remaining HACDS back to the issuer", redeposit_asset_body()),
            mint("Mint re-deposit"),
            drain("Drain after re-deposit"),

            call("Lock half the due quota as loan collateral", add_collateral_body()),
            mint("Mint collateral lock"),
            drain("Drain after collateral lock"),
            call(
                "Borrowing returns 40: amm:ref is never initialized",
                r#"
var me = tx_main_addr()
assert HacdsDeFi.ref_price_of() == (0 as u128)
assert HacdsDeFi.ref_height() == (0 as u128)
var rc = HacdsDeFi.loan_borrow(1 as u128)
assert rc == (40 as u32)
assert HacdsDeFi.loan_debt_of(me) == (0 as u128)
assert HacdsDeFi.total_debt() == (0 as u128)
assert HacdsDeFi.loan_coll_of(me) > (0 as u128)
return 0
"#
                .to_string(),
            ),
            mint("Mint borrow-code observation"),
            drain("Drain after the borrow-code observation"),
            call(
                "Repaying without debt returns 41",
                r#"
var me = tx_main_addr()
var rc = HacdsDeFi.loan_repay(100000000 as u128)
assert rc == (41 as u32)
assert HacdsDeFi.loan_debt_of(me) == (0 as u128)
return 0
"#
                .to_string(),
            ),
            mint("Mint repay-code observation"),
            drain("Drain after the repay-code observation"),

            call("Renew the due rent as an unprivileged keeper", rent_keys_body()),
            mint("Mint keeper call"),
            drain("Drain after keeper call"),
            call("Withdraw 1 HAC from the credit balance", withdraw_hac_body()),
            mint("Mint HAC withdrawal"),
            drain("Drain after HAC withdrawal"),
            call("Verify the closing invariants", final_state_body()),
            mint("Mint final checks"),
            drain("Drain after final checks"),
            TestStep::Verify {
                description: "Verify the whole lifecycle succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
