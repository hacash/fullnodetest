use crate::testing::*;
use field::Address;
use sys::Account;

const HACD_CALL_GAS_MAX: u8 = 255;

const FRAC_RECIPIENT_PASSWORD: &str = "hacd_frac_recipient";

const RECIPIENT_FEE_BUFFER_ZHU: u64 = 1_000_000_000_000;
const TX_FEE: &str = "1:248";

fn frac_recipient_address() -> String {
    let acc = Account::create_by_password(FRAC_RECIPIENT_PASSWORD).expect("recipient account");
    Address::from(*acc.address()).to_readable()
}

fn deposit_fit_body(expected_fracs: u64) -> String {
    format!(
        r#"
HacdFrac.deposit()
assert HacdFrac.balance() == ({} as u64)
assert HacdFrac.total() == ({} as u64)
return 0
"#,
        expected_fracs, expected_fracs
    )
}

fn withdraw_hacd_fit_body(count: u64, name: &str) -> String {
    format!(
        r#"
var pool = {{{{HacdFrac}}}}
var cnt = {} as u64
HacdFrac.withdraw_hacd(cnt)
var names = "{name}"
assert size(names) == (6 as u64)
transfer_hacd_from(pool, 0x01 ++ names)
assert HacdFrac.balance() == (0 as u64)
assert HacdFrac.total() == (0 as u64)
assert balance_fungible(pool, u64_to_fold64(3)) == (0 as u64)
assert hacd_owner_addrs(0x01 ++ names) == tx_main_addr()
return 0
"#,
        count
    )
}

fn withdraw_by_name_fit_body(name: &str) -> String {
    format!(
        r#"
var pool = {{{{HacdFrac}}}}
var name = "{}" as bytes
assert size(name) == (6 as u64)
HacdFrac.withdraw_by_name(name)
transfer_hacd_from(pool, 0x01 ++ name)
assert HacdFrac.balance() == (0 as u64)
assert HacdFrac.total() == (0 as u64)
assert balance_fungible(pool, u64_to_fold64(3)) == (0 as u64)
assert hacd_owner_addrs(0x01 ++ name) == tx_main_addr()
return 0
"#,
        name
    )
}

fn transfer_fit_body(to_addr: &str, frac: u64) -> String {
    format!(
        r#"
var to = {}
var f = {} as u64
assert HacdFrac.balance() == (10000 as u64)
HacdFrac.transfer(to, f)
assert HacdFrac.balance() == ({} as u64)
assert HacdFrac.total() == (10000 as u64)
return 0
"#,
        to_addr,
        frac,
        10000 - frac
    )
}

fn single_deposit_readback_fit_body(name: &str) -> String {
    format!(
        r#"
assert HacdFrac.balance() == (10000 as u64)
assert HacdFrac.total() == (10000 as u64)
assert HacdFrac.has_balance() == (1 as u64)
assert balance_fungible({{{{HacdFrac}}}}, u64_to_fold64(3)) == (1 as u64)
assert hacd_owner_addrs(0x01 ++ "{}") == ({{{{HacdFrac}}}} as bytes)
return 0
"#,
        name
    )
}

fn has_balance_readback_fit_body() -> String {
    r#"
assert HacdFrac.has_balance() == (1 as u64)
assert HacdFrac.balance() == (10000 as u64)
assert HacdFrac.total() == (10000 as u64)
return 0
"#
    .into()
}

fn rent_extend_fit_body(amount: u64) -> String {
    format!(
        r#"
var amt = {} as u64
var ret = HacdFrac.rent_extend(amt)
assert ret == (0 as u32)
assert HacdFrac.balance() == (10000 as u64)
assert HacdFrac.total() == (10000 as u64)
return 0
"#,
        amount
    )
}

fn two_deposit_readback_fit_body() -> String {
    r#"
assert HacdFrac.balance() == (20000 as u64)
assert HacdFrac.total() == (20000 as u64)
assert balance_fungible({{HacdFrac}}, u64_to_fold64(3)) == (2 as u64)
assert hacd_owner_addrs(0x01 ++ "AXMXEU") == {{HacdFrac}}
assert hacd_owner_addrs(0x01 ++ "UBVSKV") == {{HacdFrac}}
return 0
"#
    .into()
}

