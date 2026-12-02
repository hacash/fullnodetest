use crate::testing::*;

const CONTRACT: &str = "V4RentExpiryDefi";
const MAIN_PWD: &str = "123457";
const FEE: &str = "1:248";
const GAS: u8 = 255;
const GAS_HIGH: u8 = 255;
const ADVANCE_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

const LP_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const BORROWER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const DEPOSITOR_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const SOURCE_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";

pub(crate) fn v4_rent_expiry_defi_contract() -> String {
    simple_contract(
        CONTRACT,
        r#"
    const SHORT_RENT = 1
    const LONG_RENT = 1000

    function external ircode seed_amm(lp: address) -> u64 {
        return self.seed_amm_phase(lp)
    }

    function external ircode seed_lending(borrower: address) -> u64 {
        return self.seed_lending_phase(borrower)
    }

    function external ircode seed_vault(depositor: address) -> u64 {
        return self.seed_vault_phase(depositor)
    }

    function external ircode seed_governance() -> u64 {
        return self.seed_governance_phase()
    }

    function external ircode seed_oracle(source: address) -> u64 {
        return self.seed_oracle_phase(source)
    }

    function seed_amm_phase(lp: address) -> u64 {
        var phase = self.load_u64("seeded_amm_phase")
        assert self.load_u64("seeded_amm") == 0
        if phase == 0 {
            self.save_u128_long("amm_total_shares", 1000 as u128)
            self.save_u128_long("amm_reserve_zhu", 500000000 as u128)
            self.save_u64_long("seeded_amm_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u64_long("amm_reserve_sat", 5000)
            self.save_u128_short(self.amm_share_key(lp), 1000 as u128)
            self.save_u64_long("seeded_amm_phase", 2)
            return 2
        }
        if phase == 2 {
            self.save_u128_long(self.amm_index_key(lp), 1000 as u128)
            self.save_u64_long("seeded_amm", 1)
            self.save_u64_long("seeded_amm_phase", 3)
            return 3
        }
        assert phase == 3
        return 3
    }

    function seed_lending_phase(borrower: address) -> u64 {
        var phase = self.load_u64("seeded_lending_phase")
        assert self.load_u64("seeded_lending") == 0
        if phase == 0 {
            self.save_u128_long(self.lending_collateral_key(borrower), 1000 as u128)
            self.save_u128_short(self.lending_debt_key(borrower), 600 as u128)
            self.save_u64_long("seeded_lending_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u128_long(self.lending_debt_index_key(borrower), 600 as u128)
            self.save_u128_long("lending_total_collateral", 1000 as u128)
            self.save_u64_long("seeded_lending_phase", 2)
            return 2
        }
        if phase == 2 {
            self.save_u128_long("lending_total_debt", 600 as u128)
            self.save_u64_long("seeded_lending", 1)
            self.save_u64_long("seeded_lending_phase", 3)
            return 3
        }
        assert phase == 3
        return 3
    }

    function seed_vault_phase(depositor: address) -> u64 {
        var phase = self.load_u64("seeded_vault_phase")
        assert self.load_u64("seeded_vault") == 0
        if phase == 0 {
            self.save_u128_long("vault_total_assets", 1000 as u128)
            self.save_u128_long("vault_total_shares", 500 as u128)
            self.save_u64_long("seeded_vault_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u128_short(self.vault_share_key(depositor), 500 as u128)
            self.save_u128_long(self.vault_share_index_key(depositor), 500 as u128)
            self.save_u64_long("seeded_vault", 1)
            self.save_u64_long("seeded_vault_phase", 2)
            return 2
        }
        assert phase == 2
        return 2
    }

    function seed_governance_phase() -> u64 {
        var phase = self.load_u64("seeded_governance_phase")
        assert self.load_u64("seeded_governance") == 0
        if phase == 0 {
            self.save_u64_short("gov_proposal_1", 1)
            self.save_u64_short("gov_vote_1", 1)
            self.save_u64_long("seeded_governance_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u64_long("gov_proposal_index_1", 1)
            self.save_u64_long("gov_proposal_count", 1)
            self.save_u64_long("seeded_governance", 1)
            self.save_u64_long("seeded_governance_phase", 2)
            return 2
        }
        assert phase == 2
        return 2
    }

    function seed_oracle_phase(source: address) -> u64 {
        var phase = self.load_u64("seeded_oracle_phase")
        assert self.load_u64("seeded_oracle") == 0
        if phase == 0 {
            self.save_u64_short(self.oracle_source_key(source), 1)
            self.save_u64_long(self.oracle_source_index_key(source), 1)
            self.save_u64_long("seeded_oracle_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u64_long("oracle_last_price", 1000)
            self.save_u64_long("oracle_submit_count", 1)
            self.save_u64_long("seeded_oracle", 1)
            self.save_u64_long("seeded_oracle_phase", 2)
            return 2
        }
        assert phase == 2
        return 2
    }

    function external ircode live_report(lp: address, borrower: address, depositor: address, source: address) -> u64 {
        var mask = 0 as u64

        var amm_share = storage_load(self.amm_share_key(lp))
        if amm_share is not nil && self.load_u128(self.amm_index_key(lp)) == (1000 as u128) {
            mask = mask + 1
        }

        var debt = storage_load(self.lending_debt_key(borrower))
        if debt is not nil && self.load_u128(self.lending_debt_index_key(borrower)) == (600 as u128) {
            mask = mask + 2
        }

        var vault_share = storage_load(self.vault_share_key(depositor))
        if vault_share is not nil && self.load_u128(self.vault_share_index_key(depositor)) == (500 as u128) {
            mask = mask + 4
        }

        var proposal = storage_load("gov_proposal_1")
        var vote = storage_load("gov_vote_1")
        if proposal is not nil && vote is not nil && self.load_u64("gov_proposal_index_1") == 1 {
            mask = mask + 8
        }

        var source_key = storage_load(self.oracle_source_key(source))
        if source_key is not nil && self.load_u64(self.oracle_source_index_key(source)) == 1 {
            mask = mask + 16
        }

        return mask
    }

    function external ircode expired_report(lp: address, borrower: address, depositor: address, source: address) -> u64 {
        var mask = 0 as u64

        var amm_share = storage_load(self.amm_share_key(lp))
        if amm_share is nil && self.load_u128(self.amm_index_key(lp)) == (1000 as u128) {
            mask = mask + 1
        }

        var debt = storage_load(self.lending_debt_key(borrower))
        if debt is nil
            && self.load_u128(self.lending_debt_index_key(borrower)) == (600 as u128)
            && self.load_u128(self.lending_collateral_key(borrower)) == (1000 as u128) {
            mask = mask + 2
        }

        var vault_share = storage_load(self.vault_share_key(depositor))
        if vault_share is nil && self.load_u128(self.vault_share_index_key(depositor)) == (500 as u128) {
            mask = mask + 4
        }

        var proposal = storage_load("gov_proposal_1")
        var vote = storage_load("gov_vote_1")
        if proposal is nil && vote is nil && self.load_u64("gov_proposal_index_1") == 1 {
            mask = mask + 8
        }

        var source_key = storage_load(self.oracle_source_key(source))
        if source_key is nil && self.load_u64(self.oracle_source_index_key(source)) == 1 {
            mask = mask + 16
        }

        return mask
    }

    function external ircode probe_amm_share_expiry(lp: address, shares: u128) -> u64 {
        assert shares > 0
        assert self.load_u128(self.amm_index_key(lp)) >= shares

        var raw_share = storage_load(self.amm_share_key(lp))
        if raw_share is nil {
            self.save_u64_long("guard_amm", 1)
            return 101
        }

        var current = raw_share as u128
        assert current >= shares
        return 1
    }

    function external ircode probe_lending_debt_expiry(borrower: address, collateral_to_withdraw: u128) -> u64 {
        assert collateral_to_withdraw > 0
        var collateral = self.load_u128(self.lending_collateral_key(borrower))
        var indexed_debt = self.load_u128(self.lending_debt_index_key(borrower))
        assert collateral >= collateral_to_withdraw
        assert indexed_debt > 0

        var raw_debt = storage_load(self.lending_debt_key(borrower))
        if raw_debt is nil {
            self.save_u64_long("guard_lending", 1)
            return 201
        }

        var debt = raw_debt as u128
        var remain = collateral - collateral_to_withdraw
        assert remain * (100 as u128) >= debt * (150 as u128)
        return 1
    }

    function external ircode probe_vault_share_expiry(depositor: address) -> u64 {
        assert self.load_u128("vault_total_assets") == (1000 as u128)
        assert self.load_u128("vault_total_shares") == (500 as u128)
        assert self.load_u128(self.vault_share_index_key(depositor)) == (500 as u128)

        var raw_share = storage_load(self.vault_share_key(depositor))
        if raw_share is nil {
            self.save_u64_long("guard_vault", 1)
            return 301
        }

        assert (raw_share as u128) > 0
        return 1
    }

    function external ircode probe_governance_proposal_expiry(id: u64) -> u64 {
        assert id == 1
        assert self.load_u64("gov_proposal_index_1") == 1

        var proposal = storage_load("gov_proposal_1")
        if proposal is nil {
            self.save_u64_long("guard_governance", 1)
            return 401
        }

        var vote = storage_load("gov_vote_1")
        if vote is nil {
            self.save_u64_long("guard_governance", 2)
            return 402
        }

        self.save_u64_long("gov_executed_1", 1)
        return 1
    }

    function external ircode probe_oracle_source_expiry(source: address, price: u64) -> u64 {
        assert price > 0
        assert self.load_u64(self.oracle_source_index_key(source)) == 1

        var source_flag = storage_load(self.oracle_source_key(source))
        if source_flag is nil {
            self.save_u64_long("guard_oracle", 1)
            return 501
        }

        self.save_u64_long("oracle_last_price", price)
        self.save_u64_long("oracle_submit_count", self.load_u64("oracle_submit_count") + 1)
        return 1
    }

    function external ircode guard_report() -> u64 {
        var mask = 0 as u64
        if self.load_u64("guard_amm") == 1 { mask = mask + 1 }
        if self.load_u64("guard_lending") == 1 { mask = mask + 2 }
        if self.load_u64("guard_vault") == 1 { mask = mask + 4 }
        if self.load_u64("guard_governance") == 1 { mask = mask + 8 }
        if self.load_u64("guard_oracle") == 1 { mask = mask + 16 }
        return mask
    }

    function external ircode post_probe_invariants(lp: address, borrower: address, depositor: address, source: address) -> u64 {
        if self.load_u128("amm_total_shares") != (1000 as u128) { return 10 }
        if self.load_u128("amm_reserve_zhu") != (500000000 as u128) { return 11 }
        if self.load_u64("amm_reserve_sat") != 5000 { return 12 }
        if self.load_u128(self.amm_index_key(lp)) != (1000 as u128) { return 13 }
        var amm_share = storage_load(self.amm_share_key(lp))
        if amm_share is not nil { return 14 }

        if self.load_u128(self.lending_collateral_key(borrower)) != (1000 as u128) { return 20 }
        if self.load_u128(self.lending_debt_index_key(borrower)) != (600 as u128) { return 21 }
        if self.load_u128("lending_total_collateral") != (1000 as u128) { return 22 }
        if self.load_u128("lending_total_debt") != (600 as u128) { return 23 }
        var debt = storage_load(self.lending_debt_key(borrower))
        if debt is not nil { return 24 }

        if self.load_u128("vault_total_assets") != (1000 as u128) { return 30 }
        if self.load_u128("vault_total_shares") != (500 as u128) { return 31 }
        if self.load_u128(self.vault_share_index_key(depositor)) != (500 as u128) { return 32 }
        var vault_share = storage_load(self.vault_share_key(depositor))
        if vault_share is not nil { return 33 }

        if self.load_u64("gov_proposal_count") != 1 { return 40 }
        if self.load_u64("gov_proposal_index_1") != 1 { return 41 }
        if self.load_u64("gov_executed_1") != 0 { return 42 }
        var proposal = storage_load("gov_proposal_1")
        if proposal is not nil { return 43 }
        var vote = storage_load("gov_vote_1")
        if vote is not nil { return 44 }

        if self.load_u64(self.oracle_source_index_key(source)) != 1 { return 50 }
        if self.load_u64("oracle_last_price") != 1000 { return 51 }
        if self.load_u64("oracle_submit_count") != 1 { return 52 }
        var source_flag = storage_load(self.oracle_source_key(source))
        if source_flag is not nil { return 53 }

        return 1
    }

    function amm_share_key(lp: address) -> bytes {
        return lp ++ "_v4rent_amm_share"
    }

    function amm_index_key(lp: address) -> bytes {
        return lp ++ "_v4rent_amm_index"
    }

    function lending_collateral_key(borrower: address) -> bytes {
        return borrower ++ "_v4rent_lend_collateral"
    }

    function lending_debt_key(borrower: address) -> bytes {
        return borrower ++ "_v4rent_lend_debt"
    }

    function lending_debt_index_key(borrower: address) -> bytes {
        return borrower ++ "_v4rent_lend_debt_index"
    }

    function vault_share_key(depositor: address) -> bytes {
        return depositor ++ "_v4rent_vault_share"
    }

    function vault_share_index_key(depositor: address) -> bytes {
        return depositor ++ "_v4rent_vault_share_index"
    }

    function oracle_source_key(source: address) -> bytes {
        return source ++ "_v4rent_oracle_source"
    }

    function oracle_source_index_key(source: address) -> bytes {
        return source ++ "_v4rent_oracle_source_index"
    }

    function load_u64(key: bytes) -> u64 {
        var val = storage_load(key)
        if val is nil { return 0 }
        return val as u64
    }

    function load_u128(key: bytes) -> u128 {
        var val = storage_load(key)
        if val is nil { return 0 }
        return val as u128
    }

    function save_u64_short(key: bytes, value: u64) -> u32 {
        return self.save_u64_with_period(key, value, SHORT_RENT as u64)
    }

    function save_u64_long(key: bytes, value: u64) -> u32 {
        return self.save_u64_with_period(key, value, LONG_RENT as u64)
    }

    function save_u128_short(key: bytes, value: u128) -> u32 {
        return self.save_u128_with_period(key, value, SHORT_RENT as u64)
    }

    function save_u128_long(key: bytes, value: u128) -> u32 {
        return self.save_u128_with_period(key, value, LONG_RENT as u64)
    }

    function save_u64_with_period(key: bytes, value: u64, period: u64) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, period)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_u128_with_period(key: bytes, value: u128, period: u64) -> u32 {
        var old = storage_load(key)
        var data = value as bytes
        if old is nil {
            storage_new(key, data, period)
        } else {
            storage_edit(key, data)
        }
        return 0
    }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(rent_expiry_defi_case()));
}

fn rent_expiry_defi_case() -> SimpleTestCase {
    let mut steps = deploy_steps();
    steps.extend(staged_defi_calls(
        "Seed active AMM position with short-rent share key",
        "seed active AMM rent-expiry position",
        format!(
            r#"
D.seed_amm({LP_ADDR})
return 0
"#
        ),
        GAS_HIGH,
        3,
    ));
    steps.extend(staged_defi_calls(
        "Seed active lending position with short-rent debt key",
        "seed active lending rent-expiry position",
        format!(
            r#"
D.seed_lending({BORROWER_ADDR})
return 0
"#
        ),
        GAS_HIGH,
        3,
    ));
    steps.extend(staged_defi_calls(
        "Seed active vault position with short-rent share key",
        "seed active vault rent-expiry position",
        format!(
            r#"
D.seed_vault({DEPOSITOR_ADDR})
return 0
"#
        ),
        GAS_HIGH,
        2,
    ));
    steps.extend(staged_defi_calls(
        "Seed governance proposal and vote with short-rent critical keys",
        "seed governance rent-expiry position",
        r#"
D.seed_governance()
return 0
"#
        .to_string(),
        GAS_HIGH,
        2,
    ));
    steps.extend(staged_defi_calls(
        "Seed oracle source with short-rent critical key",
        "seed oracle rent-expiry position",
        format!(
            r#"
D.seed_oracle({SOURCE_ADDR})
return 0
"#
        ),
        GAS_HIGH,
        2,
    ));

    steps.push(call_defi(
        "Verify all critical keys are live before expiry",
        format!(
            r#"
assert D.live_report({LP_ADDR}, {BORROWER_ADDR}, {DEPOSITOR_ADDR}, {SOURCE_ADDR}) == (31 as u64)
return 0
"#
        ),
        GAS,
    ));
    steps.extend(mint_ok("live critical-key report"));

    steps.push(TestStep::EnsureHeightAdvance {
        description: "Advance 101 blocks so period=1 critical keys become inaccessible".to_string(),
        blocks: 101,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: ADVANCE_TO.to_string(),
    });

    steps.push(call_defi(
        "Verify only critical keys expired while position indexes remain active",
        format!(
            r#"
assert D.expired_report({LP_ADDR}, {BORROWER_ADDR}, {DEPOSITOR_ADDR}, {SOURCE_ADDR}) == (31 as u64)
return 0
"#
        ),
        GAS,
    ));
    steps.extend(mint_ok("expired critical-key report"));

    steps.push(call_defi(
        "Probe expired AMM share without allowing nil/default bypass",
        format!(
            r#"
assert D.probe_amm_share_expiry({LP_ADDR}, 500 as u128) == (101 as u64)
return 0
"#
        ),
        GAS_HIGH,
    ));
    steps.extend(mint_ok("post-expiry AMM guard probe"));
    steps.push(call_defi(
        "Probe expired lending debt without allowing nil/default bypass",
        format!(
            r#"
assert D.probe_lending_debt_expiry({BORROWER_ADDR}, 1000 as u128) == (201 as u64)
return 0
"#
        ),
        GAS_HIGH,
    ));
    steps.extend(mint_ok("post-expiry lending guard probe"));
    steps.push(call_defi(
        "Probe expired vault share without allowing nil/default bypass",
        format!(
            r#"
assert D.probe_vault_share_expiry({DEPOSITOR_ADDR}) == (301 as u64)
return 0
"#
        ),
        GAS_HIGH,
    ));
    steps.extend(mint_ok("post-expiry vault guard probe"));
    steps.push(call_defi(
        "Probe expired governance proposal without allowing nil/default bypass",
        r#"
assert D.probe_governance_proposal_expiry(1 as u64) == (401 as u64)
return 0
"#
        .to_string(),
        GAS_HIGH,
    ));
    steps.extend(mint_ok("post-expiry governance guard probe"));
    steps.push(call_defi(
        "Probe expired oracle source without allowing nil/default bypass",
        format!(
            r#"
assert D.probe_oracle_source_expiry({SOURCE_ADDR}, 2000 as u64) == (501 as u64)
return 0
"#
        ),
        GAS_HIGH,
    ));
    steps.extend(mint_ok("post-expiry oracle guard probe"));

    steps.push(call_defi(
        "Verify guard markers and accounting invariants after expiry probes",
        format!(
            r#"
assert D.guard_report() == (31 as u64)
assert D.post_probe_invariants({LP_ADDR}, {BORROWER_ADDR}, {DEPOSITOR_ADDR}, {SOURCE_ADDR}) == (1 as u64)
return 0
"#
        ),
        GAS,
    ));
    steps.extend(mint_ok("post-expiry accounting invariant check"));

    SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.RENT.EXPIRY.DEFI",
            "Rent expiry in active DeFi position",
            "AMM share, lending debt, vault share, governance proposal/vote, and oracle source keys expire while durable position indexes remain active; probes must take explicit guard/recovery paths and leave accounting unchanged.",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(CONTRACT, &v4_rent_expiry_defi_contract())],
        steps,
    }
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: "Deploy V4 rent-expiry DeFi harness".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint rent-expiry harness deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after rent-expiry harness deployment".to_string(),
        },
    ]
}

