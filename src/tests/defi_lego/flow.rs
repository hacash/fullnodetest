use crate::testing::*;
use field::Address;
use serde_json::json;
use sys::Account;

const HACDS_SERIAL: u64 = 11;
const HACDS_UNIT: u64 = 100_000_000;
const HACDS_TOTAL: u64 = 1_677_721_600_000_000;
const CALL_GAS: u8 = 255;

const USER_ADDRESS: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const HUSD_SERIAL: u64 = 20;
const HAC_HUSD_LP_SERIAL: u64 = 21;
const LP_CAP: u64 = 1_000_000_000_000;
const INITIAL_HAC_ZHU: u64 = 100_000_000;
const INITIAL_HUSD: u64 = 100_000_000;

fn fragment_source(serial: u64) -> String {
    hacds_fragment_contract().replace("const SERIAL = 1025", &format!("const SERIAL = {}", serial))
}

fn lending_pool_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn fragment_provision_steps(serial: u64) -> Vec<TestStep> {
    vec![
        TestStep::EnsureMinHeight {
            description: format!("Reach the AssetCreate serial-{} eligibility window", serial),
            min_height: serial.saturating_sub(5),
            password: "123457".into(),
            fee: "1:248".into(),
            to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
        },
        deploy_with_asset("Frag", serial, HACDS_TOTAL, 8, &format!("HDS{serial}")),
        TestStep::MintBlock {
            description: "Confirm atomic fragment asset issuance and deployment".into(),
        },
    ]
}

fn split_maincall(serial: u64, diamond: &str) -> TestStep {
    split_maincall_as("123457", serial, diamond)
}

fn split_maincall_as(password: &str, serial: u64, diamond: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("Split {} in one maincall", diamond),
        password: password.into(),
        fee: "1:248".into(),
        gas_max: CALL_GAS,
        lib_bindings: vec![("Frag".into(), "Frag".into())],
        fit_body: format!(
            r#"
var frag = {{{{Frag}}}}
transfer_hacd_to(frag, 0x01 ++ "{}")
transfer_asset_from(frag, pack_asset({} as u64, {} as u64))
return 0
"#,
            diamond, serial, HACDS_UNIT
        ),
    }
}

fn hac_husd_pair_source() -> String {
    asset_pair_source(1, HUSD_SERIAL, HAC_HUSD_LP_SERIAL)
}

fn asset_pair_source(side0: u64, side1: u64, lp_serial: u64) -> String {
    asset_pair_cpmm_base_contract()
        .replacen(
            "1 as u64,                       // serial0 = HAC (serial 1 is a convention, not an on-chain asset lookup)",
            &format!("{} as u64,                       // fixture side0", side0),
            1,
        )
        .replacen(
            "1001 as u64,                    // serial1 = HUSD (placeholder reference; replace with the real on-chain serial before deploy)",
            &format!("{} as u64,                    // fixture side1", side1),
            1,
        )
        .replacen(
            "1025 as u64,                    // LP serial (the one created with this pool address as issuer)",
            &format!("{} as u64,                    // fixture LP serial", lp_serial),
            1,
        )
        .replacen(
            "100_00000000_00000000 as u64,   // LP fixed supply, must = AssetCreate supply",
            &format!("{} as u64,   // fixture LP fixed supply", LP_CAP),
            1,
        )
}

fn asset_create(
    serial: u64,
    supply: u64,
    decimal: u8,
    issuer: &str,
    ticket: &str,
    name: &str,
) -> ActionData {
    ActionData::new(
        16,
        "AssetCreate",
        json!({
            "serial": serial,
            "supply": supply,
            "decimal": decimal,
            "issuer": issuer,
            "ticket": ticket,
            "name": name,
            "protocol_cost": "1:248"
        }),
    )
}

fn deploy_with_asset(
    contract_name: &str,
    serial: u64,
    supply: u64,
    decimal: u8,
    ticket: &str,
) -> TestStep {
    TestStep::DeployContractWithAsset {
        contract_name: contract_name.into(),
        description: format!("Atomically issue LP asset {serial} and deploy {contract_name}"),
        serial,
        supply,
        decimal,
        ticket: ticket.into(),
        name: ticket.into(),
        asset_protocol_cost: "1:248".into(),
        fee: "1:248".into(),
        gas_max: CALL_GAS,
    }
}