fn recipient_balance_fit_body() -> String {
    r#"
assert HacdFrac.balance() == (5000 as u64)
assert HacdFrac.has_balance() == (1 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.2",
            "Deposit HACD to receive fracs",
            "Transfer HACD to contract, receive 10000 fracs",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD IYUKIX to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "IYUKIX".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit, receive 10000 fracs".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Query balance, total and the contract's HACD list".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: single_deposit_readback_fit_body("IYUKIX"),
            },
            TestStep::MintBlock {
                description: "Mint query block".to_string(),
            },
            TestStep::Verify {
                description: "Verify deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.3",
            "Withdraw by HACD count",
            "Deposit 2 HACDs, withdraw 1 HACD by count",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD HUAMZE to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "HUAMZE".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint first transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm first deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw 1 HACD by count".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: withdraw_hacd_fit_body(1, "HUAMZE"),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.4",
            "Withdraw by HACD name",
            "Deposit HACD, withdraw by specific name",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD BHABWU to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "BHABWU".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw by name BHABWU".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: withdraw_by_name_fit_body("BHABWU"),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw by name succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.5",
            "Transfer fracs",
            "Deposit HACD, transfer 5000 fracs to another address",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: {
            let recipient = frac_recipient_address();
            vec![
                TestStep::DeployContract {
                    contract_name: "HacdFrac".to_string(),
                    description: "Deploy HacdFrac".to_string(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Mint deployment block".to_string(),
                },
                TestStep::TransferHACD {
                    description: "Transfer HACD AIUYXX to contract".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    contract_address: "{{HacdFrac}}".to_string(),
                    diamond_name: "AIUYXX".to_string(),
                    amount: 1,
                },
                TestStep::MintBlock {
                    description: "Mint transfer block".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Confirm deposit".to_string(),
                    password: "123457".into(),
                    fee: "1:248".into(),
                    gas_max: HACD_CALL_GAS_MAX,
                    lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                    fit_body: deposit_fit_body(10000),
                },
                TestStep::MintBlock {
                    description: "Mint deposit block".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Fund the fraction recipient account".to_string(),
                    password: "123457".into(),
                    fee: "1:248".into(),
                    gas_max: HACD_CALL_GAS_MAX,
                    lib_bindings: vec![],
                    fit_body: format!(
                        r#"
var to = {}
transfer_hac_to(to, zhu_to_hac(1000000000 as u64))
return 0
"#,
                        recipient
                    ),
                },
                TestStep::MintBlock {
                    description: "Mint recipient funding block".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Transfer 5000 fracs to the recipient".to_string(),
                    password: "123457".into(),
                    fee: "1:248".into(),
                    gas_max: HACD_CALL_GAS_MAX,
                    lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                    fit_body: transfer_fit_body(&recipient, 5000),
                },
                TestStep::MintBlock {
                    description: "Mint transfer block".to_string(),
                },
                TestStep::SubmitTransaction {
                    description: "Fund the recipient account for its own query fee".to_string(),
                    password: "123457".into(),
                    fee: TX_FEE.into(),
                    gas_max: 0,
                    actions: vec![ActionData::new(
                        1,
                        "HacToTrs",
                        serde_json::json!({ "to": recipient, "zhu": RECIPIENT_FEE_BUFFER_ZHU }),
                    )],
                },
                TestStep::MintBlock {
                    description: "Mint recipient funding".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Read the recipient's fraction balance".to_string(),
                    password: FRAC_RECIPIENT_PASSWORD.into(),
                    fee: "1:248".into(),
                    gas_max: HACD_CALL_GAS_MAX,
                    lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                    fit_body: recipient_balance_fit_body(),
                },
                TestStep::MintBlock {
                    description: "Mint recipient query block".to_string(),
                },
                TestStep::Verify {
                    description: "Verify frac transfer succeeded".to_string(),
                    assertion: Assertion::TxSuccess,
                },
            ]
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.6",
            "Check has_balance",
            "Deposit HACD, verify has_balance returns 1",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD MVIMTM to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "MVIMTM".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Check has_balance".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: has_balance_readback_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint query block".to_string(),
            },
            TestStep::Verify {
                description: "Verify has_balance check succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.7",
            "Rent extend",
            "Deposit HACD, extend storage rent",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD VUXXHU to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "VUXXHU".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Rent extend".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 255,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: rent_extend_fit_body(10),
            },
            TestStep::MintBlock {
                description: "Mint rent block".to_string(),
            },
            TestStep::Verify {
                description: "Verify rent_extend succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.8",
            "Full cycle: deposit, transfer, withdraw",
            "Complete lifecycle test",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD IYBWHB to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "IYBWHB".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit (get 10000 fracs)".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw 1 HACD by count".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: withdraw_hacd_fit_body(1, "IYBWHB"),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::Verify {
                description: "Verify full cycle succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.9",
            "Multiple deposits accumulate fracs",
            "Deposit 2 HACDs, verify balance is 20000",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD AXMXEU to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "AXMXEU".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm 1st deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD UBVSKV to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "UBVSKV".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::Wait { ms: 1000 },
            TestStep::CallContractFitsh {
                description: "Confirm 2nd deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(20000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::Wait { ms: 1000 },
            TestStep::CallContractFitsh {
                description: "Query balance, total and the contract's two HACDs".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: two_deposit_readback_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint query block".to_string(),
            },
            TestStep::Verify {
                description: "Verify balance accumulated".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.10",
            "Withdraw 1 HACD",
            "Deposit HACD, withdraw 1 HACD by count",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD IEISIX to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{HacdFrac}}".to_string(),
                diamond_name: "IEISIX".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Confirm deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: deposit_fit_body(10000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw 1 HACD".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: HACD_CALL_GAS_MAX,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: withdraw_hacd_fit_body(1, "IEISIX"),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
