use crate::testing::*;
use field::Address;
use serde_json::json;
use sha2::{Digest, Sha256};
use sys::Account;

pub fn pool_core_contract() -> String {
    include_str!("fact_hacash/PoolCore.fitsh").to_string()
}
pub fn pool_asset_pair_cpmm_base_contract() -> String {
    include_str!("fact_hacash/PoolAssetPairCpmmBase.fitsh").to_string()
}
pub fn pool_asset_pair_contract() -> String {
    include_str!("fact_hacash/PoolAssetPair.fitsh").to_string()
}
pub fn flash_loan_base_contract() -> String {
    include_str!("fact_hacash/FlashLoanBase.fitsh").to_string()
}
pub fn flash_loan_pool_contract() -> String {
    include_str!("fact_hacash/FlashLoanPool.fitsh").to_string()
}
pub fn hacd_fragment_contract() -> String {
    include_str!("fact_hacash/HACDFragment.fitsh").to_string()
}
pub fn hacd_labs_bridge_contract() -> String {
    include_str!("fact_hacash/HACDLabsBridge.fitsh").to_string()
}

const FEE: &str = "1:248";
const GAS: u8 = 255;
const MAIN: &str = "123457";

fn u64be(v: u64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}
fn u16be(v: u16) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn create_asset(serial: u64, supply: u64, decimal: u8, issuer: &str, ticket: &str) -> ActionData {
    ActionData::new(
        16,
        "AssetCreate",
        json!({
            "serial": serial, "supply": supply, "decimal": decimal,
            "issuer": issuer, "ticket": ticket, "name": ticket,
            "protocol_cost": FEE
        }),
    )
}

fn ensure_serial(serial: u64) -> TestStep {
    TestStep::EnsureMinHeight {
        description: format!("Reach serial-{serial} AssetCreate eligibility"),
        min_height: serial.saturating_sub(5),
        password: MAIN.into(),
        fee: FEE.into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    }
}

fn issue_to_user(serial: u64, supply: u64, ticket: &str) -> Vec<TestStep> {
    vec![
        ensure_serial(serial),
        TestStep::SubmitTransaction {
            description: format!("Issue side asset serial {serial}"),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: 0,
            actions: vec![create_asset(
                serial,
                supply,
                8,
                "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                ticket,
            )],
        },
        TestStep::MintBlock {
            description: format!("Confirm side asset {serial}"),
        },
    ]
}

fn atomic_asset_deploy(
    contract: &str,
    serial: u64,
    supply: u64,
    decimal: u8,
    ticket: &str,
) -> TestStep {
    TestStep::DeployContractWithAsset {
        contract_name: contract.into(),
        description: format!(
            "Issue asset {serial} to the predicted contract address and deploy atomically"
        ),
        serial,
        supply,
        decimal,
        ticket: ticket.into(),
        name: ticket.into(),
        asset_protocol_cost: FEE.into(),
        fee: FEE.into(),
        gas_max: 255,
    }
}

fn pool_pair_argv(asset0: u64, asset1: u64, lp: u64, fee_bps: u16) -> Vec<u8> {
    [u64be(asset0), u64be(asset1), u64be(lp), u16be(fee_bps)].concat()
}

fn flash_pool_argv(asset: u64, lp: u64, fee_bps: u16) -> Vec<u8> {
    [u64be(asset), u64be(lp), u16be(fee_bps)].concat()
}

fn address_bytes(password: &str) -> Vec<u8> {
    let acc = Account::create_by_password(password).expect("deterministic fixture account");
    Address::from(*acc.address()).as_bytes().to_vec()
}

fn address_of(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("deterministic fixture account");
    Address::from(*acc.address()).to_readable()
}

fn bridge_argv(husd_serial: u16, signers: &[&str]) -> Vec<u8> {
    let mut argv = 31_337u32.to_be_bytes().to_vec();
    argv.extend_from_slice(&husd_serial.to_be_bytes());
    argv.push(signers.len() as u8);
    for signer in signers {
        argv.extend(address_bytes(signer));
    }
    argv
}

fn bridge_release_message(
    asset: u8,
    slot: u32,
    recipient: &[u8],
    amount_units: u64,
    names: &[u8],
) -> Vec<u8> {
    bridge_release_message_for_spoke(31_337, 0, asset, slot, recipient, amount_units, names)
}

fn bridge_release_message_for_spoke(
    chain: u32,
    spoke: u8,
    asset: u8,
    slot: u32,
    recipient: &[u8],
    amount_units: u64,
    names: &[u8],
) -> Vec<u8> {
    let mut canonical = b"HBX1".to_vec();
    canonical.extend_from_slice(&[0, asset, 0]);
    canonical.extend_from_slice(&chain.to_be_bytes());
    canonical.extend_from_slice(&slot.to_be_bytes());
    canonical.extend_from_slice(recipient);
    canonical.extend_from_slice(&amount_units.to_be_bytes());
    canonical.extend_from_slice(names);
    let digest = Sha256::digest(canonical);
    let mut message = b"HBR1".to_vec();
    message.push(spoke);
    message.extend_from_slice(&slot.to_be_bytes());
    message.extend_from_slice(&digest[..4]);
    message
}

fn bridge_redirect_release_message(
    chain: u32,
    spoke: u8,
    asset: u8,
    slot: u32,
    canonical_recipient: &[u8],
    amount_units: u64,
    names: &[u8],
) -> Vec<u8> {
    let mut message = bridge_release_message_for_spoke(
        chain,
        spoke,
        asset,
        slot,
        canonical_recipient,
        amount_units,
        names,
    );
    message.extend_from_slice(canonical_recipient);
    message
}

pub fn register(registry: &mut TestRegistry) {
    register_amm(registry);
    register_amm_rejections(registry);
    register_amm_sat_hooks(registry);
    register_flash(registry);
    register_flash_rejections(registry);
    register_fragment(registry);
    register_bridge(registry);
    register_bridge_rejections(registry);
    register_bridge_recovery(registry);
}