fn address_of(password: &str) -> String {
    let account = Account::create_by_password(password).expect("deterministic fixture account");
    Address::from(*account.address()).to_readable()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.LEGO.FRAG.1",
            "HACDS fragment pool: same-maincall split and exact accounting",
            "Creates HACDS for the predicted pool address, deploys the production fragment contract, then splits one HACD and verifies its 1:1 terminal balances.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Frag", &fragment_source(HACDS_SERIAL))],
        steps: {
            let mut steps = fragment_provision_steps(HACDS_SERIAL);
            steps.extend(vec![

            split_maincall(HACDS_SERIAL, "VMMNZA"),
            TestStep::MintBlock {
                description: "Confirm the single maincall split".into(),
            },
            TestStep::Verify {
                description: "Split maincall succeeded".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Fragment now holds exactly one HACD".into(),
                assertion: Assertion::BalanceEquals {
                    address: "{{Frag}}".into(),
                    asset: "diamond".into(),
                    expected: "1".into(),
                },
            },
            TestStep::Verify {
                description: "U received exactly one HACDS unit".into(),
                assertion: Assertion::BalanceEquals {
                    address: USER_ADDRESS.into(),
                    asset: format!("asset:{}", HACDS_SERIAL),
                    expected: HACDS_UNIT.to_string(),
                },
            },
            TestStep::Verify {
                description: "Fragment stock reduced by exactly one HACDS unit".into(),
                assertion: Assertion::BalanceEquals {
                    address: "{{Frag}}".into(),
                    asset: format!("asset:{}", HACDS_SERIAL),
                    expected: (HACDS_TOTAL - HACDS_UNIT).to_string(),
                },
            },
            ]);
            steps
        },
    }));

    let n3_serial = HACDS_SERIAL + 1;
    let mut n3_steps = fragment_provision_steps(n3_serial);
    n3_steps.push(split_maincall(n3_serial, "TUSETH"));
    n3_steps.push(TestStep::MintBlock {
        description: "Confirm N3 setup split".into(),
    });
    n3_steps.push(TestStep::SnapshotBalances {
        description: "Snapshot fragment and user before forbidden bidirectional operation".into(),
        snapshot: "n3-before".into(),
        balances: vec![
            BalanceTarget {
                address: USER_ADDRESS.into(),
                asset: "diamond".into(),
            },
            BalanceTarget {
                address: USER_ADDRESS.into(),
                asset: format!("asset:{}", n3_serial),
            },
            BalanceTarget {
                address: "{{Frag}}".into(),
                asset: "diamond".into(),
            },
            BalanceTarget {
                address: "{{Frag}}".into(),
                asset: format!("asset:{}", n3_serial),
            },
        ],
    });
    n3_steps.push(TestStep::CallContractFitsh {
        description: "N3: split then redeem through the same fragment in one maincall".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: CALL_GAS,
        lib_bindings: vec![("Frag".into(), "Frag".into())],
        fit_body: format!(
            r#"
var frag = {{{{Frag}}}}
transfer_hacd_to(frag, 0x01 ++ "KYBZEV")
transfer_asset_to(frag, pack_asset({} as u64, {} as u64))
transfer_hacd_from(frag, 0x01 ++ "TUSETH")
return 0
"#,
            n3_serial, HACDS_UNIT
        ),
    });
    n3_steps.push(TestStep::MintBlock {
        description: "Execute forbidden N3 maincall (must reject)".into(),
    });
    n3_steps.push(TestStep::Verify {
        description: "N3 was rejected by the fragment deferred-registration guard".into(),
        assertion: Assertion::TxFailure {
            error_contains: Some("duplicate deferred cleanup hook registration".into()),
        },
    });
    n3_steps.push(TestStep::VerifyBalancesUnchanged {
        description: "N3 rejection rolled back every touched fragment/user balance".into(),
        snapshot: "n3-before".into(),
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.LEGO.N3",
            "Fragment cannot split and redeem in one maincall",
            "Seeds one fragment position, then attempts two inbound directions in a single transaction and proves the rejected transaction leaves no balance change.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Frag", &fragment_source(n3_serial))],
        steps: n3_steps,
    }));

    let n4_serial = n3_serial + 1;

    const N4_PASSWORD: &str = "defi_lego_n4_isolated";
    let n4_user = address_of(N4_PASSWORD);
    let mut n4_steps = vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated N4 signer".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": n4_user, "zhu": 100_000_000_000u64 }),
            )],
        },
        TestStep::MintBlock {
            description: "Confirm N4 signer funding".into(),
        },
        TestStep::TransferHACD {
            description: "Give the isolated N4 signer the diamond it will supply".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            contract_address: n4_user.clone(),
            diamond_name: "ZSVZKZ".into(),
            amount: 1,
        },
        TestStep::MintBlock {
            description: "Confirm N4 diamond transfer".into(),
        },
        TestStep::EnsureMinHeight {
            description: format!(
                "Reach the AssetCreate serial-{} eligibility window",
                n4_serial
            ),
            min_height: n4_serial.saturating_sub(5),
            password: "123457".into(),
            fee: "1:248".into(),
            to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
        },
        deploy_with_asset(
            "Frag",
            n4_serial,
            HACDS_TOTAL,
            8,
            &format!("HDS{n4_serial}"),
        ),
        TestStep::MintBlock {
            description: "Confirm atomic N4 fragment asset issuance and deployment".into(),
        },
        split_maincall_as(N4_PASSWORD, n4_serial, "ZSVZKZ"),
        TestStep::MintBlock {
            description: "Confirm N4 setup split".into(),
        },
    ];
    n4_steps.push(TestStep::SnapshotBalances {
        description: "Snapshot balances before forbidden fragment outflow".into(),
        snapshot: "n4-before".into(),
        balances: vec![
            BalanceTarget {
                address: n4_user.clone(),
                asset: "diamond".into(),
            },
            BalanceTarget {
                address: n4_user.clone(),
                asset: format!("asset:{}", n4_serial),
            },
            BalanceTarget {
                address: "{{Frag}}".into(),
                asset: "diamond".into(),
            },
            BalanceTarget {
                address: "{{Frag}}".into(),
                asset: format!("asset:{}", n4_serial),
            },
        ],
    });
    n4_steps.push(TestStep::CallContractFitsh {
        description: "N4: try to take HACDS before supplying HACD".into(),
        password: N4_PASSWORD.into(),
        fee: "1:248".into(),
        gas_max: CALL_GAS,
        lib_bindings: vec![("Frag".into(), "Frag".into())],
        fit_body: format!(
            r#"
var frag = {{{{Frag}}}}
transfer_asset_from(frag, pack_asset({} as u64, {} as u64))
transfer_hacd_to(frag, 0x01 ++ "ZSVZKZ")
return 0
"#,
            n4_serial, HACDS_UNIT
        ),
    });
    n4_steps.push(TestStep::MintBlock {
        description: "Execute forbidden N4 maincall (must reject)".into(),
    });
    n4_steps.push(TestStep::Verify {
        description: "N4 was rejected before an unbacked fragment outflow could settle".into(),
        assertion: Assertion::TxFailure {
            error_contains: Some("ThrowAbort(652): VM return failed: nil".to_string()),
        },
    });
    n4_steps.push(TestStep::VerifyBalancesUnchanged {
        description: "N4 rejection restored every touched balance".into(),
        snapshot: "n4-before".into(),
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.LEGO.N4",
            "Fragment rejects output-before-input",
            "Attempts an HACDS outflow before the matching HACD input inside one maincall and proves full rollback.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Frag", &fragment_source(n4_serial))],
        steps: n4_steps,
    }));

    const AMM_PASSWORD: &str = "defi_lego_amm_liquidity";
    let amm_user = address_of(AMM_PASSWORD);
    let amm_steps = vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated AMM liquidity provider".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": amm_user, "zhu": 100_000_000_000u64 }),
            )],
        },
        TestStep::MintBlock {
            description: "Confirm AMM provider funding".into(),
        },
        TestStep::EnsureMinHeight {
            description: "Reach the serial-21 AssetCreate eligibility window".into(),
            min_height: HAC_HUSD_LP_SERIAL - 5,
            password: "123457".into(),
            fee: "1:248".into(),
            to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
        },
        TestStep::SubmitTransaction {
            description: "Issue fixture HUSD".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![asset_create(
                HUSD_SERIAL,
                LP_CAP,
                8,
                amm_user.as_str(),
                "HUSD20",
                "Fixture HUSD",
            )],
        },
        TestStep::MintBlock {
            description: "Confirm HUSD issuance".into(),
        },
        deploy_with_asset("Pool", HAC_HUSD_LP_SERIAL, LP_CAP, 6, "LP21"),
        TestStep::MintBlock {
            description: "Confirm atomic LP issuance and empty-pool deployment".into(),
        },
        TestStep::CallContractFitsh {
            description: "Initialize HAC/HUSD liquidity in one maincall".into(),
            password: AMM_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Pool".into(), "Pool".into())],
            fit_body: format!(
                r#"
var pool = {{{{Pool}}}}
var q = Pool.quote_add(0, {} as u64, {} as u64)
Pool.prepare_add(0, {} as u64, q[0] as u64, q[1] as u64, {}, block_height() + 100)
transfer_hac_to(pool, zhu_to_hac({} as u64))
transfer_asset_to(pool, Pool.pack_amount(1, q[0] as u64))
transfer_asset_from(pool, Pool.pack_amount(2, q[1] as u64))
return 0
"#,
                INITIAL_HAC_ZHU, INITIAL_HUSD, INITIAL_HAC_ZHU, amm_user, INITIAL_HAC_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Confirm initial liquidity maincall".into(),
        },
        TestStep::Verify {
            description: "Initial liquidity maincall succeeded".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::Verify {
            description: "Pool HAC reserve matches initial add".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Pool}}".into(),
                asset: "hacash".into(),
                expected: "1:248".into(),
            },
        },
        TestStep::Verify {
            description: "Pool HUSD reserve matches initial add".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Pool}}".into(),
                asset: format!("asset:{}", HUSD_SERIAL),
                expected: INITIAL_HUSD.to_string(),
            },
        },
        TestStep::Verify {
            description: "User owns the exact initial LP output".into(),
            assertion: Assertion::BalanceEquals {
                address: amm_user,
                asset: format!("asset:{}", HAC_HUSD_LP_SERIAL),
                expected: INITIAL_HAC_ZHU.to_string(),
            },
        },
    ];
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.LEGO.AMM.1",
            "Production HAC/HUSD pool initial liquidity",
            "Issues real HUSD/LP assets, deploys AssetPairCpmmBase, and adds liquidity in one maincall with reserve and LP accounting.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Pool", &hac_husd_pair_source())],
        steps: amm_steps,
    }));

    const T1_HUSD: u64 = 30;
    const T1_HACDS: u64 = 31;
    const T1_LP: u64 = 32;
    const T1_TOKEN: u64 = 33;
    const T1_LP_TOKEN: u64 = 34;
    const RECIPIENT: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
    const T1_OUT: u64 = 49_924_887;
    const T1_TOKEN_OUT: u64 = 33_233_233;

    const T1_PASSWORD: &str = "defi_lego_t1_isolated";
    let t1_user = address_of(T1_PASSWORD);
    let mut t1_steps = vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated T1 signer".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": t1_user, "zhu": 200_000_000_000u64 }),
            )],
        },
        TestStep::MintBlock {
            description: "Confirm T1 signer funding".into(),
        },
        TestStep::TransferHACD {
            description: "Give the T1 signer the diamond for its liquidity split".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            contract_address: t1_user.clone(),
            diamond_name: "BINZWI".into(),
            amount: 1,
        },
        TestStep::TransferHACD {
            description: "Give the T1 signer the diamond for the composed route".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            contract_address: t1_user.clone(),
            diamond_name: "IXTWBE".into(),
            amount: 1,
        },
        TestStep::TransferHACD {
            description: "Give the T1 signer the diamond for the slippage rejection".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            contract_address: t1_user.clone(),
            diamond_name: "WXBIHH".into(),
            amount: 1,
        },
        TestStep::MintBlock {
            description: "Confirm T1 diamond transfers".into(),
        },
        TestStep::EnsureMinHeight {
            description: "Reach the serial-34 AssetCreate eligibility window".into(),
            min_height: T1_LP_TOKEN - 5,
            password: "123457".into(),
            fee: "1:248".into(),
            to: RECIPIENT.into(),
        },
    ];
    t1_steps.extend([
        TestStep::SubmitTransaction {
            description: "Issue T1 HUSD to the test user".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![asset_create(
                T1_HUSD,
                LP_CAP,
                8,
                t1_user.as_str(),
                "T1USD",
                "T1 HUSD",
            )],
        },
        TestStep::MintBlock {
            description: "Confirm T1 HUSD issuance".into(),
        },
        TestStep::SubmitTransaction {
            description: "Issue T1 target token to the test user".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![asset_create(
                T1_TOKEN,
                LP_CAP,
                8,
                t1_user.as_str(),
                "T1TKN",
                "T1 token",
            )],
        },
        TestStep::MintBlock {
            description: "Confirm T1 target token issuance".into(),
        },
        deploy_with_asset("Frag", T1_HACDS, HACDS_TOTAL, 8, "T1HDS"),
        TestStep::MintBlock {
            description: "Confirm atomic T1 fragment issuance and deployment".into(),
        },
        deploy_with_asset("Pool", T1_LP, LP_CAP, 6, "T1LP"),
        TestStep::MintBlock {
            description: "Confirm atomic T1 LP issuance and pool deployment".into(),
        },
        deploy_with_asset("PoolB", T1_LP_TOKEN, LP_CAP, 6, "T1LPB"),
        TestStep::MintBlock {
            description: "Confirm atomic T1 second-pool LP issuance and deployment".into(),
        },
        split_maincall_as(T1_PASSWORD, T1_HACDS, "BINZWI"),
        TestStep::MintBlock {
            description: "Confirm seed HACDS split for liquidity".into(),
        },
        TestStep::CallContractFitsh {
            description: "Initialize T1 HACDS/HUSD liquidity".into(),
            password: T1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Pool".into(), "Pool".into())],
            fit_body: format!(
                r#"
var pool = {{{{Pool}}}}
var q = Pool.quote_add(0, {} as u64, {} as u64)
Pool.prepare_add(0, {} as u64, q[0] as u64, q[1] as u64, {}, block_height() + 100)
transfer_asset_to(pool, Pool.pack_amount(0, {} as u64))
transfer_asset_to(pool, Pool.pack_amount(1, q[0] as u64))
transfer_asset_from(pool, Pool.pack_amount(2, q[1] as u64))
return 0
"#,
                HACDS_UNIT, INITIAL_HUSD, HACDS_UNIT, t1_user, HACDS_UNIT
            ),
        },
        TestStep::MintBlock {
            description: "Confirm T1 pool liquidity".into(),
        },
        TestStep::Verify {
            description: "T1 setup left no HACDS with U".into(),
            assertion: Assertion::BalanceEquals {
                address: t1_user.clone(),
                asset: format!("asset:{}", T1_HACDS),
                expected: "0".into(),
            },
        },
        TestStep::CallContractFitsh {
            description: "Seed independent HUSD/TOKEN pool for the fragment route".into(),
            password: T1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolB".into(), "PoolB".into())],
            fit_body: format!(
                r#"
var pool = {{{{PoolB}}}}
var q = PoolB.quote_add(0, {} as u64, {} as u64)
PoolB.prepare_add(0, {} as u64, q[0] as u64, q[1] as u64, {}, block_height() + 100)
transfer_asset_to(pool, PoolB.pack_amount(0, {} as u64))
transfer_asset_to(pool, PoolB.pack_amount(1, q[0] as u64))
transfer_asset_from(pool, PoolB.pack_amount(2, q[1] as u64))
return 0
"#,
                INITIAL_HUSD, INITIAL_HUSD, INITIAL_HUSD, t1_user, INITIAL_HUSD
            ),
        },
        TestStep::MintBlock {
            description: "Confirm T1 HUSD/TOKEN liquidity".into(),
        },
        TestStep::SnapshotBalances {
            description: "Snapshot user HUSD before the two-pool fragment route".into(),
            snapshot: "t1-user-husd".into(),
            balances: vec![BalanceTarget {
                address: t1_user.clone(),
                asset: format!("asset:{T1_HUSD}"),
            }],
        },
        TestStep::CallContractFitsh {
            description: "T1: HACD -> HACDS -> HUSD -> TOKEN across two pools in one maincall"
                .into(),
            password: T1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![
                ("Frag".into(), "Frag".into()),
                ("Pool".into(), "Pool".into()),
                ("PoolB".into(), "PoolB".into()),
            ],
            fit_body: format!(
                r#"
var frag = {{{{Frag}}}}
var pool = {{{{Pool}}}}
var pool_b = {{{{PoolB}}}}
var r = {}
var y = Pool.quote_swap(0, {} as u64)
var z = PoolB.quote_swap(0, y)
Pool.prepare_swap(0, {} as u64, y, pool_b, block_height() + 100)
PoolB.prepare_swap(0, y, z, r, block_height() + 100)
transfer_hacd_to(frag, 0x01 ++ "IXTWBE")
transfer_asset_from_to(frag, pool, pack_asset({} as u64, {} as u64))
transfer_asset_from_to(pool, pool_b, Pool.pack_amount(1, y))
transfer_asset_from_to(pool_b, r, PoolB.pack_amount(1, z))
return 0
"#,
                RECIPIENT, HACDS_UNIT, HACDS_UNIT, T1_HACDS, HACDS_UNIT
            ),
        },
        TestStep::MintBlock {
            description: "Confirm T1 composed maincall".into(),
        },
        TestStep::Verify {
            description: "T1 composed maincall succeeded".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::Verify {
            description: "U holds no transient HACDS after direct path".into(),
            assertion: Assertion::BalanceEquals {
                address: t1_user.clone(),
                asset: format!("asset:{}", T1_HACDS),
                expected: "0".into(),
            },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "The user never receives or transiently holds HUSD between route hops"
                .into(),
            snapshot: "t1-user-husd".into(),
        },
        TestStep::Verify {
            description: "R receives the fixed two-pool TOKEN output".into(),
            assertion: Assertion::BalanceEquals {
                address: RECIPIENT.into(),
                asset: format!("asset:{}", T1_TOKEN),
                expected: T1_TOKEN_OUT.to_string(),
            },
        },
        TestStep::Verify {
            description: "Pool HACDS reserve includes the direct fragment outflow".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Pool}}".into(),
                asset: format!("asset:{}", T1_HACDS),
                expected: (2 * HACDS_UNIT).to_string(),
            },
        },
        TestStep::Verify {
            description: "First pool HUSD reserve reflects its exact output".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Pool}}".into(),
                asset: format!("asset:{}", T1_HUSD),
                expected: (INITIAL_HUSD - T1_OUT).to_string(),
            },
        },
        TestStep::Verify {
            description: "Second pool HUSD reserve reflects the direct intermediate input".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{PoolB}}".into(),
                asset: format!("asset:{}", T1_HUSD),
                expected: (INITIAL_HUSD + T1_OUT).to_string(),
            },
        },
        TestStep::Verify {
            description: "Second pool TOKEN reserve paid the fixed output".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{PoolB}}".into(),
                asset: format!("asset:{}", T1_TOKEN),
                expected: (INITIAL_HUSD - T1_TOKEN_OUT).to_string(),
            },
        },
        TestStep::Verify {
            description: "Fragment invariant has two HACD backed by reduced stock".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Frag}}".into(),
                asset: "diamond".into(),
                expected: "2".into(),
            },
        },
        TestStep::Verify {
            description: "Fragment stock is reduced by both split operations".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Frag}}".into(),
                asset: format!("asset:{}", T1_HACDS),
                expected: (HACDS_TOTAL - 2 * HACDS_UNIT).to_string(),
            },
        },
    ]);
    t1_steps.extend([
        TestStep::SnapshotBalances {
            description: "Snapshot fragment, both pools, and recipient before second-hop failure"
                .into(),
            snapshot: "t1-failure-before".into(),
            balances: vec![
                BalanceTarget {
                    address: t1_user.clone(),
                    asset: "diamond".into(),
                },
                BalanceTarget {
                    address: "{{Frag}}".into(),
                    asset: "diamond".into(),
                },
                BalanceTarget {
                    address: "{{Frag}}".into(),
                    asset: format!("asset:{T1_HACDS}"),
                },
                BalanceTarget {
                    address: "{{Pool}}".into(),
                    asset: format!("asset:{T1_HACDS}"),
                },
                BalanceTarget {
                    address: "{{Pool}}".into(),
                    asset: format!("asset:{T1_HUSD}"),
                },
                BalanceTarget {
                    address: "{{PoolB}}".into(),
                    asset: format!("asset:{T1_HUSD}"),
                },
                BalanceTarget {
                    address: "{{PoolB}}".into(),
                    asset: format!("asset:{T1_TOKEN}"),
                },
                BalanceTarget {
                    address: RECIPIENT.into(),
                    asset: format!("asset:{T1_TOKEN}"),
                },
            ],
        },
        TestStep::CallContractFitsh {
            description:
                "Reject the fragment route when the final hop minimum is one unit too high".into(),
            password: T1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![
                ("Frag".into(), "Frag".into()),
                ("Pool".into(), "Pool".into()),
                ("PoolB".into(), "PoolB".into()),
            ],
            fit_body: format!(
                r#"
var frag = {{{{Frag}}}}
var pool = {{{{Pool}}}}
var pool_b = {{{{PoolB}}}}
var r = {RECIPIENT}
var y = Pool.quote_swap(0, {HACDS_UNIT} as u64)
var z = PoolB.quote_swap(0, y)
Pool.prepare_swap(0, {HACDS_UNIT} as u64, y, pool_b, block_height() + 100)
PoolB.prepare_swap(0, y, z + 1, r, block_height() + 100)
transfer_hacd_to(frag, 0x01 ++ "WXBIHH")
transfer_asset_from_to(frag, pool, pack_asset({T1_HACDS} as u64, {HACDS_UNIT} as u64))
transfer_asset_from_to(pool, pool_b, Pool.pack_amount(1, y))
transfer_asset_from_to(pool_b, r, PoolB.pack_amount(1, z))
return 0
"#
            ),
        },
        TestStep::MintBlock {
            description: "Mine fragment two-pool slippage rejection".into(),
        },
        TestStep::Verify {
            description: "Second-hop slippage guard rejected the fragment route".into(),
            assertion: Assertion::TxFailure {
                error_contains: Some("VM return failed: nil".into()),
            },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Failure rolled back the fragment, both pools, and recipient".into(),
            snapshot: "t1-failure-before".into(),
        },
    ]);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEGO.T1", "HACD fragment through two pools", "One maincall splits a HACD and routes HACDS directly through HACDS/HUSD and HUSD/TOKEN pools to a pinned recipient; a second-hop slippage failure proves full rollback.", TestCategory::Contract, ExpectedOutcome::Failure, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Frag", &fragment_source(T1_HACDS)),
            make_contract_source("Pool", &asset_pair_source(T1_HACDS, T1_HUSD, T1_LP)),
            make_contract_source("PoolB", &asset_pair_source(T1_HUSD, T1_TOKEN, T1_LP_TOKEN)),
        ],
        steps: t1_steps,
    }));

    const N1_HUSD: u64 = 40;
    const N1_LP: u64 = 41;
    const N1_PASSWORD: &str = "defi_lego_n1_isolated_user";
    let n1_user = address_of(N1_PASSWORD);
    let mut n1_steps = vec![TestStep::EnsureMinHeight {
        description: "Reach the serial-41 AssetCreate eligibility window".into(),
        min_height: N1_LP - 5,
        password: "123457".into(),
        fee: "1:248".into(),
        to: RECIPIENT.into(),
    }];
    n1_steps.push(TestStep::SubmitTransaction {
        description: "Fund isolated N1 signer for pool seed and maincall fees".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 0,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            json!({ "to": n1_user, "zhu": 100_000_000_000u64 }),
        )],
    });
    n1_steps.push(TestStep::MintBlock {
        description: "Confirm N1 signer funding".into(),
    });
    for (serial, decimal, issuer, ticket, name) in
        [(N1_HUSD, 8, n1_user.as_str(), "N1USD", "N1 HUSD")]
    {
        n1_steps.push(TestStep::SubmitTransaction {
            description: format!("Issue N1 asset {}", serial),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![asset_create(serial, LP_CAP, decimal, issuer, ticket, name)],
        });
        n1_steps.push(TestStep::MintBlock {
            description: format!("Confirm N1 asset {}", serial),
        });
    }
    n1_steps.extend(vec![
        deploy_with_asset("Pool", N1_LP, LP_CAP, 6, "N1LP"),
        TestStep::MintBlock {
            description: "Confirm atomic N1 LP issuance and pool deployment".into(),
        },
        TestStep::CallContractFitsh {
            description: "Seed N1 pair liquidity".into(),
            password: N1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Pool".into(), "Pool".into())],
            fit_body: format!(
                r#"
var pool = {{{{Pool}}}}
var q = Pool.quote_add(0, {} as u64, {} as u64)
Pool.prepare_add(0, {} as u64, q[0] as u64, q[1] as u64, {}, block_height() + 100)
transfer_hac_to(pool, zhu_to_hac({} as u64))
transfer_asset_to(pool, Pool.pack_amount(1, q[0] as u64))
transfer_asset_from(pool, Pool.pack_amount(2, q[1] as u64))
return 0
"#,
                INITIAL_HAC_ZHU, INITIAL_HUSD, INITIAL_HAC_ZHU, n1_user, INITIAL_HAC_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Confirm N1 seed liquidity".into(),
        },
        TestStep::SnapshotBalances {
            description: "Snapshot all N1 touched pool/user balances".into(),
            snapshot: "n1-before".into(),
            balances: vec![
                BalanceTarget {
                    address: n1_user.clone(),
                    asset: "hacash".into(),
                },
                BalanceTarget {
                    address: n1_user.clone(),
                    asset: format!("asset:{}", N1_HUSD),
                },
                BalanceTarget {
                    address: n1_user.clone(),
                    asset: format!("asset:{}", N1_LP),
                },
                BalanceTarget {
                    address: "{{Pool}}".into(),
                    asset: "hacash".into(),
                },
                BalanceTarget {
                    address: "{{Pool}}".into(),
                    asset: format!("asset:{}", N1_HUSD),
                },
                BalanceTarget {
                    address: "{{Pool}}".into(),
                    asset: format!("asset:{}", N1_LP),
                },
            ],
        },
        TestStep::CallContractFitsh {
            description: "N1: prepare swap and add on one AMM in one maincall".into(),
            password: N1_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Pool".into(), "Pool".into())],
            fit_body: format!(
                r#"
var r = {}
Pool.prepare_swap(0, 10000 as u64, 1 as u64, r, block_height() + 100)
Pool.prepare_add(0, 10000 as u64, 1000000 as u64, 1 as u64, r, block_height() + 100)
return 0
"#,
                n1_user
            ),
        },
        TestStep::MintBlock {
            description: "Execute forbidden N1 maincall".into(),
        },
        TestStep::Verify {
            description: "N1 same-pool double operation was rejected".into(),
            assertion: Assertion::TxFailure {
                error_contains: Some("VM return failed: nil".to_string()),
            },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "N1 rejection restores all pool and user balances".into(),
            snapshot: "n1-before".into(),
        },
    ]);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEGO.N1", "AMM rejects two operations in one maincall", "A swap prepare followed by an add prepare on the same production AMM must revert atomically.", TestCategory::Contract, ExpectedOutcome::Failure, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Pool", &asset_pair_source(1, N1_HUSD, N1_LP))], steps: n1_steps,
    }));

    const FLASH_LP: u64 = 51;
    const FLASH_PASSWORD: &str = "defi_lego_flash_liquidity";
    let flash_user = address_of(FLASH_PASSWORD);
    let flash_source = flash_loan_base_contract()
        .replacen("1025 as u64,                    // LP serial (placeholder; replace with the real on-chain serial before deploy)", &format!("{} as u64,                    // fixture LP", FLASH_LP), 1)
        .replacen("100_00000000_00000000 as u64", &format!("{} as u64", LP_CAP), 1);
    let flash_steps = vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated Flash liquidity provider".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": flash_user, "zhu": 100_000_000_000u64 }),
            )],
        },
        TestStep::MintBlock {
            description: "Confirm Flash provider funding".into(),
        },
        TestStep::EnsureMinHeight {
            description: "Reach Flash LP serial eligibility".into(),
            min_height: FLASH_LP - 5,
            password: "123457".into(),
            fee: "1:248".into(),
            to: RECIPIENT.into(),
        },
        deploy_with_asset("Flash", FLASH_LP, LP_CAP, 8, "FLP51"),
        TestStep::MintBlock {
            description: "Confirm atomic Flash LP issuance and deployment".into(),
        },
        TestStep::CallContractFitsh {
            description: "Add Flash HAC liquidity in one maincall".into(),
            password: FLASH_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Flash".into(), "Flash".into())],
            fit_body: format!(
                r#"
var p = {{{{Flash}}}}
var lp = Flash.quote_add(100000000 as u64)
Flash.prepare_add(100000000 as u64, lp, {}, block_height() + 100)
transfer_hac_to(p, zhu_to_hac(100000000 as u64))
transfer_asset_from(p, Flash.pack_amount(1, lp))
return 0
"#,
                flash_user
            ),
        },
        TestStep::MintBlock {
            description: "Confirm Flash liquidity".into(),
        },
        TestStep::CallContractFitsh {
            description: "Borrow and repay HAC with fee in one maincall".into(),
            password: FLASH_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("Flash".into(), "Flash".into())],
            fit_body: format!(
                r#"
var p = {{{{Flash}}}}
var q = Flash.quote_flash(1000000 as u64)
Flash.prepare_flash(1000000 as u64, {}, block_height() + 100)
transfer_hac_from(p, zhu_to_hac(1000000 as u64))
transfer_hac_to(p, zhu_to_hac(q[1] as u64))
return 0
"#,
                flash_user
            ),
        },
        TestStep::MintBlock {
            description: "Confirm Flash borrow/repay".into(),
        },
        TestStep::Verify {
            description: "Intent-based Flash operation succeeded".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::Verify {
            description: "Flash reserve includes its 0.5% fee".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{Flash}}".into(),
                asset: "hacash".into(),
                expected: "100005:243".into(),
            },
        },
        TestStep::Verify {
            description: "Flash LP remains with liquidity provider".into(),
            assertion: Assertion::BalanceEquals {
                address: flash_user,
                asset: format!("asset:{}", FLASH_LP),
                expected: INITIAL_HAC_ZHU.to_string(),
            },
        },
    ];
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEGO.FLASH.1", "Intent FlashLoan borrow and repay", "Production FlashLoanBase uses its op intent across an add and a full borrow/repay transaction.", TestCategory::Contract, ExpectedOutcome::Success, TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Flash", &flash_source)], steps: flash_steps,
    }));

    register_two_pool_route(registry);
}

