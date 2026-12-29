use crate::testing::registry::TestRegistry;
use crate::testing::types::{
    Assertion, ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};
use crate::tests::SimpleTestCase;

pub const CONTRACT_SRC: &str = include_str!("contract/HacdsDeFi4000.loc.fitsh");
pub const SCORE_SUM_HCF1: &[u8] = include_bytes!("contract/score_sum.hcf1");

pub const HACDS_SERIAL: u64 = 3000;

pub const HACDS_SUPPLY: u64 = 5_963_298_700_000_000;

pub const CONTRACT_NAME: &str = "HacdsDeFi";

pub const SEED_NONCE: u32 = 0x4844_4001;

pub mod lifecycle;

pub fn contract_source() -> ContractSource {
    ContractSource::new(CONTRACT_NAME, CONTRACT_SRC)
        .with_rv64im_kernel("score_sum", SCORE_SUM_HCF1.to_vec())
        .with_nonce(SEED_NONCE)
}

pub fn deploy_candidate_source() -> ContractSource {
    ContractSource::new(CONTRACT_NAME, CONTRACT_SRC)
        .with_rv64im_kernel("score_sum", SCORE_SUM_HCF1.to_vec())
}

#[test]
fn contract_snapshot_compiles_with_rv64im_kernel() {
    let refs: Vec<(&str, Vec<u8>)> = vec![("score_sum", SCORE_SUM_HCF1.to_vec())];
    let (compiled, warnings) = vm::fitshc::compile_with_rv64im_and_warnings(
        CONTRACT_SRC,
        &refs,
        &mainnet::params::address_policy(),
    )
    .expect("contract snapshot compiles with the embedded score_sum kernel");
    let (contract_obj, _maps, name) = compiled;
    let sto = contract_obj.into_sto();
    let bytes = field::Encode::encode(&sto);
    eprintln!(
        "compiled {name}: contract bytes {}, warnings {}",
        bytes.len(),
        warnings.len()
    );
    assert_eq!(name, "HacdsDeFi");
    assert!(
        bytes.len() > 4096,
        "a substantial contract, got {} bytes",
        bytes.len()
    );
    for w in &warnings {
        eprintln!("warning: {w}");
    }
}

#[test]
fn deploy_tx_size_probe() {
    use crate::wire::Builder;
    use field::{Address, Amount, BytesW1, Encode, Fold64, Uint1, Uint4};

    let refs: Vec<(&str, Vec<u8>)> = vec![("score_sum", SCORE_SUM_HCF1.to_vec())];
    let (compiled, _warnings) = vm::fitshc::compile_with_rv64im_and_warnings(
        CONTRACT_SRC,
        &refs,
        &mainnet::params::address_policy(),
    )
    .expect("compile");
    let (contract_obj, _maps, _name) = compiled;
    let sto = contract_obj.into_sto();
    let size = field::Encode::encode(&sto).len();

    let acc = sys::Account::create_by_password("123457").unwrap();
    let deployer = Address::from(*acc.address());
    let nonce = Uint4::from(1);
    let caddr =
        vm::ContractAddress::calculate(&deployer, &nonce, &mainnet::params::address_policy())
            .unwrap();
    let fee = Amount::from("1:248").unwrap();

    let metadata = field::AssetSmelt {
        serial: Fold64::from(HACDS_SERIAL).unwrap(),
        supply: Fold64::from(HACDS_SUPPLY).unwrap(),
        decimal: Uint1::from(0),
        issuer: *caddr,
        ticket: BytesW1::from(b"HACDS4000".to_vec()).unwrap(),
        name: BytesW1::from(b"HACDS".to_vec()).unwrap(),
    };
    let asset =
        ::protocol::mainnet::asset::AssetCreate::new(metadata, Amount::from("1:248").unwrap());

    let mut deploy = crate::wire::deploy_action();
    deploy.nonce = nonce;
    deploy.contract = sto;
    deploy.protocol_cost = Amount::unit232(10_254);

    let mut trs = Builder::standard_by(
        base::types::TX_TYPE_3,
        deployer,
        fee,
        crate::wire::curtimes(),
    )
    .expect("type-3 transaction");
    trs.push_action(mainnet::Action::AssetCreate(asset))
        .unwrap();
    trs.push_action(mainnet::Action::ContractDeploy(deploy))
        .unwrap();
    trs.set_gas_max(hacash_params::TX_GAS_BUDGET_CAP_BYTE)
        .expect("standard transaction");
    trs.fill_sign_account(&acc, &mainnet::params::address_policy())
        .unwrap();
    let trs = trs.build();

    let max = mainnet::MAX_TX_SIZE;
    eprintln!(
        "deploy tx: contract bytes {}, tx size {}, max_tx_size {}, headroom {}",
        size,
        trs.size(),
        max,
        max as i64 - trs.size() as i64
    );

    assert!(
        trs.size() > max,
        "the deploy tx unexpectedly fits the {max}-byte limit ({} bytes); \
         remove the genesis seed and deploy through the real path",
        trs.size()
    );
}