fn register_amm_sat_hooks(registry: &mut TestRegistry) {
    const SIDE: u64 = 126;
    const LP: u64 = 125;
    const CAP: u64 = 1_000_000_000_000;
    let pair = ContractSource::new("PoolAssetPair", &pool_asset_pair_contract())
        .with_construct_argv(pool_pair_argv(2, SIDE, LP, 30));
    let mut steps = issue_to_user(SIDE, CAP, "FS126");
    steps.extend(vec![
        TestStep::DeployContract {
            contract_name: "PoolCore".into(),
            description: "Deploy copied PoolCore for SAT routes".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm PoolCore".into(),
        },
        TestStep::DeployContract {
            contract_name: "PoolAssetPairCpmmBase".into(),
            description: "Deploy copied AMM base for SAT routes".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm AMM base".into(),
        },
        ensure_serial(LP),
        atomic_asset_deploy("PoolAssetPair", LP, CAP, 6, "LP125"),
        TestStep::MintBlock {
            description: "Confirm SAT LP issuance and pair deployment atomically".into(),
        },
        TestStep::CallContractFitsh {
            description: "Seed the SAT pair and exercise PayableSAT".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())],
            fit_body: format!(
                r#"
var pool = {{{{PoolAssetPair}}}}
var lp = Pool.seed(1000 as u64, 100000000 as u64, tx_main_addr() as bytes, "")
assert lp == (316227 as u64)
transfer_sat_to(pool, 1000 as u64)
transfer_asset_to(pool, pack_asset({SIDE} as u64, 100000000 as u64))
transfer_asset_from(pool, pack_asset({LP} as u64, lp))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm SAT seed hooks".into(),
        },
        TestStep::CallContractFitsh {
            description: "Swap SAT into the side asset and pin the exact quote".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())],
            fit_body: format!(
                r#"
var pool = {{{{PoolAssetPair}}}}
var out = Pool.swap(0 as u64, 1 as u64, "", "")
assert out == (99600 as u64)
transfer_sat_to(pool, 1 as u64)
transfer_asset_from(pool, pack_asset({SIDE} as u64, out))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm SAT input-side swap".into(),
        },
        TestStep::CallContractFitsh {
            description: "Add liquidity with exact ceil inputs and bind LP output".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())],
            fit_body: format!(
                r#"
var pool = {{{{PoolAssetPair}}}}
var me = tx_main_addr()
var req = Pool.add(100 as u64, me as bytes, me as bytes)
assert req[0] == (1 as u64)
assert req[1] == (31592 as u64)
transfer_sat_to(pool, req[0])
transfer_asset_to(pool, pack_asset({SIDE} as u64, req[1]))
transfer_asset_from_to(pool, me, pack_asset({LP} as u64, 100 as u64))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm bound SAT liquidity add".into(),
        },
        TestStep::CallContractFitsh {
            description: "Remove all SAT-pair LP and pin exact reserves".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())],
            fit_body: format!(
                r#"
var pool = {{{{PoolAssetPair}}}}
var me = tx_main_addr()
var out = Pool.remove(316327 as u64, "", me as bytes)
assert out[0] == (1002 as u64)
assert out[1] == (99931992 as u64)
transfer_asset_to(pool, pack_asset({LP} as u64, 316327 as u64))
transfer_sat_from_to(pool, me, out[0])
transfer_asset_from_to(pool, me, pack_asset({SIDE} as u64, out[1]))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm SAT reserve removal".into(),
        },
        TestStep::Verify {
            description: "Copied PoolCore SAT hooks accepted the exact input and output".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::Verify {
            description: "SAT pair returned all LP to its own address".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{PoolAssetPair}}".into(),
                asset: format!("asset:{LP}"),
                expected: CAP.to_string(),
            },
        },
    ]);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.AMM.SAT", "Fact HACASH pool SAT transfer hooks", "Covers the PoolCore PayableSAT and PermitSAT hooks using the copied production AMM pair and exact seed/remove results.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PoolCore", &pool_core_contract()), make_contract_source("PoolAssetPairCpmmBase", &pool_asset_pair_cpmm_base_contract()), pair], steps,
    }));
}