fn register_two_pool_route(registry: &mut TestRegistry) {
    const HUSD: u64 = 60;
    const TOKEN: u64 = 61;
    const LP_HAC_HUSD: u64 = 62;
    const LP_HUSD_TOKEN: u64 = 63;
    const LP_TOKEN_HAC: u64 = 64;
    const LP_ZAP: u64 = 65;
    const LP_MIGRATION: u64 = 66;
    const LP_SPLIT: u64 = 67;
    const LP_FLASH_ROUTE: u64 = 68;
    const SUPPLY: u64 = 1_000_000_000_000;
    const SEED: u64 = 100_000_000;
    const ROUTE_IN: u64 = 10_000_000;
    const FIRST_OUT: u64 = 9_066_108;
    const FINAL_OUT: u64 = 8_289_618;
    const ZAP_OUT: u64 = 6_395_843;
    const ZAP_POOL_HUSD: u64 = 63_958_430;
    const ROUTE_PASSWORD: &str = "defi_lego_two_pool_route";
    const RECIPIENT: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
    let route_user = address_of(ROUTE_PASSWORD);

    let mut steps = vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated two-pool route signer".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({ "to": route_user, "zhu": 500_000_000_000u64 }),
            )],
        },
        TestStep::MintBlock {
            description: "Confirm route signer funding".into(),
        },
        TestStep::EnsureMinHeight {
            description: "Reach the serial-68 AssetCreate window".into(),
            min_height: LP_FLASH_ROUTE - 5,
            password: "123457".into(),
            fee: "1:248".into(),
            to: RECIPIENT.into(),
        },
    ];

    for (serial, ticket, name) in [
        (HUSD, "MPHUSD", "Multi-pool HUSD"),
        (TOKEN, "MPTKN", "Multi-pool token"),
    ] {
        steps.push(TestStep::SubmitTransaction {
            description: format!("Issue multi-pool fixture asset {}", serial),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![asset_create(
                serial,
                SUPPLY,
                8,
                route_user.as_str(),
                ticket,
                name,
            )],
        });
        steps.push(TestStep::MintBlock {
            description: format!("Confirm multi-pool asset {} issuance", serial),
        });
    }
    for (contract, serial, decimal, ticket) in [
        ("PoolA", LP_HAC_HUSD, 6, "MPLPA"),
        ("PoolB", LP_HUSD_TOKEN, 6, "MPLPB"),
        ("PoolC", LP_TOKEN_HAC, 6, "MPLPC"),
        ("PoolD", LP_ZAP, 6, "MPLPD"),
        ("PoolE", LP_MIGRATION, 6, "MPLPE"),
        ("PoolF", LP_SPLIT, 6, "MPLPF"),
        ("FlashRoute", LP_FLASH_ROUTE, 8, "MPFLP"),
    ] {
        steps.push(deploy_with_asset(contract, serial, SUPPLY, decimal, ticket));
        steps.push(TestStep::MintBlock {
            description: format!("Confirm atomic {} LP issuance and deployment", contract),
        });
    }
    steps.extend([
        TestStep::DeployContract {
            contract_name: "LendingPool".into(),
            description: "Deploy HACD-collateral lending pool for the cross-protocol route".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm lending pool deployment".into(),
        },
        TestStep::DeployContract {
            contract_name: "Vault".into(),
            description: "Deploy vault for the route's net arbitrage proceeds".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Confirm vault deployment".into(),
        },
    ]);

    steps.push(TestStep::CallContractFitsh {
        description: "Seed HAC/HUSD route pool".into(),
        password: ROUTE_PASSWORD.into(),
        fee: "1:248".into(),
        gas_max: CALL_GAS,
        lib_bindings: vec![("PoolA".into(), "PoolA".into())],
        fit_body: format!(
            r#"
var a = {{{{PoolA}}}}
var qa = PoolA.quote_add(0, {SEED} as u64, {SEED} as u64)
PoolA.prepare_add(0, {SEED} as u64, qa[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(a, zhu_to_hac({SEED} as u64))
transfer_asset_to(a, PoolA.pack_amount(1, qa[0] as u64))
transfer_asset_from(a, PoolA.pack_amount(2, qa[1] as u64))
assert balance_asset(a, u64_to_fold64({HUSD} as u64)) == ({SEED} as u64)
return 0
"#
        ),
    });
    steps.extend([
        TestStep::MintBlock { description: "Confirm HAC/HUSD pool seed".into() },
        TestStep::CallContractFitsh {
            description: "Seed HUSD/token route pool".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolB".into(), "PoolB".into())],
            fit_body: format!(r#"
var b = {{{{PoolB}}}}
var qb = PoolB.quote_add(0, {SEED} as u64, {SEED} as u64)
PoolB.prepare_add(0, {SEED} as u64, qb[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(b, PoolB.pack_amount(0, {SEED} as u64))
transfer_asset_to(b, PoolB.pack_amount(1, qb[0] as u64))
transfer_asset_from(b, PoolB.pack_amount(2, qb[1] as u64))
assert balance_asset(b, u64_to_fold64({HUSD} as u64)) == ({SEED} as u64)
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm HUSD/token pool seed".into() },
        TestStep::CallContractFitsh {
            description: "Seed the favorable token/HAC cycle pool".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolC".into(), "PoolC".into())],
            fit_body: format!(r#"
var c = {{{{PoolC}}}}
var q = PoolC.quote_add(0, {SEED} as u64, {cycle_hac} as u64)
PoolC.prepare_add(0, {SEED} as u64, q[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(c, PoolC.pack_amount(0, {SEED} as u64))
transfer_hac_to(c, zhu_to_hac(q[0] as u64))
transfer_asset_from(c, PoolC.pack_amount(2, q[1] as u64))
return 0
"#,
                cycle_hac = SEED * 2
            ),
        },
        TestStep::MintBlock { description: "Confirm token/HAC pool seed".into() },
        TestStep::CallContractFitsh {
            description: "Seed HAC/HUSD zap destination at the fixed zap ratio".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var d = {{{{PoolD}}}}
var q = PoolD.quote_add(0, {SEED} as u64, {ZAP_POOL_HUSD} as u64)
PoolD.prepare_add(0, {SEED} as u64, q[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(d, zhu_to_hac({SEED} as u64))
transfer_asset_to(d, PoolD.pack_amount(1, q[0] as u64))
transfer_asset_from(d, PoolD.pack_amount(2, q[1] as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm zap destination seed".into() },
        TestStep::Verify {
            description: "Seed provider received the exact initial PoolD LP".into(),
            assertion: Assertion::BalanceEquals {
                address: route_user.clone(),
                asset: format!("asset:{LP_ZAP}"),
                expected: "79974014".into(),
            },
        },
        TestStep::CallContractFitsh {
            description: "Seed the destination pool for LP migration".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolE".into(), "PoolE".into())],
            fit_body: format!(r#"
var e = {{{{PoolE}}}}
var q = PoolE.quote_add(0, {SEED} as u64, {ZAP_POOL_HUSD} as u64)
PoolE.prepare_add(0, {SEED} as u64, q[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(e, zhu_to_hac({SEED} as u64))
transfer_asset_to(e, PoolE.pack_amount(1, q[0] as u64))
transfer_asset_from(e, PoolE.pack_amount(2, q[1] as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm migration destination seed".into() },
        TestStep::Verify {
            description: "Migration signer received exact initial PoolE LP".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_MIGRATION}"), expected: "79974014".into() },
        },
        TestStep::CallContractFitsh {
            description: "Seed independent HAC/HUSD pool for split routing".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolF".into(), "PoolF".into())],
            fit_body: format!(r#"
var f = {{{{PoolF}}}}
var q = PoolF.quote_add(0, {SEED} as u64, {two_seed} as u64)
PoolF.prepare_add(0, {SEED} as u64, q[0] as u64, 1 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(f, zhu_to_hac({SEED} as u64))
transfer_asset_to(f, PoolF.pack_amount(1, q[0] as u64))
transfer_asset_from(f, PoolF.pack_amount(2, q[1] as u64))
return 0
"#, two_seed = SEED * 2),
        },
        TestStep::MintBlock { description: "Confirm split-route pool seed".into() },
        TestStep::CallContractFitsh {
            description: "Seed HAC liquidity for flash-funded multi-pool route".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("FlashRoute".into(), "FlashRoute".into())],
            fit_body: format!(r#"
var flash = {{{{FlashRoute}}}}
var lp = FlashRoute.quote_add({SEED} as u64)
FlashRoute.prepare_add({SEED} as u64, lp, {route_user}, block_height() + 100)
transfer_hac_to(flash, zhu_to_hac({SEED} as u64))
transfer_asset_from(flash, FlashRoute.pack_amount(1, lp))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm FlashRoute liquidity".into() },
        TestStep::CallContractFitsh {
            description: "Provide loan liquidity to the collateral pool".into(),
            password: ROUTE_PASSWORD.into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
            fit_body: r#"
var lender = {{LendingPool}}
transfer_hac_to(lender, zhu_to_hac(1000000000 as u64))
assert LendingPool.get_total_deposited() == (1000000000 as u128)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Confirm collateral pool liquidity deposit".into() },
        TestStep::CallContractFitsh {
            description: "Lock one HACD as collateral for the cross-protocol borrow".into(),
            password: "123457".into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
            fit_body: r#"
var lender = {{LendingPool}}
var names = "VIVSNZ"
assert size(names) == (6 as u64)
transfer_hacd_to(lender, 0x01 ++ names)
assert LendingPool.get_collateral(tx_main_addr()) == (1 as u64)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Confirm collateral deposit".into() },
        TestStep::CallContractFitsh {
            description: "Swap HAC through two pools with direct intermediate settlement".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var first = PoolA.quote_swap(0, {ROUTE_IN} as u64)
var second = PoolB.quote_swap(0, first)
PoolA.prepare_swap(0, {ROUTE_IN} as u64, first, b, block_height() + 100)
PoolB.prepare_swap(0, first, second, {RECIPIENT}, block_height() + 100)
transfer_hac_to(a, zhu_to_hac({ROUTE_IN} as u64))
transfer_asset_from_to(a, b, pack_asset({HUSD} as u64, first))
transfer_asset_from_to(b, {RECIPIENT}, pack_asset({TOKEN} as u64, second))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm successful two-pool route".into() },
        TestStep::Verify { description: "Two-pool route transaction succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify {
            description: "Final recipient received the fixed two-hop output".into(),
            assertion: Assertion::BalanceEquals { address: RECIPIENT.into(), asset: format!("asset:{TOKEN}"), expected: FINAL_OUT.to_string() },
        },
        TestStep::Verify {
            description: "PoolA paid the exact first-hop HUSD output".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}"), expected: (SEED - FIRST_OUT).to_string() },
        },
        TestStep::Verify {
            description: "PoolB received the exact first-hop HUSD amount".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolB}}".into(), asset: format!("asset:{HUSD}"), expected: (SEED + FIRST_OUT).to_string() },
        },
        TestStep::Verify {
            description: "PoolB retained the exact second-hop token reserve".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolB}}".into(), asset: format!("asset:{TOKEN}"), expected: (SEED - FINAL_OUT).to_string() },
        },
        TestStep::CallContractFitsh {
            description: "Execute a profitable three-pool closed route".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into()), ("PoolC".into(), "PoolC".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var c = {{{{PoolC}}}}
PoolA.prepare_swap(0, {ROUTE_IN} as u64, 7556980 as u64, b, block_height() + 100)
PoolB.prepare_swap(0, 7556980 as u64, 5926002 as u64, c, block_height() + 100)
PoolC.prepare_swap(0, 5926002 as u64, 11157252 as u64, {cycle_recipient}, block_height() + 100)
transfer_hac_to(a, zhu_to_hac({ROUTE_IN} as u64))
transfer_asset_from_to(a, b, pack_asset({HUSD} as u64, 7556980 as u64))
transfer_asset_from_to(b, c, pack_asset({TOKEN} as u64, 5926002 as u64))
transfer_hac_from_to(c, {cycle_recipient}, zhu_to_hac(11157252 as u64))
return 0
"#, cycle_recipient = address_of("defi_lego_cycle_recipient")),
        },
        TestStep::MintBlock { description: "Confirm three-pool closed route".into() },
        TestStep::Verify { description: "Three-pool route returns more HAC than input".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify { description: "Closed route paid its exact HAC output".into(), assertion: Assertion::BalanceEquals { address: address_of("defi_lego_cycle_recipient"), asset: "hacash".into(), expected: "11157252:240".into() } },
        TestStep::Verify {
            description: "PoolC reserve reflects the exact HAC paid by the closed route".into(),
            assertion: Assertion::BalanceEquals {
                address: "{{PoolC}}".into(),
                asset: "hacash".into(),
                expected: "188842748:240".into(),
            },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot the markets before the now-loss-making closed route is rejected".into(),
            snapshot: "cycle-loss-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: "{{PoolC}}".into(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: "{{PoolC}}".into(), asset: "hacash".into() },
                BalanceTarget { address: address_of("defi_lego_cycle_loss_recipient"), asset: "hacash".into() },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject a three-pool cycle whose final output cannot repay its HAC input".into(),
            password: ROUTE_PASSWORD.into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into()), ("PoolC".into(), "PoolC".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var c = {{{{PoolC}}}}
var r = {loss_recipient}
var x = PoolA.quote_swap(0, {ROUTE_IN} as u64)
var y = PoolB.quote_swap(0, x)
var z = PoolC.quote_swap(0, y)
assert z < ({ROUTE_IN} as u64)
PoolA.prepare_swap(0, {ROUTE_IN} as u64, x, b, block_height() + 100)
PoolB.prepare_swap(0, x, y, c, block_height() + 100)
PoolC.prepare_swap(0, y, {ROUTE_IN} as u64, r, block_height() + 100)
return 0
"#,
                loss_recipient = address_of("defi_lego_cycle_loss_recipient"),
            ),
        },
        TestStep::MintBlock { description: "Mine the loss-making closed-cycle rejection".into() },
        TestStep::Verify { description: "The break-even HAC floor rejected the loss-making cycle".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
        TestStep::VerifyBalancesUnchanged { description: "Rejected loss-making cycle left all pools and accounts unchanged".into(), snapshot: "cycle-loss-before".into() },
        TestStep::SnapshotBalances {
            description: "Snapshot all three markets before the closed-route final min-out failure".into(),
            snapshot: "cycle-failure-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: "{{PoolC}}".into(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: "{{PoolC}}".into(), asset: "hacash".into() },
                BalanceTarget { address: address_of("defi_lego_cycle_failure_recipient"), asset: "hacash".into() },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject a closed three-pool route when only its final HAC minimum is one unit high".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into()), ("PoolC".into(), "PoolC".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var c = {{{{PoolC}}}}
var r = {cycle_failure_recipient}
var x = PoolA.quote_swap(0, {ROUTE_IN} as u64)
var y = PoolB.quote_swap(0, x)
var z = PoolC.quote_swap(0, y)
PoolA.prepare_swap(0, {ROUTE_IN} as u64, x, b, block_height() + 100)
PoolB.prepare_swap(0, x, y, c, block_height() + 100)
PoolC.prepare_swap(0, y, z + 1, r, block_height() + 100)
transfer_hac_to(a, zhu_to_hac({ROUTE_IN} as u64))
transfer_asset_from_to(a, b, pack_asset({HUSD} as u64, x))
transfer_asset_from_to(b, c, pack_asset({TOKEN} as u64, y))
transfer_hac_from_to(c, r, zhu_to_hac(z))
return 0
"#,
                cycle_failure_recipient = address_of("defi_lego_cycle_failure_recipient"),
            ),
        },
        TestStep::MintBlock { description: "Mine three-pool closed route min-out failure".into() },
        TestStep::Verify {
            description: "The final closed-route floor rejected all pool legs".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Closed-route final failure restored all three pools and route accounts".into(),
            snapshot: "cycle-failure-before".into(),
        },
        TestStep::SnapshotBalances {
            description: "Snapshot user's HUSD before the single-asset zap".into(),
            snapshot: "zap-user-husd".into(),
            balances: vec![BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") }],
        },
        TestStep::SnapshotBalances {
            description: "Snapshot all balances before a zap-in with impossible LP minimum".into(),
            snapshot: "zap-in-slippage-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{LP_ZAP}") },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject zap-in one LP unit above the exact mint amount".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var d = {{{{PoolD}}}}
PoolA.prepare_swap(0, 10000000 as u64, {ZAP_OUT} as u64, d, block_height() + 100)
PoolD.prepare_add(0, 10000000 as u64, {ZAP_OUT} as u64, 7997402 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(a, zhu_to_hac(10000000 as u64))
transfer_asset_from_to(a, d, pack_asset({HUSD} as u64, {ZAP_OUT} as u64))
transfer_hac_to(d, zhu_to_hac(10000000 as u64))
transfer_asset_from(d, PoolD.pack_amount(2, 7997401 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Mine zap-in slippage rejection".into() },
        TestStep::Verify {
            description: "Zap-in minimum LP protection rejected the transaction".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Failed zap-in restored the user and both pools".into(),
            snapshot: "zap-in-slippage-before".into(),
        },
        TestStep::CallContractFitsh {
            description: "Zap HAC into PoolD LP through a separate swap pool".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var d = {{{{PoolD}}}}
PoolA.prepare_swap(0, 10000000 as u64, {ZAP_OUT} as u64, d, block_height() + 100)
PoolD.prepare_add(0, 10000000 as u64, {ZAP_OUT} as u64, 7997401 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(a, zhu_to_hac(10000000 as u64))
transfer_asset_from_to(a, d, pack_asset({HUSD} as u64, {ZAP_OUT} as u64))
transfer_hac_to(d, zhu_to_hac(10000000 as u64))
transfer_asset_from(d, PoolD.pack_amount(2, 7997401 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm single-asset zap".into() },
        TestStep::Verify { description: "Single-asset zap succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify {
            description: "Zap minted the fixed PoolD LP amount".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_ZAP}"), expected: "87971415".into() },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "HUSD intermediate was delivered pool-to-pool without changing the user's HUSD".into(),
            snapshot: "zap-user-husd".into(),
        },
        TestStep::Verify {
            description: "Zap swap produced the fixed HUSD output from PoolA".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}"), expected: "76981069".into() },
        },
        TestStep::Verify {
            description: "PoolD received exact HAC side of the zap".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: "hacash".into(), expected: "11:247".into() },
        },
        TestStep::Verify {
            description: "PoolD received exact HUSD side of the zap".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}"), expected: "70354273".into() },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot balances before a zap-out with impossible asset minimum".into(),
            snapshot: "zap-out-slippage-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{LP_ZAP}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject zap-out one HUSD unit above the exact withdrawal".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolD".into(), "PoolD".into())],
            fit_body: r#"
var d = {{PoolD}}
PoolD.prepare_remove(7997401 as u64, 9999999 as u64, 6395843 as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(d, PoolD.pack_amount(2, 7997401 as u64))
transfer_hac_from(d, zhu_to_hac(9999999 as u64))
transfer_asset_from(d, PoolD.pack_amount(1, 6395842 as u64))
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Mine zap-out slippage rejection".into() },
        TestStep::Verify {
            description: "Zap-out minimum asset protection rejected the transaction".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Failed zap-out restored LP and PoolD reserves".into(),
            snapshot: "zap-out-slippage-before".into(),
        },
        TestStep::CallContractFitsh {
            description: "Zap out PoolD LP into HUSD through a distinct CPMM".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var d = {{{{PoolD}}}}
PoolD.prepare_remove(7997401 as u64, 9999999 as u64, 6395842 as u64, tx_main_addr(), block_height() + 100)
PoolA.prepare_swap(0, 9999999 as u64, 5483326 as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(d, PoolD.pack_amount(2, 7997401 as u64))
transfer_hac_from(d, zhu_to_hac(9999999 as u64))
transfer_asset_from(d, PoolD.pack_amount(1, 6395842 as u64))
transfer_hac_to(a, zhu_to_hac(9999999 as u64))
transfer_asset_from(a, PoolA.pack_amount(1, 5483326 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm PoolD LP zap-out".into() },
        TestStep::Verify { description: "PoolD LP zap-out succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify {
            description: "Zap-out consumed exactly the LP minted by zap-in".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_ZAP}"), expected: "79974014".into() },
        },
        TestStep::Verify {
            description: "Combined HUSD output includes both PoolD withdrawal and PoolA swap".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{HUSD}"), expected: "999483962308".into() },
        },
        TestStep::Verify {
            description: "PoolA received the HAC leg and paid the fixed HUSD conversion".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: "hacash".into(), expected: "139999999:240".into() },
        },
        TestStep::Verify {
            description: "PoolA HUSD reserve reflects the zap-out conversion".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}"), expected: "71497743".into() },
        },
        TestStep::Verify {
            description: "PoolD released its exact HAC withdrawal".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: "hacash".into(), expected: "100000001:240".into() },
        },
        TestStep::Verify {
            description: "PoolD released its exact HUSD withdrawal".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}"), expected: "63958431".into() },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot signer HUSD before migrating the remaining PoolD LP".into(),
            snapshot: "migration-husd".into(),
            balances: vec![BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") }],
        },
        TestStep::CallContractFitsh {
            description: "Migrate PoolD liquidity into PoolE atomically".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolD".into(), "PoolD".into()), ("PoolE".into(), "PoolE".into())],
            fit_body: format!(r#"
var d = {{{{PoolD}}}}
var e = {{{{PoolE}}}}
PoolD.prepare_remove(79974014 as u64, 100000001 as u64, 63958431 as u64, e, block_height() + 100)
PoolE.prepare_add(0, 100000001 as u64, 63958431 as u64, 79974014 as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(d, PoolD.pack_amount(2, 79974014 as u64))
transfer_hac_from_to(d, e, zhu_to_hac(100000001 as u64))
transfer_asset_from_to(d, e, pack_asset({HUSD} as u64, 63958431 as u64))
transfer_asset_from(e, PoolE.pack_amount(2, 79974014 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm atomic LP migration".into() },
        TestStep::Verify { description: "LP migration succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::VerifyBalancesUnchanged {
            description: "LP migration delivered assets directly between pools".into(),
            snapshot: "migration-husd".into(),
        },
        TestStep::Verify {
            description: "Old PoolD no longer holds underlying HAC".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: "hacash".into(), expected: "0:0".into() },
        },
        TestStep::Verify {
            description: "Old PoolD no longer holds underlying HUSD".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}"), expected: "0".into() },
        },
        TestStep::Verify {
            description: "Signer holds only the LP minted by the new pool".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_ZAP}"), expected: "0".into() },
        },
        TestStep::Verify {
            description: "New pool LP balance includes seed and migrated liquidity".into(),
            assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_MIGRATION}"), expected: "159948028".into() },
        },
        TestStep::Verify {
            description: "PoolE received the exact migrated HAC reserve".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolE}}".into(), asset: "hacash".into(), expected: "200000001:240".into() },
        },
        TestStep::Verify {
            description: "PoolE received the exact migrated HUSD reserve".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolE}}".into(), asset: format!("asset:{HUSD}"), expected: "127916861".into() },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot source liquidity, swap market, empty destination, and signer before rebalance".into(),
            snapshot: "rebalance-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolE}}".into(), asset: format!("asset:{LP_MIGRATION}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{LP_ZAP}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{LP_MIGRATION}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{LP_ZAP}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolE}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolE}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject three-pool rebalance beyond the resource limit".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolE".into(), "PoolE".into()), ("PoolA".into(), "PoolA".into()), ("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var e = {{{{PoolE}}}}
var a = {{{{PoolA}}}}
var d = {{{{PoolD}}}}
var re = PoolE.quote_remove(10000000 as u64)
var hac_to_swap = (re[0] as u64) / (2 as u64)
var swap_out = PoolA.quote_swap(0, hac_to_swap)
var add = PoolD.quote_add(0, hac_to_swap, (re[1] as u64) + swap_out)
PoolE.prepare_remove(10000000 as u64, re[0] as u64, re[1] as u64, tx_main_addr(), block_height() + 100)
PoolA.prepare_swap(0, hac_to_swap, swap_out, tx_main_addr(), block_height() + 100)
PoolD.prepare_add(0, hac_to_swap, add[0] as u64, add[1] as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(e, PoolE.pack_amount(2, 10000000 as u64))
transfer_hac_from(e, zhu_to_hac(re[0] as u64))
transfer_asset_from(e, PoolE.pack_amount(1, re[1] as u64))
transfer_hac_to(a, zhu_to_hac(hac_to_swap))
transfer_asset_from(a, PoolA.pack_amount(1, swap_out))
transfer_hac_to(d, zhu_to_hac(hac_to_swap))
transfer_asset_to(d, PoolD.pack_amount(1, add[0] as u64))
transfer_asset_from(d, PoolD.pack_amount(2, add[1] as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Mine after over-budget three-pool rebalance".into() },
        TestStep::Verify { description: "Full rebalance exceeds the resource limit".into(), assertion: Assertion::TxFailure { error_contains: Some("OutOfGas(401): resource gas limit exceeded: used 6101 > limit 6100".into()) } },
        TestStep::VerifyBalancesUnchanged { description: "Rejected rebalance restored all three pools and the signer".into(), snapshot: "rebalance-before".into() },
        // With the 6100 resource cap the two signed transactions below each
        // settle independently. Floor both withdrawals from 159948028 LP in
        // circulation. Splitting 12504061 zhu leaves 1 zhu with the signer.
        TestStep::CallContractFitsh {
            description: "Remove PoolE liquidity and swap half of its HAC through PoolA atomically".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolE".into(), "PoolE".into()), ("PoolA".into(), "PoolA".into())],
            fit_body: format!(r#"
var e = {{{{PoolE}}}}
var a = {{{{PoolA}}}}
var to = tx_main_addr()
var deadline = block_height() + 100
var re = PoolE.quote_remove(10000000 as u64)
assert (re[0] as u64) == (12504061 as u64)
assert (re[1] as u64) == (7997401 as u64)
assert PoolA.quote_swap(0, (re[0] as u64) / (2 as u64)) == (3047630 as u64)
PoolE.prepare_remove(10000000 as u64, 12504061 as u64, 7997401 as u64, to, deadline)
PoolA.prepare_swap(0, 6252030 as u64, 3047630 as u64, to, deadline)
transfer_asset_to(e, pack_asset({LP_MIGRATION} as u64, 10000000 as u64))
transfer_hac_from(e, zhu_to_hac(12504061 as u64))
transfer_asset_from(e, pack_asset({HUSD} as u64, 7997401 as u64))
transfer_hac_to(a, zhu_to_hac(6252030 as u64))
transfer_asset_from(a, pack_asset({HUSD} as u64, 3047630 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm atomic source removal and swap".into() },
        TestStep::Verify { description: "Source removal and swap entered the chain".into(), assertion: Assertion::SubmittedTxMined { offset_from_end: 0 } },
        TestStep::Verify { description: "Rebalance consumed exactly the pinned source LP amount".into(), assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_MIGRATION}"), expected: "149948028".into() } },
        TestStep::Verify { description: "Rebalance left the old zap LP fully migrated".into(), assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_ZAP}"), expected: "0".into() } },
        TestStep::Verify { description: "PoolE paid the full HAC withdrawal".into(), assertion: Assertion::BalanceEquals { address: "{{PoolE}}".into(), asset: "hacash".into(), expected: "18749594:241".into() } },
        TestStep::Verify { description: "PoolE paid the full HUSD withdrawal".into(), assertion: Assertion::BalanceEquals { address: "{{PoolE}}".into(), asset: format!("asset:{HUSD}"), expected: "119919460".into() } },
        TestStep::Verify { description: "PoolA received half of the HAC withdrawal rounded down".into(), assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: "hacash".into(), expected: "146252029:240".into() } },
        TestStep::Verify { description: "PoolA paid exactly the swap quote".into(), assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}"), expected: "68450113".into() } },
        TestStep::CallContractFitsh {
            description: "Seed PoolD with the other half of HAC and the combined HUSD proceeds".into(),
            password: ROUTE_PASSWORD.into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("PoolD".into(), "PoolD".into())],
            fit_body: format!(r#"
var d = {{{{PoolD}}}}
var q = PoolD.quote_add(0, 6252030 as u64, (7997401 as u64) + (3047630 as u64))
assert (q[0] as u64) == (11045031 as u64)
assert (q[1] as u64) == (8309865 as u64)
PoolD.prepare_add(0, 6252030 as u64, 11045031 as u64, 8309865 as u64, tx_main_addr(), block_height() + 100)
transfer_hac_to(d, zhu_to_hac(6252030 as u64))
transfer_asset_to(d, pack_asset({HUSD} as u64, 11045031 as u64))
transfer_asset_from(d, pack_asset({LP_ZAP} as u64, 8309865 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm destination deposit".into() },
        TestStep::Verify { description: "Destination deposit entered the chain".into(), assertion: Assertion::SubmittedTxMined { offset_from_end: 0 } },
        TestStep::Verify { description: "Rebalance minted the exact destination LP".into(), assertion: Assertion::BalanceEquals { address: route_user.clone(), asset: format!("asset:{LP_ZAP}"), expected: "8309865".into() } },
        TestStep::Verify { description: "Destination pool received the exact HAC reserve".into(), assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: "hacash".into(), expected: "625203:241".into() } },
        TestStep::Verify { description: "Destination pool received both HUSD proceeds".into(), assertion: Assertion::BalanceEquals { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}"), expected: "11045031".into() } },
        TestStep::VerifyBalancesUnchanged { description: "No HUSD remains with the signer from either leg".into(), snapshot: "migration-husd".into() },
        TestStep::SnapshotBalances {
            description: "Snapshot destination pool and signer before max-input rejection".into(),
            snapshot: "rebalance-max-input-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{LP_ZAP}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolD}}".into(), asset: format!("asset:{LP_ZAP}") },
            ],
        },
        // At this ratio the HUSD quote for 100000 zhu is below the pool's
        // 1000000-unit minimum. Use 1000000 zhu to isolate the max-input check.
        TestStep::CallContractFitsh {
            description: "Reject a destination add whose maximum HUSD input is one unit below the quote".into(),
            password: ROUTE_PASSWORD.into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("PoolD".into(), "PoolD".into())],
            fit_body: r#"
var q = PoolD.quote_add(0, 1000000 as u64, 1000000000 as u64)
assert (q[0] as u64) > (1 as u64)
PoolD.prepare_add(0, 1000000 as u64, (q[0] as u64) - (1 as u64), 0 as u64, tx_main_addr(), block_height() + 100)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Mine destination max-input rejection".into() },
        TestStep::Verify { description: "One-unit-low maximum input rejected liquidity rebalance".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
        TestStep::VerifyBalancesUnchanged { description: "Max-input rejection left destination and signer unchanged".into(), snapshot: "rebalance-max-input-before".into() },
        TestStep::CallContractFitsh {
            description: "Split HAC input across two pools and merge HUSD outputs".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolF".into(), "PoolF".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var f = {{{{PoolF}}}}
PoolA.prepare_swap(0, 5000000 as u64, 2256218 as u64, {split_recipient}, block_height() + 100)
PoolF.prepare_swap(0, 5000000 as u64, 9496594 as u64, {split_recipient}, block_height() + 100)
transfer_hac_to(a, zhu_to_hac(5000000 as u64))
transfer_hac_to(f, zhu_to_hac(5000000 as u64))
transfer_asset_from_to(a, {split_recipient}, pack_asset({HUSD} as u64, 2256218 as u64))
transfer_asset_from_to(f, {split_recipient}, pack_asset({HUSD} as u64, 9496594 as u64))
return 0
"#,
                split_recipient = address_of("defi_lego_split_route_recipient")
            ),
        },
        TestStep::MintBlock { description: "Confirm split-route execution".into() },
        TestStep::Verify {
            description: "Two-pool split route paid the exact merged HUSD output".into(),
            assertion: Assertion::BalanceEquals { address: address_of("defi_lego_split_route_recipient"), asset: format!("asset:{HUSD}"), expected: "11752812".into() },
        },
        TestStep::Verify {
            description: "PoolA reserve reflects its split-route branch".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}"), expected: "66193895".into() },
        },
        TestStep::Verify {
            description: "PoolF reserve reflects its split-route branch".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolF}}".into(), asset: format!("asset:{HUSD}"), expected: "190503406".into() },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot both split branches and recipient before a one-branch minimum failure".into(),
            snapshot: "split-branch-failure-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolF}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolF}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: address_of("defi_lego_split_failure_recipient"), asset: format!("asset:{HUSD}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject split routing when only PoolF's min-out is one unit too high".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolF".into(), "PoolF".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var f = {{{{PoolF}}}}
var ra = {split_recipient}
var rf = {split_failure_recipient}
var qa = PoolA.quote_swap(0, 5000000 as u64)
var qf = PoolF.quote_swap(0, 5000000 as u64)
PoolA.prepare_swap(0, 5000000 as u64, qa, ra, block_height() + 100)
PoolF.prepare_swap(0, 5000000 as u64, qf + 1, rf, block_height() + 100)
transfer_hac_to(a, zhu_to_hac(5000000 as u64))
transfer_hac_to(f, zhu_to_hac(5000000 as u64))
transfer_asset_from_to(a, ra, pack_asset({HUSD} as u64, qa))
transfer_asset_from_to(f, rf, pack_asset({HUSD} as u64, qf))
return 0
"#,
                split_recipient = address_of("defi_lego_split_route_recipient"),
                split_failure_recipient = address_of("defi_lego_split_failure_recipient"),
            ),
        },
        TestStep::MintBlock { description: "Mine split route with one failing branch".into() },
        TestStep::Verify {
            description: "One branch's min-out failure rejected the entire split route".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Split-route rejection rolled back both branches and all recipients".into(),
            snapshot: "split-branch-failure-before".into(),
        },
        TestStep::CallContractFitsh {
            description: "Borrow HAC, arbitrage two CPMM pools, and repay Flash atomically".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("FlashRoute".into(), "FlashRoute".into()), ("PoolF".into(), "PoolF".into()), ("PoolA".into(), "PoolA".into())],
            fit_body: format!(r#"
var flash = {{{{FlashRoute}}}}
var f = {{{{PoolF}}}}
var a = {{{{PoolA}}}}
FlashRoute.prepare_flash(10000000 as u64, {route_user}, block_height() + 100)
PoolF.prepare_swap(0, 10000000 as u64, 16520126 as u64, a, block_height() + 100)
PoolA.prepare_swap(1, 16520126 as u64, 30136366 as u64, {route_user}, block_height() + 100)
transfer_hac_from(flash, zhu_to_hac(10000000 as u64))
transfer_hac_to(f, zhu_to_hac(10000000 as u64))
transfer_asset_from_to(f, a, pack_asset({HUSD} as u64, 16520126 as u64))
transfer_hac_from_to(a, {route_user}, zhu_to_hac(30136366 as u64))
transfer_hac_to(flash, zhu_to_hac(10050000 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Confirm flash-funded two-pool arbitrage".into() },
        TestStep::Verify { description: "Flash-funded two-pool arbitrage succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify {
            description: "Flash reserve increased by exact 0.5% repayment fee".into(),
            assertion: Assertion::BalanceEquals { address: "{{FlashRoute}}".into(), asset: "hacash".into(), expected: "10005:244".into() },
        },
        TestStep::Verify {
            description: "Second pool paid the pinned HAC output".into(),
            assertion: Assertion::BalanceEquals { address: "{{PoolA}}".into(), asset: "hacash".into(), expected: "121115663:240".into() },
        },
        TestStep::SnapshotBalances {
            description: "Snapshot flash reserve and recipient before a missing-repayment attempt".into(),
            snapshot: "flash-underpay-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{FlashRoute}}".into(), asset: "hacash".into() },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject a flash-funded operation that returns without fee repayment".into(),
            password: ROUTE_PASSWORD.into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("FlashRoute".into(), "FlashRoute".into())],
            fit_body: format!(r#"
var flash = {{{{FlashRoute}}}}
FlashRoute.prepare_flash(10000000 as u64, {route_user}, block_height() + 100)
transfer_hac_from(flash, zhu_to_hac(10000000 as u64))
return 0
"#),
        },
        TestStep::MintBlock { description: "Mine flash loan without repayment".into() },
        TestStep::Verify { description: "Deferred flash invariant rejected missing principal and fee".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
        TestStep::VerifyBalancesUnchanged { description: "Missing repayment restored flash reserve and recipient balance".into(), snapshot: "flash-underpay-before".into() },
        TestStep::SnapshotBalances {
            description: "Snapshot loan, arbitrage markets, and vault before lending-to-vault composition".into(),
            snapshot: "lend-vault-before".into(),
            balances: vec![
                BalanceTarget { address: "{{LendingPool}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolF}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolF}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{Vault}}".into(), asset: "hacash".into() },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Borrow HACD-backed HAC, arbitrage two pools, repay, and deposit net proceeds in Vault atomically".into(),
            password: "123457".into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("LendingPool".into(), "LendingPool".into()), ("PoolF".into(), "PoolF".into()), ("PoolA".into(), "PoolA".into()), ("Vault".into(), "Vault".into())],
            fit_body: r#"
var lender = {{LendingPool}}
var f = {{PoolF}}
var a = {{PoolA}}
var vault = {{Vault}}
var loan = 10000000 as u64
LendingPool.prepare_borrow(loan)
transfer_hac_from(lender, zhu_to_hac(loan))
var husd = PoolF.quote_swap(0, loan)
var hac_out = PoolA.quote_swap(1, husd)
assert husd == (13880237 as u64)
assert hac_out == (17359143 as u64)
assert hac_out > loan
PoolF.prepare_swap(0, loan, husd, a, block_height() + 100)
PoolA.prepare_swap(1, husd, hac_out, tx_main_addr(), block_height() + 100)
transfer_hac_to(f, zhu_to_hac(loan))
transfer_asset_from_to(f, a, pack_asset(60 as u64, husd))
transfer_hac_from(a, zhu_to_hac(hac_out))
LendingPool.prepare_repay(loan)
transfer_hac_to(lender, zhu_to_hac(loan))
var profit = hac_out - loan
Vault.deposit_hac(profit)
transfer_hac_to(vault, zhu_to_hac(profit))
assert LendingPool.get_borrowed(tx_main_addr()) == (0 as u128)
assert LendingPool.get_total_borrowed() == (0 as u128)
assert Vault.get_shares(tx_main_addr()) == (profit as u128)
assert Vault.get_total_assets() == (profit as u128)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Confirm lending arbitrage, exact repayment, and Vault deposit".into() },
        TestStep::Verify { description: "Lending-to-two-pool-to-Vault maincall succeeded atomically".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify { description: "Vault received the exact arbitrage profit".into(), assertion: Assertion::BalanceEquals { address: "{{Vault}}".into(), asset: "hacash".into(), expected: "7359143:240".into() } },
        TestStep::SnapshotBalances {
            description: "Snapshot Vault before a different signer attempts to withdraw another user's shares".into(),
            snapshot: "vault-withdraw-auth-before".into(),
            balances: vec![
                BalanceTarget { address: "{{Vault}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{LendingPool}}".into(), asset: "hacash".into() },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject withdrawal by a signer without Vault shares".into(),
            password: "123456".into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("Vault".into(), "Vault".into())],
            fit_body: r#"
Vault.withdraw(7359143 as u128)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Mine unauthorized Vault withdrawal attempt".into() },
        TestStep::Verify { description: "Non-beneficiary Vault withdrawal was rejected".into(), assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) } },
        TestStep::VerifyBalancesUnchanged { description: "Unauthorized withdrawal left Vault and lending funds untouched".into(), snapshot: "vault-withdraw-auth-before".into() },
        TestStep::CallContractFitsh {
            description: "Withdraw the beneficiary's Vault shares and route net HAC through two pools to TOKEN".into(),
            password: "123457".into(), fee: "1:248".into(), gas_max: CALL_GAS,
            lib_bindings: vec![("Vault".into(), "Vault".into()), ("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into())],
            fit_body: format!(r#"
var vault = {{{{Vault}}}}
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var recipient = {vault_route_recipient}
var shares = 7359143 as u128
var withdrawal = (shares as u64) - ((shares as u64) * (50 as u64) / (10000 as u64))
Vault.withdraw(shares)
assert withdrawal == (7322348 as u64)
var husd = PoolA.quote_swap(0, withdrawal)
var token = PoolB.quote_swap(0, husd)
assert husd == (6349671 as u64)
assert token == (4416853 as u64)
PoolA.prepare_swap(0, withdrawal, husd, b, block_height() + 100)
PoolB.prepare_swap(0, husd, token, recipient, block_height() + 100)
transfer_hac_from(vault, zhu_to_hac(withdrawal))
transfer_hac_to(a, zhu_to_hac(withdrawal))
transfer_asset_from_to(a, b, pack_asset({HUSD} as u64, husd))
transfer_asset_from_to(b, recipient, pack_asset({TOKEN} as u64, token))
assert Vault.get_shares(tx_main_addr()) == (0 as u128)
assert Vault.get_total_assets() == (0 as u128)
assert Vault.get_total_fees() == (36795 as u128)
return 0
"#,
                vault_route_recipient = address_of("defi_lego_vault_route_recipient"),
            ),
        },
        TestStep::MintBlock { description: "Confirm beneficiary Vault withdrawal and two-pool route".into() },
        TestStep::Verify { description: "Vault-withdrawal-to-two-pool route succeeded".into(), assertion: Assertion::TxSuccess },
        TestStep::Verify { description: "The beneficiary received the fixed TOKEN route output".into(), assertion: Assertion::BalanceEquals { address: address_of("defi_lego_vault_route_recipient"), asset: format!("asset:{TOKEN}"), expected: "4416853".into() } },
        TestStep::Verify { description: "Vault retained only the pinned withdrawal fee".into(), assertion: Assertion::BalanceEquals { address: "{{Vault}}".into(), asset: "hacash".into(), expected: "36795:240".into() } },
        TestStep::SnapshotBalances {
            description: "Snapshot route balances before the expired-deadline attempt".into(),
            snapshot: "expired-route-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject a swap whose deadline is already past".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into())],
            fit_body: r#"
var a = {{PoolA}}
PoolA.prepare_swap(0, 1000000 as u64, 1 as u64, tx_main_addr(), block_height() - 1)
return 0
"#.into(),
        },
        TestStep::MintBlock { description: "Mine expired-deadline attempt".into() },
        TestStep::Verify {
            description: "Expired route was rejected".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Expired route changed no balances".into(),
            snapshot: "expired-route-before".into(),
        },
        TestStep::SnapshotBalances {
            description: "Snapshot post-route balances before rejected route".into(),
            snapshot: "two-pool-before".into(),
            balances: vec![
                BalanceTarget { address: route_user.clone(), asset: "hacash".into() },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: route_user.clone(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: "{{PoolA}}".into(), asset: "hacash".into() },
                BalanceTarget { address: "{{PoolA}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{HUSD}") },
                BalanceTarget { address: "{{PoolB}}".into(), asset: format!("asset:{TOKEN}") },
                BalanceTarget { address: RECIPIENT.into(), asset: format!("asset:{TOKEN}") },
            ],
        },
        TestStep::CallContractFitsh {
            description: "Reject second hop below its minimum output".into(),
            password: ROUTE_PASSWORD.into(),
            fee: "1:248".into(),
            gas_max: CALL_GAS,
            lib_bindings: vec![("PoolA".into(), "PoolA".into()), ("PoolB".into(), "PoolB".into())],
            fit_body: format!(r#"
var a = {{{{PoolA}}}}
var b = {{{{PoolB}}}}
var first = PoolA.quote_swap(0, {ROUTE_IN} as u64)
var second = PoolB.quote_swap(0, first)
PoolA.prepare_swap(0, {ROUTE_IN} as u64, first, b, block_height() + 100)
PoolB.prepare_swap(0, first, second + 1, {RECIPIENT}, block_height() + 100)
transfer_hac_to(a, zhu_to_hac({ROUTE_IN} as u64))
transfer_asset_from_to(a, b, pack_asset({HUSD} as u64, first))
transfer_asset_from_to(b, {RECIPIENT}, pack_asset({TOKEN} as u64, second))
return 0
"#),
        },
        TestStep::MintBlock { description: "Mine rejected route transaction".into() },
        TestStep::Verify {
            description: "Second-hop minimum output rejected the route".into(),
            assertion: Assertion::TxFailure { error_contains: Some("VM return failed: nil".into()) },
        },
        TestStep::VerifyBalancesUnchanged {
            description: "Rejected route restored both pools and all accounts".into(),
            snapshot: "two-pool-before".into(),
        },
    ]);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.LEGO.MULTIPOOL.1",
            "Atomic HAC to token route across two CPMM pools",
            "A HAC/HUSD pool pays its HUSD output directly into a distinct HUSD/token pool; quotes and balances are pinned and a failed second-hop min-out rolls back atomically.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("FlashRoute", &flash_loan_base_contract()
                .replacen("1025 as u64,                    // LP serial (placeholder; replace with the real on-chain serial before deploy)", &format!("{} as u64,                    // fixture LP", LP_FLASH_ROUTE), 1)
                .replacen("100_00000000_00000000 as u64", &format!("{} as u64", SUPPLY), 1)),
            make_contract_source("PoolA", &asset_pair_source(1, HUSD, LP_HAC_HUSD)),
            make_contract_source("PoolB", &asset_pair_source(HUSD, TOKEN, LP_HUSD_TOKEN)),
            make_contract_source("PoolC", &asset_pair_source(TOKEN, 1, LP_TOKEN_HAC)),
            make_contract_source("PoolD", &asset_pair_source(1, HUSD, LP_ZAP)),
            make_contract_source("PoolE", &asset_pair_source(1, HUSD, LP_MIGRATION)),
            make_contract_source("PoolF", &asset_pair_source(1, HUSD, LP_SPLIT)),
            make_contract_source("LendingPool", &lending_pool_contract()),
            make_contract_source("Vault", &vault_contract()),
        ],
        steps,
    }));
}