fn call_defi(description: &str, fit_body: String, gas_max: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: vec![("D".to_string(), CONTRACT.to_string())],
        fit_body,
    }
}

fn staged_defi_calls(
    description: &str,
    success_description: &str,
    fit_body: String,
    gas_max: u8,
    stages: usize,
) -> Vec<TestStep> {
    let mut steps = Vec::new();
    for stage in 1..=stages {
        // Same-body staged calls (contract-side phase state machine): pad each
        // stage's source with a distinct never-taken branch so the tx payload
        // (and hash) differs per stage even within one wall-clock second.
        let padded = format!(
            "var __stage_pad = {stage} as u64\nif __stage_pad == 0 {{ return 0 }}\n{fit_body}"
        );
        steps.push(call_defi(
            &format!("{description} stage {stage}"),
            padded,
            gas_max,
        ));
        steps.extend(mint_ok(&format!("{success_description} stage {stage}")));
    }
    steps
}

fn mint_ok(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {description}"),
        },
        TestStep::Verify {
            description: format!("Verify {description} succeeded"),
            assertion: Assertion::TxSuccess,
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description}"),
        },
    ]
}

#[cfg(test)]
mod compile_tests {
    use super::*;

    #[test]
    fn v4_rent_expiry_defi_contract_source_compiles() {
        crate::testing::compile_fitsh_contract(&v4_rent_expiry_defi_contract())
            .expect("V4 rent expiry DeFi harness should compile");
    }
}