fn register_amm(registry: &mut TestRegistry) {
    const SIDE: u64 = 120;
    const LP: u64 = 121;
    const CAP: u64 = 1_000_000_000_000;
    let mut pair = ContractSource::new("PoolAssetPair", &pool_asset_pair_contract())
        .with_construct_argv(pool_pair_argv(1, SIDE, LP, 30));
    pair.protocol_cost = FEE.into();
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.AMM", "Fact HACASH constant product pool", "Tests the copied PoolCore, PoolAssetPairCpmmBase and PoolAssetPair sources across seed, swap, add and remove with exact quoted settlement.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PoolCore", &pool_core_contract()),
            make_contract_source("PoolAssetPairCpmmBase", &pool_asset_pair_cpmm_base_contract()),
            pair,
        ],
        steps: {
            let mut steps = issue_to_user(SIDE, CAP, "FS120");
            steps.extend(vec![
                TestStep::DeployContract { contract_name: "PoolCore".into(), description: "Deploy copied PoolCore transfer hooks".into(), gas_max: None },
                TestStep::MintBlock { description: "Confirm PoolCore".into() },
                TestStep::DeployContract { contract_name: "PoolAssetPairCpmmBase".into(), description: "Deploy copied PoolAssetPairCpmmBase code host".into(), gas_max: None },
                TestStep::MintBlock { description: "Confirm AMM base".into() },
                ensure_serial(LP), atomic_asset_deploy("PoolAssetPair", LP, CAP, 6, "LP121"),
                TestStep::MintBlock { description: "Confirm atomic LP issuance and pair Construct".into() },
                TestStep::CallContractFitsh { description: "Seed both legs and assert the exact initial LP output".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())], fit_body: format!(r#"
var pool = {{{{PoolAssetPair}}}}
var lp = Pool.seed(100000000 as u64, 100000000 as u64, tx_main_addr() as bytes, "")
assert lp == (100000000 as u64)
transfer_hac_to(pool, zhu_to_hac(100000000 as u64))
transfer_asset_to(pool, pack_asset({SIDE} as u64, 100000000 as u64))
transfer_asset_from(pool, pack_asset({LP} as u64, lp))
return 0
"#) },
                TestStep::MintBlock { description: "Confirm initial CPMM seed".into() },
                TestStep::CallContractFitsh { description: "Swap the side asset for HAC and pin integer quote".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())], fit_body: format!(r#"
var pool = {{{{PoolAssetPair}}}}
var out = Pool.swap(1 as u64, 1000000 as u64, "", "")
assert out == (987158 as u64)
transfer_asset_to(pool, pack_asset({SIDE} as u64, 1000000 as u64))
transfer_hac_from(pool, zhu_to_hac(out))
return 0
"#) },
                TestStep::MintBlock { description: "Confirm CPMM swap".into() },
                TestStep::CallContractFitsh { description: "Add liquidity with the exact ceil inputs".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())], fit_body: format!(r#"
var pool = {{{{PoolAssetPair}}}}
var req = Pool.add(1000000 as u64, "", "")
assert req[0] == (990129 as u64)
assert req[1] == (1010000 as u64)
transfer_hac_to(pool, zhu_to_hac(req[0] as u64))
transfer_asset_to(pool, pack_asset({SIDE} as u64, req[1] as u64))
transfer_asset_from(pool, pack_asset({LP} as u64, 1000000 as u64))
return 0
"#) },
                TestStep::MintBlock { description: "Confirm CPMM liquidity add".into() },
                TestStep::CallContractFitsh { description: "Remove liquidity and pin floor outputs".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())], fit_body: format!(r#"
var pool = {{{{PoolAssetPair}}}}
var out = Pool.remove(1000000 as u64, "", "")
assert out[0] == (990128 as u64)
assert out[1] == (1010000 as u64)
transfer_asset_to(pool, pack_asset({LP} as u64, 1000000 as u64))
transfer_hac_from(pool, zhu_to_hac(out[0] as u64))
transfer_asset_from(pool, pack_asset({SIDE} as u64, out[1] as u64))
return 0
"#) },
                TestStep::MintBlock { description: "Confirm CPMM liquidity remove".into() },
                TestStep::CallContractFitsh { description: "Swap HAC back to the side asset through the opposite branch and bind output".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Pool".into(), "PoolAssetPair".into())], fit_body: format!(r#"
var pool = {{{{PoolAssetPair}}}}
var me = tx_main_addr()
var out = Pool.swap(0 as u64, 1000000 as u64, "", me as bytes)
assert out == (1006870 as u64)
transfer_hac_to(pool, zhu_to_hac(1000000 as u64))
transfer_asset_from_to(pool, me, pack_asset({SIDE} as u64, out))
return 0
"#) },
                TestStep::MintBlock { description: "Confirm opposite-side CPMM swap".into() },
                TestStep::Verify { description: "All production pool calls were mined successfully".into(), assertion: Assertion::TxSuccess },
                TestStep::Verify { description: "Asset issuance and LP deployment share one transaction".into(), assertion: Assertion::BalanceEquals { address: "{{PoolAssetPair}}".into(), asset: format!("asset:{LP}"), expected: (CAP - 100000000).to_string() } },
            ]);
            steps
        },
    }));
}

fn register_amm_rejections(registry: &mut TestRegistry) {
    const SIDE: u64 = 130;
    const LP: u64 = 131;
    const CAP: u64 = 1_000_000_000_000;
    let pair = ContractSource::new("PoolAssetPairReject", &pool_asset_pair_contract())
        .with_construct_argv(pool_pair_argv(1, SIDE, LP, 30));
    let mut steps = issue_to_user(SIDE, CAP, "FS130");
    steps.extend(vec![
        TestStep::DeployContract {
            contract_name: "PoolCore".into(),
            description: "Deploy PoolCore for zero-seed rejection".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm PoolCore".into(),
        },
        TestStep::DeployContract {
            contract_name: "PoolAssetPairCpmmBase".into(),
            description: "Deploy CPMM base for zero-seed rejection".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm CPMM base".into(),
        },
        ensure_serial(LP),
        atomic_asset_deploy("PoolAssetPairReject", LP, CAP, 6, "LP131"),
        TestStep::MintBlock {
            description: "Confirm zero-seed fixture deployment".into(),
        },
        TestStep::CallContractFitsh {
            description: "Reject a seed with a zero HAC leg".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Pool".into(), "PoolAssetPairReject".into())],
            fit_body: "Pool.seed(0 as u64, 100 as u64, \"\", \"\")\nreturn 0".into(),
        },
        TestStep::Verify {
            description: "Zero seed aborts before creating reserves or LP".into(),
            assertion: Assertion::TxFailure {
                error_contains: Some("VM return failed: nil".into()),
            },
        },
        TestStep::Verify {
            description: "Rejected seed leaves LP at the pool".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{PoolAssetPairReject}}".into(),
                asset: format!("asset:{LP}"),
                expected: CAP.to_string(),
            },
        },
    ]);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FACT.HACASH.AMM.REJECT",
            "Fact HACASH AMM zero-seed rejection",
            "Checks the zero-amount seed guard and confirms the atomic LP reserve is unchanged.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PoolCore", &pool_core_contract()),
            make_contract_source(
                "PoolAssetPairCpmmBase",
                &pool_asset_pair_cpmm_base_contract(),
            ),
            pair,
        ],
        steps,
    }));
}