pub(crate) const CALL_GAS_MAX: u8 = hacash_params::TX_GAS_BUDGET_CAP_BYTE;

fn deploy_with_asset_step(description: &str) -> TestStep {
    TestStep::DeployContractWithAsset {
        contract_name: CONTRACT_NAME.to_string(),
        description: description.to_string(),
        serial: HACDS_SERIAL,
        supply: HACDS_SUPPLY,
        decimal: 0,
        ticket: "HACDS4000".to_string(),
        name: "HACDS".to_string(),
        asset_protocol_cost: "1:248".to_string(),
        fee: "1:248".to_string(),
        gas_max: CALL_GAS_MAX,
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACDS.4000.DEPLOY.ADMISSION",
            "HacdsDeFi4000 deploy is rejected by the tx size limit",
            "Submit the real atomic AssetCreate+Deploy tx and require the node to reject it with the 16 KiB limit",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![deploy_candidate_source()],
        steps: vec![TestStep::ExpectStepFailure {
            description: "Admission must fail on tx size".to_string(),
            error_contains: Some("transaction wire size exceeds the ingress limit".to_string()),
            step: Box::new(deploy_with_asset_step(
                "Issue HACDS (serial 3000) and deploy HacdsDeFi atomically",
            )),
        }],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACDS.4000.SEED.VIEW",
            "HacdsDeFi4000 genesis fixture is callable",
            "Read every zero-state view and the issued asset balance of the seeded contract",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![contract_source()],
        steps: vec![
            TestStep::CallContractFitsh {
                description: "Read the seeded contract's zero state and asset balance".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: CALL_GAS_MAX,
                lib_bindings: vec![(CONTRACT_NAME.to_string(), CONTRACT_NAME.to_string())],
                fit_body: r#"
assert HacdsDeFi.total_staked(0 as u128) == (0 as u128)
assert HacdsDeFi.total_staked(1 as u128) == (0 as u128)
assert HacdsDeFi.amm_reserves() == (0 as u128)
assert HacdsDeFi.amm_reserve_ds() == (0 as u128)
assert HacdsDeFi.hacd_count() == (0 as u128)
assert HacdsDeFi.hacd_score_total() == (0 as u128)
assert HacdsDeFi.hcut() == (1000000000000 as u128)
assert HacdsDeFi.lcut() == (1000000000000 as u128)
assert HacdsDeFi.pool_price() == (0 as u128)
assert HacdsDeFi.lp_total() == (0 as u128)
assert HacdsDeFi.total_debt() == (0 as u128)
assert HacdsDeFi.borrow_paused() == (0 as u128)
assert HacdsDeFi.ref_price_of() == (0 as u128)
assert HacdsDeFi.ref_height() == (0 as u128)
assert HacdsDeFi.liq_coll_ratio() == (160 as u128)
assert HacdsDeFi.borrow_coll_ratio() == (200 as u128)
var me = tx_main_addr()
assert HacdsDeFi.balance_ds(me) == (0 as u128)
assert HacdsDeFi.balance_hac(me) == (0 as u128)
assert HacdsDeFi.lp_share_of(me) == (0 as u128)
assert HacdsDeFi.loan_debt_of(me) == (0 as u128)
assert HacdsDeFi.loan_coll_of(me) == (0 as u128)
assert balance_fungible({{HacdsDeFi}}, u64_to_fold64(3000)) == (5963298700000000 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the read-only call".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after the read-only call".to_string(),
            },
            TestStep::Verify {
                description: "Verify the seeded instance answered".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    lifecycle::register(registry);
}