fn register_flash(registry: &mut TestRegistry) {
    const LP: u64 = 124;
    const CAP: u64 = 1_000_000_000_000;
    let flash = ContractSource::new("FlashLoanPool", &flash_loan_pool_contract())
        .with_construct_argv(flash_pool_argv(1, LP, 50));
    let steps = vec![
        TestStep::DeployContract {
            contract_name: "PoolCore".into(),
            description: "Deploy copied PoolCore".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm PoolCore".into(),
        },
        TestStep::DeployContract {
            contract_name: "FlashLoanBase".into(),
            description: "Deploy copied FlashLoanBase code host".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm FlashLoanBase".into(),
        },
        ensure_serial(LP),
        atomic_asset_deploy("FlashLoanPool", LP, CAP, 6, "FLP124"),
        TestStep::MintBlock {
            description: "Confirm atomic flash LP issuance and Construct".into(),
        },
        TestStep::CallContractFitsh {
            description: "Add the initial HAC reserve".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Flash".into(), "FlashLoanPool".into())],
            fit_body: format!(
                r#"
var pool = {{{{FlashLoanPool}}}}
var amount = Flash.add(100000000 as u64, tx_main_addr() as bytes, "")
assert amount == (100000000 as u64)
transfer_hac_to(pool, zhu_to_hac(amount))
transfer_asset_from(pool, pack_asset({LP} as u64, 100000000 as u64))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm flash reserve seed".into(),
        },
        TestStep::CallContractFitsh {
            description: "Borrow 1M HAC and repay the exact 0.5% ceil fee".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Flash".into(), "FlashLoanPool".into())],
            fit_body: format!(
                r#"
var pool = {{{{FlashLoanPool}}}}
var repay = Flash.flash(1000000 as u64, tx_main_addr() as bytes, "")
assert repay == (1005000 as u64)
transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
transfer_hac_to(pool, zhu_to_hac(repay))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm flash borrow and repayment".into(),
        },
        TestStep::Verify {
            description: "Flash reserve includes precisely 5000 zhu interest".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{FlashLoanPool}}".into(),
                asset: "hacash".into(),
                expected: "100005:243".into(),
            },
        },
        TestStep::CallContractFitsh {
            description: "Add liquidity after issuance and bind the LP payout".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Flash".into(), "FlashLoanPool".into())],
            fit_body: format!(
                r#"
var pool = {{{{FlashLoanPool}}}}
var me = tx_main_addr()
var amount = Flash.add(1000000 as u64, me as bytes, me as bytes)
assert amount == (1000050 as u64)
transfer_hac_to(pool, zhu_to_hac(amount))
transfer_asset_from_to(pool, me, pack_asset({LP} as u64, 1000000 as u64))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm proportional flash-pool add branch".into(),
        },
        TestStep::CallContractFitsh {
            description: "Remove LP with both actor bindings".into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Flash".into(), "FlashLoanPool".into())],
            fit_body: format!(
                r#"
var pool = {{{{FlashLoanPool}}}}
var me = tx_main_addr()
var out = Flash.remove(1000000 as u64, me as bytes, me as bytes)
assert out == (1000050 as u64)
transfer_asset_to(pool, pack_asset({LP} as u64, 1000000 as u64))
transfer_hac_from_to(pool, me, zhu_to_hac(out))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Confirm flash liquidity removal".into(),
        },
        TestStep::Verify {
            description: "Flash add, flash and remove all succeeded".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::Verify {
            description: "LP issuance and deployment were atomic".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{FlashLoanPool}}".into(),
                asset: format!("asset:{LP}"),
                expected: (CAP - 100000000).to_string(),
            },
        },
    ];
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.FLASH", "Fact HACASH flash loan pool", "Tests copied PoolCore, FlashLoanBase and FlashLoanPool through add, flash and remove with exact amounts.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PoolCore", &pool_core_contract()), make_contract_source("FlashLoanBase", &flash_loan_base_contract()), flash], steps,
    }));
}

fn register_flash_rejections(registry: &mut TestRegistry) {
    const LP: u64 = 132;
    const CAP: u64 = 1_000_000_000_000;
    let flash = ContractSource::new("FlashLoanReject", &flash_loan_pool_contract())
        .with_construct_argv(flash_pool_argv(1, LP, 50));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.FLASH.REPAY", "Fact HACASH flash repayment guard", "Checks the deferred repayment invariant by borrowing while omitting the input settlement leg.", TestCategory::Contract, ExpectedOutcome::Failure, TestPriority::P1).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PoolCore", &pool_core_contract()), make_contract_source("FlashLoanBase", &flash_loan_base_contract()), flash],
        steps: vec![
            TestStep::DeployContract { contract_name: "PoolCore".into(), description: "Deploy PoolCore for deferred repayment rejection".into(), gas_max: None },
            TestStep::MintBlock { description: "Confirm PoolCore".into() },
            TestStep::DeployContract { contract_name: "FlashLoanBase".into(), description: "Deploy FlashLoanBase for deferred repayment rejection".into(), gas_max: None },
            TestStep::MintBlock { description: "Confirm FlashLoanBase".into() },
            ensure_serial(LP), atomic_asset_deploy("FlashLoanReject", LP, CAP, 6, "FLP132"),
            TestStep::MintBlock { description: "Confirm atomic flash-repayment fixture deployment".into() },
            TestStep::CallContractFitsh { description: "Add a backed initial reserve".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Flash".into(), "FlashLoanReject".into())], fit_body: format!("var p = {{{{FlashLoanReject}}}}\nvar amount = Flash.add(1000000 as u64, tx_main_addr() as bytes, \"\")\ntransfer_hac_to(p, zhu_to_hac(amount))\ntransfer_asset_from(p, pack_asset({LP} as u64, 1000000 as u64))\nreturn 0") },
            TestStep::MintBlock { description: "Confirm flash backing reserve".into() },
            TestStep::CallContractFitsh { description: "Borrow backed HAC but omit the repayment leg".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Flash".into(), "FlashLoanReject".into())], fit_body: "var p = {{FlashLoanReject}}\nFlash.flash(100000 as u64, \"\", \"\")\ntransfer_hac_from(p, zhu_to_hac(100000 as u64))\nreturn 0".into() },
            TestStep::Verify { description: "Deferred intent rejects the missing repayment".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
        ],
    }));
}

fn register_fragment(registry: &mut TestRegistry) {
    const SERIAL: u64 = 123;
    const TOTAL: u64 = 1_677_721_600_000_000;
    let source = hacd_fragment_contract()
        .replace("const SERIAL = 1028", &format!("const SERIAL = {SERIAL}"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.FRAGMENT", "Fact HACASH diamond fragment", "Deploys the copied fragment with a test-only Asset serial and pins the complete initial supply at the contract address.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HACDFragment", &source)],
        steps: vec![ensure_serial(SERIAL), atomic_asset_deploy("HACDFragment", SERIAL, TOTAL, 8, "FACTHDS123"),
            TestStep::MintBlock { description: "Confirm atomic HACDS issuance and fragment Construct".into() },
            TestStep::CallContractFitsh { description: "Split two distinct diamonds into two HACDS units".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Fragment".into(), "HACDFragment".into())], fit_body: format!("var frag = {{{{HACDFragment}}}}\ntransfer_hacd_to(frag, 0x02 ++ \"VMMNZA\" ++ \"TUSETH\")\ntransfer_asset_from(frag, pack_asset({SERIAL} as u64, 200000000 as u64))\nreturn 0") },
            TestStep::MintBlock { description: "Confirm fragment split hooks and deferred invariant".into() },
            TestStep::Verify { description: "The vault holds two HACD and two fewer fragment units".into(), assertion: Assertion::BalanceEquals { address: "{{HACDFragment}}".into(), asset: format!("asset:{SERIAL}"), expected: (TOTAL - 200_000_000).to_string() } },
            TestStep::Verify { description: "The split produced two native HACD reserves".into(), assertion: Assertion::BalanceEquals { address: "{{HACDFragment}}".into(), asset: "diamond".into(), expected: "2".into() } },
            TestStep::Verify { description: "The user received two exact HACDS units".into(), assertion: Assertion::BalanceEquals { address: address_of(MAIN), asset: format!("asset:{SERIAL}"), expected: "200000000".into() } },
            TestStep::CallContractFitsh { description: "Redeem both HACDS units into their same diamonds".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Fragment".into(), "HACDFragment".into())], fit_body: format!("var frag = {{{{HACDFragment}}}}\ntransfer_asset_to(frag, pack_asset({SERIAL} as u64, 200000000 as u64))\ntransfer_hacd_from(frag, 0x02 ++ \"VMMNZA\" ++ \"TUSETH\")\nreturn 0") },
            TestStep::MintBlock { description: "Confirm fragment redemption and invariant".into() },
            TestStep::Verify { description: "Every fragment unit was issued directly to its deployed vault".into(), assertion: Assertion::BalanceEquals { address: "{{HACDFragment}}".into(), asset: format!("asset:{SERIAL}"), expected: TOTAL.to_string() } },
            TestStep::Verify { description: "Redemption returned the native HACD inventory to zero".into(), assertion: Assertion::BalanceEquals { address: "{{HACDFragment}}".into(), asset: "diamond".into(), expected: "0".into() } },
            TestStep::Verify { description: "The user no longer holds fragments".into(), assertion: Assertion::BalanceEquals { address: address_of(MAIN), asset: format!("asset:{SERIAL}"), expected: "0".into() } }],
    }));
}

fn register_bridge(registry: &mut TestRegistry) {
    const SERIAL: u64 = 122;
    const SUPPLY: u64 = 1_000_000_000_000_000_000;
    let signer_passwords = ["123457", "123458", "123459"];
    let argv = bridge_argv(SERIAL as u16, &signer_passwords);
    let bridge = ContractSource::new("HACDLabsBridge", &hacd_labs_bridge_contract())
        .with_construct_argv(argv);
    let all_signers = signer_passwords[1..]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let mut deposit_message = b"HBD1".to_vec();
    deposit_message.extend_from_slice(&31_337u32.to_be_bytes());
    deposit_message.extend_from_slice(&[0x11; 20]);
    deposit_message.push(0);
    let mut redirect_deposit_message = deposit_message.clone();
    redirect_deposit_message[8] = 0x66;
    let mut second_spoke_deposit_message = deposit_message.clone();
    second_spoke_deposit_message[4..8].copy_from_slice(&31_338u32.to_be_bytes());
    let main_recipient = address_bytes(MAIN);
    let release_message = bridge_release_message(1, 1, &main_recipient, 100, b"");
    let over_quota_release_message = bridge_release_message(1, 3, &main_recipient, 1100, b"");
    let husd_release_message = bridge_release_message(3, 1, &main_recipient, 200, b"");

    let hacd_names = b"VMMNZA".to_vec();

    let hacd_release_message = bridge_release_message(2, 4, &main_recipient, 1, &hacd_names);
    let mut husd_deposit_message = b"HBD1".to_vec();
    husd_deposit_message.extend_from_slice(&31_337u32.to_be_bytes());
    husd_deposit_message.extend_from_slice(&[0x22; 20]);
    husd_deposit_message.push(1);
    let mut usdc_deposit_message = husd_deposit_message.clone();
    *usdc_deposit_message.last_mut().expect("HBD1 token byte") = 2;
    let steps = vec![
        ensure_serial(SERIAL), atomic_asset_deploy("HACDLabsBridge", SERIAL, SUPPLY, 6, "HUSD122"),
        TestStep::MintBlock { description: "Confirm atomic HUSD issuance and bridge Construct".into() },
        TestStep::CallContractFitsh { description: "Pin committed root width".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "assert size(Bridge.view_root()) == (20 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm root view".into() },
        TestStep::CallContractFitsh { description: "Pin initialized blob length".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "assert size(Bridge.view_blob()) == (116 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm blob view".into() },
        TestStep::CallContractFitsh { description: "Pin initialized rent state width".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "assert size(Bridge.view_rent()) > (0 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm rent view".into() },
        TestStep::CallContractFitsh { description: "Pin check-hash output width".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var h = Bridge.calculate_check4(0 as u8, 1 as u8, 0 as u8, 31337 as u32, 1 as u32, tx_main_addr(), 100 as u64, \"\")\nassert size(h) == (4 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm check-hash interface".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit 100 HAC with the exact HBD1 carrier and update the first spoke counter".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&deposit_message)})),
            ActionData::new(1, "HacToTrs", json!({"to": "{{HACDLabsBridge}}", "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm HAC deposit callback".into() },
        TestStep::CallContractFitsh { description: "Pin the first-spoke HAC inbound counter".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 45) == (1 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm deposit counter".into() },
        TestStep::CallContractFitshTxActions { description: "Release 100 HAC with the committed HBR1 check and two signer quorum".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&release_message)})),
            ActionData::new(14, "HacFromToTrs", json!({"from": "{{HACDLabsBridge}}", "to": address_of(MAIN), "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm HAC release callback".into() },
        TestStep::CallContractFitsh { description: "Pin the first-spoke HAC outbound nonce".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (1 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm release nonce".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit another 100 HAC for the redirect route".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&redirect_deposit_message)})),
            ActionData::new(1, "HacToTrs", json!({"to": "{{HACDLabsBridge}}", "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm redirect-path backing".into() },
        TestStep::CallContractFitshTxActions { description: "Exercise redirected HBR1 payout with the original recipient committed".into(), password: MAIN.into(), extra_signers: all_signers.clone(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&bridge_redirect_release_message(31_337, 0, 1, 2, &main_recipient, 100, b""))})),
            ActionData::new(14, "HacFromToTrs", json!({"from": "{{HACDLabsBridge}}", "to": address_of("123458"), "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm redirected HAC payout".into() },
        TestStep::CallContractFitsh { description: "Pin redirect nonce and quota bypass".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (2 as u32)\nassert buf_u32(b, 45) == (2 as u32)\nassert buf_u16(b, 10) == (100 as u16)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm redirect nonce and quota view".into() },
        TestStep::CallContractFitshTxActions { description: "Release 200 HUSD under the MID quorum to exercise both token return routes".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: format!("var bridge = {{{{HACDLabsBridge}}}}\ntransfer_asset_from_to(bridge, {}, pack_asset({SERIAL} as u64, 200000000 as u64))\nreturn 0", address_of(MAIN)), actions: vec![ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&husd_release_message)}))] },
        TestStep::MintBlock { description: "Confirm HUSD release callback".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit the released HUSD through token-1's inbound route".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&husd_deposit_message)})),
            ActionData::new(17, "AssetToTrs", json!({"to": "{{HACDLabsBridge}}", "serial": SERIAL, "amount": 100_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm HUSD deposit callback".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit HUSD through token-2's USDC inbound route".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&usdc_deposit_message)})),
            ActionData::new(17, "AssetToTrs", json!({"to": "{{HACDLabsBridge}}", "serial": SERIAL, "amount": 100_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm USDC HUSD deposit callback".into() },
        TestStep::CallContractFitsh { description: "Pin HAC redirect and both independent HUSD token routes".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (2 as u32)\nassert buf_u32(b, 41) == (1 as u32)\nassert buf_u32(b, 45) == (2 as u32)\nassert buf_u32(b, 49) == (2 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm bridge asset route counters".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit 1100 HAC to enter the over-quota low-quorum release path".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&deposit_message)})),
            ActionData::new(1, "HacToTrs", json!({"to": "{{HACDLabsBridge}}", "zhu": 110_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm over-quota test deposit".into() },
        TestStep::CallContractFitshTxActions { description: "Release 1100 HAC above the 1000-HAC window cap with the LOW quorum".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&over_quota_release_message)})),
            ActionData::new(14, "HacFromToTrs", json!({"from": "{{HACDLabsBridge}}", "to": address_of(MAIN), "zhu": 110_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm low-quorum over-quota release".into() },
        TestStep::CallContractFitsh { description: "Pin the over-quota HAC deposit and release slots".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (3 as u32)\nassert buf_u32(b, 45) == (3 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm over-quota lane counters".into() },
        TestStep::CallContractFitshMultiSig { description: "Tighten pause mask with the one-signature relaxation rule".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "Bridge.set_paused(1 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm pause tightening".into() },
        TestStep::CallContractFitshMultiSig { description: "Relax pause mask with the governance quorum".into(), password: MAIN.into(), extra_signers: all_signers.clone(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "Bridge.set_paused(0 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm pause relaxation".into() },
        TestStep::CallContractFitshMultiSig { description: "Change policy and add/pause/unpause a spoke".into(), password: MAIN.into(), extra_signers: all_signers.clone(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "Bridge.set_policy(0x03e800c82710640164)\nBridge.add_spoke(0x00007a6a)\nBridge.set_spoke_paused(31338 as u32, 1 as u8)\nBridge.set_spoke_paused(31338 as u32, 0 as u8)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm governance policy and spoke updates".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit 100 HAC through the dynamically added second spoke".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&second_spoke_deposit_message)})),
            ActionData::new(1, "HacToTrs", json!({"to": "{{HACDLabsBridge}}", "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm second-spoke inbound callback".into() },
        TestStep::CallContractFitshTxActions { description: "Release second-spoke HAC with its independent nonce and HBR1 chain commitment".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&bridge_release_message_for_spoke(31_338, 1, 1, 1, &main_recipient, 100, b""))})),
            ActionData::new(14, "HacFromToTrs", json!({"from": "{{HACDLabsBridge}}", "to": address_of(MAIN), "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm second-spoke outbound callback".into() },
        TestStep::CallContractFitsh { description: "Pin second-spoke independent inbound and outbound counters".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert size(b) == (137 as u64)\nassert buf_u32(b, 53) == (31338 as u32)\nassert buf_u32(b, 58) == (1 as u32)\nassert buf_u32(b, 66) == (1 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm second-spoke storage row".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit one HACD after lowering its minimum".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&deposit_message)})),
            ActionData::new(4, "DiaToTrs", json!({"to": "{{HACDLabsBridge}}", "diamonds": "VMMNZA"})),
        ] },
        TestStep::MintBlock { description: "Confirm HACD inbound callback".into() },
        TestStep::Verify { description: "Bridge holds the exact diamond selected for the outgoing callback".into(), assertion: Assertion::BalanceEquals { address: "{{HACDLabsBridge}}".into(), asset: "diamond".into(), expected: "1".into() } },
        TestStep::CallContractFitsh { description: "Pin the shared HAC/HACD inbound lane after one HACD deposit".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 45) == (4 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm HACD inbound lane view".into() },
        TestStep::CallContractFitshTxActions { description: "Pin the HACD release name wire and HBR1 check4 before transfer".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "assert check_hacd_wire(1 as u64, buf_cut(\"VMMNZA\", 0, 6))\nassert Bridge.calculate_check4(0 as u8, 2 as u8, 0 as u8, 31337 as u32, 4 as u32, tx_main_addr(), 1 as u64, buf_cut(\"VMMNZA\", 0, 6)) == buf_cut(tx_message_single(), 9, 4)\nreturn 0".into(), actions: vec![ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&hacd_release_message)}))] },
        TestStep::MintBlock { description: "Confirm HACD wire and check4 assertions".into() },
        TestStep::CallContractFitshTxActions { description: "Release that HACD using the committed wire-name bytes".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var bridge = {{HACDLabsBridge}}\ntransfer_hacd_from(bridge, 0x01 ++ \"VMMNZA\")\nreturn 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&hacd_release_message)})),
        ] },
        TestStep::MintBlock { description: "Confirm HACD outbound callback".into() },
        TestStep::CallContractFitsh { description: "Pin the shared HAC/HACD outbound lane after one HACD release".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (4 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm HACD outbound lane view".into() },
        TestStep::CallContractFitshMultiSig { description: "Rotate the signer set to include a new account".into(), password: MAIN.into(), extra_signers: all_signers.clone(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: format!("Bridge.replace_signers(0x{})\nreturn 0", hex::encode([vec![3], address_bytes("123457"), address_bytes("123458"), address_bytes("123460")].concat())) },
        TestStep::MintBlock { description: "Confirm signer replacement".into() },
        TestStep::CallContractFitshMultiSig { description: "Renew storage under the rotated signer quorum".into(), password: MAIN.into(), extra_signers: vec!["123458".into(), "123460".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "Bridge.renew_storage(1 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm storage renewal".into() },

        TestStep::EnsureHeightAdvance { description: "Cross the configured HAC release window with valid HAC transfers".into(), blocks: 600, password: MAIN.into(), fee: FEE.into(), to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into() },
        TestStep::CallContractFitshTxActions { description: "Deposit HAC after the rolling quota window elapsed".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&deposit_message)})),
            ActionData::new(1, "HacToTrs", json!({"to": "{{HACDLabsBridge}}", "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm post-window HAC deposit".into() },
        TestStep::CallContractFitshTxActions { description: "Release HAC after quota reset with MID quorum".into(), password: MAIN.into(), extra_signers: vec!["123458".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "return 0".into(), actions: vec![
            ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&bridge_release_message(1, 5, &main_recipient, 100, b""))})),
            ActionData::new(14, "HacFromToTrs", json!({"from": "{{HACDLabsBridge}}", "to": address_of(MAIN), "zhu": 10_000_000_000u64})),
        ] },
        TestStep::MintBlock { description: "Confirm post-window release".into() },
        TestStep::CallContractFitsh { description: "Pin shared HAC/HACD and HUSD route lane totals".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (5 as u32)\nassert buf_u32(b, 41) == (1 as u32)\nassert buf_u32(b, 45) == (5 as u32)\nassert buf_u32(b, 49) == (2 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm final route lane totals".into() },
        TestStep::CallContractFitsh { description: "Pin the HAC rolling quota after a valid window reset".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u16(b, 10) == (100 as u16)\nassert buf_u32(b, 12) >= (500 as u32)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm bridge route, counter and rolling-window state".into() },
        TestStep::CallContractFitshMultiSig { description: "Halt with unanimous quorum from the rotated signer set after real balances are zero".into(), password: MAIN.into(), extra_signers: vec!["123458".into(), "123460".into()], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "HACDLabsBridge".into())], fit_body: "Bridge.halt()\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm terminal halt".into() },
        TestStep::Verify { description: "Copied bridge deployment and governance entry points succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify { description: "HUSD supply remains fully accounted after release and redeposit".into(), assertion: Assertion::BalanceEquals { address: "{{HACDLabsBridge}}".into(), asset: format!("asset:{SERIAL}"), expected: SUPPLY.to_string() } },
    ];

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.BRIDGE", "Fact HACASH labs bridge", "Atomically issues the fixture HUSD and deploys the copied HACDLabsBridge source, then pins its storage views, check-hash interface, policy, pause and spoke operations.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![bridge], steps,
    }));
}

fn register_bridge_rejections(registry: &mut TestRegistry) {
    const SUPPLY: u64 = 1_000_000_000_000_000_000;
    let signers = ["123457", "123458", "123459"];

    let pause_serial = 128u64;
    let pause_bridge = ContractSource::new("BridgePause", &hacd_labs_bridge_contract())
        .with_construct_argv(bridge_argv(pause_serial as u16, &signers));
    let mut deposit_message = b"HBD1".to_vec();
    deposit_message.extend_from_slice(&31_337u32.to_be_bytes());
    deposit_message.extend_from_slice(&[0x44; 20]);
    deposit_message.push(0);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.BRIDGE.PAUSE", "Fact HACASH bridge paused-route rejection", "Checks a route-specific pause rejects HBD1 inbound HAC and leaves the lane unchanged.", TestCategory::Contract, ExpectedOutcome::Failure, TestPriority::P1).with_tags(TestTags::new().security()),
        contracts: vec![pause_bridge],
        steps: vec![
            ensure_serial(pause_serial),
            atomic_asset_deploy("BridgePause", pause_serial, SUPPLY, 6, "HUSD128"),
            TestStep::MintBlock { description: "Confirm atomic pause fixture deployment".into() },
            TestStep::CallContractFitsh { description: "Pause wrapped inbound routes with one-signature quorum".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgePause".into())], fit_body: "Bridge.set_paused(2 as u32)\nreturn 0".into() },
            TestStep::MintBlock { description: "Confirm route-specific pause".into() },
            TestStep::CallContractFitshTxActions { description: "Attempt HAC deposit on the paused wrapped route".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgePause".into())], fit_body: "return 0".into(), actions: vec![
                ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&deposit_message)})),
                ActionData::new(1, "HacToTrs", json!({"to": "{{BridgePause}}", "zhu": 10_000_000_000u64})),
            ] },
            TestStep::Verify { description: "Paused inbound transfer aborts".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
            TestStep::CallContractFitsh { description: "Verify paused flag remains set and the failed deposit did not increment its lane".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgePause".into())], fit_body: "var b = Bridge.view_blob()\nassert byte(b, 0) == (2 as u8)\nassert buf_u32(b, 45) == (0 as u32)\nreturn 0".into() },
        ],
    }));

    let check_serial = 129u64;
    let check_bridge = ContractSource::new("BridgeCheck", &hacd_labs_bridge_contract())
        .with_construct_argv(bridge_argv(check_serial as u16, &signers));
    let recipient = address_bytes(MAIN);
    let mut bad_check = bridge_release_message(1, 1, &recipient, 100, b"");
    bad_check[9] ^= 1;
    let mut valid_deposit_message = b"HBD1".to_vec();
    valid_deposit_message.extend_from_slice(&31_337u32.to_be_bytes());
    valid_deposit_message.extend_from_slice(&[0x55; 20]);
    valid_deposit_message.push(0);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.BRIDGE.CHECK4", "Fact HACASH bridge check4 rollback", "Checks a wrong HBR1 check4 aborts before HAC payout and preserves the wrapped outbound nonce.", TestCategory::Contract, ExpectedOutcome::Failure, TestPriority::P1).with_tags(TestTags::new().security()),
        contracts: vec![check_bridge],
        steps: vec![
            ensure_serial(check_serial),
            atomic_asset_deploy("BridgeCheck", check_serial, SUPPLY, 6, "HUSD129"),
            TestStep::MintBlock { description: "Confirm atomic check4 fixture deployment".into() },
            TestStep::CallContractFitshTxActions { description: "Deposit 100 HAC to back the wrong-check rollback case".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgeCheck".into())], fit_body: "return 0".into(), actions: vec![
                ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&valid_deposit_message)})),
                ActionData::new(1, "HacToTrs", json!({"to": "{{BridgeCheck}}", "zhu": 10_000_000_000u64})),
            ] },
            TestStep::MintBlock { description: "Confirm rollback fixture backing".into() },
            TestStep::CallContractFitshTxActions { description: "Release against a corrupted HBR1 check4".into(), password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgeCheck".into())], fit_body: "return 0".into(), actions: vec![
                ActionData::new(0x0401, "Message", json!({"data_hex": hex::encode(&bad_check)})),
                ActionData::new(14, "HacFromToTrs", json!({"from": "{{BridgeCheck}}", "to": address_of(MAIN), "zhu": 10_000_000_000u64})),
            ] },
            TestStep::Verify { description: "Wrong check4 aborts".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
            TestStep::CallContractFitsh { description: "Verify failed release left nonce and counters unchanged".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS, lib_bindings: vec![("Bridge".into(), "BridgeCheck".into())], fit_body: "var b = Bridge.view_blob()\nassert buf_u32(b, 37) == (0 as u32)\nassert buf_u32(b, 45) == (1 as u32)\nreturn 0".into() },
            TestStep::MintBlock { description: "Confirm nonce and counter check".into() },
            TestStep::Verify { description: "Failed check4 left all 100 HAC in escrow".into(), assertion: Assertion::BalanceEquals { address: "{{BridgeCheck}}".into(), asset: "hacash".into(), expected: "1:250".into() } },
        ],
    }));
}

fn bridge_initial_blob(serial: u16, signers: &[&str]) -> Vec<u8> {
    let mut blob = vec![0u8; 32];
    blob[1..4].copy_from_slice(&[100, 5, 100]);
    blob[4] = signers.len() as u8;
    blob[5] = 1;
    blob[6..8].copy_from_slice(&serial.to_be_bytes());
    blob[8..10].copy_from_slice(&1000u16.to_be_bytes());
    blob[16..18].copy_from_slice(&200u16.to_be_bytes());
    blob[24..26].copy_from_slice(&10000u16.to_be_bytes());
    blob.extend_from_slice(&31_337u32.to_be_bytes());
    blob.push(0);
    blob.extend_from_slice(&[0; 16]);
    for signer in signers {
        blob.extend(address_bytes(signer));
    }
    blob
}

fn register_bridge_recovery(registry: &mut TestRegistry) {
    const SERIAL: u64 = 127;
    const SUPPLY: u64 = 1_000_000_000_000_000_000;
    let signers = ["123457", "123458", "123459"];
    let source = hacd_labs_bridge_contract()
        .replacen("const RENT_PERIOD = 300", "const RENT_PERIOD = 1", 1)
        .replacen("const RECOVER_PERIOD = 20", "const RECOVER_PERIOD = 1", 1);
    let bridge = ContractSource::new("BridgeRecovery", &source)
        .with_construct_argv(bridge_argv(SERIAL as u16, &signers));
    let committed_blob = bridge_initial_blob(SERIAL as u16, &signers);
    let committed_root = Sha256::digest(&committed_blob);
    let committed_root = hex::encode(&committed_root[..20]);
    let mut steps = vec![
        ensure_serial(SERIAL),
        atomic_asset_deploy("BridgeRecovery", SERIAL, SUPPLY, 6, "HUSD127"),
        TestStep::MintBlock {
            description: "Confirm atomic recovery fixture deployment".into(),
        },
        TestStep::CallContractFitsh {
            description: "Verify the recovery fixture blob matches the committed initial layout"
                .into(),
            password: MAIN.into(),
            fee: FEE.into(),
            gas_max: GAS,
            lib_bindings: vec![("Bridge".into(), "BridgeRecovery".into())],
            fit_body: format!(
                "assert Bridge.view_blob() == 0x{}\nassert Bridge.view_root() == 0x{}\nreturn 0",
                hex::encode(&committed_blob),
                committed_root
            ),
        },
        TestStep::MintBlock {
            description: "Confirm committed recovery fixture bytes".into(),
        },
    ];

    steps.push(TestStep::EnsureHeightAdvance {
        description: "Advance past live and recovery rent using valid HAC transfers".into(),
        blocks: 400,
        password: MAIN.into(),
        fee: FEE.into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    });
    steps.extend(vec![
        TestStep::CallContractFitsh { description: "Assert the short storage rent has expired".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS,
            lib_bindings: vec![("Bridge".into(), "BridgeRecovery".into())],
            fit_body: "assert size(Bridge.view_rent()) == (0 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm expired storage state".into() },
        TestStep::CallContractFitshTxActions {
            description: "Restore the expired bridge storage from its committed blob".into(),
            password: MAIN.into(), extra_signers: vec![], fee: FEE.into(), gas_max: GAS,
            lib_bindings: vec![("Bridge".into(), "BridgeRecovery".into())],
            fit_body: "Bridge.restore_committed_state()\nreturn 0".into(),
            actions: vec![ActionData::new(0x0402, "Blob", json!({"data_hex": hex::encode(&committed_blob)}))],
        },
        TestStep::MintBlock { description: "Confirm committed-state restoration".into() },
        TestStep::CallContractFitsh { description: "Pin the restored blob and root".into(), password: MAIN.into(), fee: FEE.into(), gas_max: GAS,
            lib_bindings: vec![("Bridge".into(), "BridgeRecovery".into())],
            fit_body: "assert size(Bridge.view_blob()) == (116 as u64)\nassert size(Bridge.view_root()) == (20 as u64)\nassert size(Bridge.view_rent()) > (0 as u64)\nreturn 0".into() },
        TestStep::MintBlock { description: "Confirm restored storage views".into() },
        TestStep::Verify { description: "Expired state was restored from the exact committed bytes".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify { description: "Bridge HUSD remains fully custodied after recovery".into(), assertion: Assertion::BalanceEquals { address: "{{BridgeRecovery}}".into(), asset: format!("asset:{SERIAL}"), expected: SUPPLY.to_string() } },
    ]);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FACT.HACASH.BRIDGE.RECOVERY", "Fact HACASH bridge committed-state recovery", "Uses a short-rent copy of HACDLabsBridge to expire storage, then exercises restore_committed_state with the exact blob whose root was committed at deployment.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P1).with_tags(TestTags::new().security()),
        contracts: vec![bridge], steps,
    }));
}
