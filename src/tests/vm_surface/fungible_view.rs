use field::Address;
use sys::Account;

use super::*;
use crate::testing::contracts::vm_fungible_view_contract;

const CONTRACT: &str = "VmFungibleView";
const CALLER: &str = "123457";

const FRESH_PASSWORD: &str = "vm_surface_fresh";

fn address_of(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("account");
    Address::from(*acc.address()).to_readable()
}

fn fresh_address() -> String {
    address_of(FRESH_PASSWORD)
}

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(
        CONTRACT,
        &vm_fungible_view_contract(&fresh_address()),
    )]
}

fn message(data: &str) -> ActionData {
    ActionData::new(0x0401, "Message", serde_json::json!({ "data": data }))
}

fn tx_action_call(function: &str, actions: Vec<ActionData>) -> TestStep {
    TestStep::CallContractFitshTxActions {
        description: format!("Call {} with tx actions", function),
        password: CALLER.to_string(),
        extra_signers: vec![],
        fee: FEE.to_string(),
        gas_max: 0,
        lib_bindings: vec![("View".to_string(), CONTRACT.to_string())],
        fit_body: format!("var r = View.{}()\nassert r == 1\nreturn 0\n", function),
        actions,
    }
}

fn fund_fresh_steps() -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitsh {
            description: "Transfer 5 HAC to the fresh account".to_string(),
            password: CALLER.to_string(),
            fee: FEE.to_string(),
            gas_max: 0,
            lib_bindings: vec![],
            fit_body: format!(
                "var who = {}\ntransfer_hac_to(who, zhu_to_hac(500000000 as u64))\nreturn 0\n",
                fresh_address()
            ),
        },
        TestStep::MintBlock {
            description: "Mint the funding transfer".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after the funding transfer".to_string(),
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str, bool, Vec<ActionData>)> = vec![
        (
            "VMS.8.1",
            "balance_fungible coin serials",
            "serial 2 (satoshi) and serial 3 (HACD) equal the numbers balance_coin reports",
            "balance_fungible_coin_serials",
            false,
            vec![],
        ),
        (
            "VMS.8.2",
            "balance_fungible reads HAC as exact zhu",
            "after an exact zhu transfer the HAC row equals the amount the coin balance books",
            "balance_fungible_hac_is_exact_zhu",
            true,
            vec![],
        ),
        (
            "VMS.8.3",
            "balance_fungible for unheld serials",
            "a serial the address does not hold reads zero, including HAC on a coin-free contract",
            "balance_fungible_zero_for_unheld_serial",
            false,
            vec![],
        ),
        (
            "VMS.8.4",
            "tx_message_single for one message",
            "with exactly one message the single form answers it and agrees with tx_message(0)",
            "tx_message_single_matches_the_only_message",
            false,
            vec![message("MSG-PAYLOAD")],
        ),
        (
            "VMS.8.10",
            "balance_table_check matches the table",
            "a valid table of canonical fold64 serial/amount pairs matches the contract's zero balance",
            "balance_table_check_matches",
            false,
            vec![],
        ),
        (
            "VMS.8.11",
            "balance_table_check reports mismatch",
            "a legal serial with a different expected amount returns false",
            "balance_table_check_mismatch_is_false",
            false,
            vec![],
        ),
        (
            "VMS.8.13",
            "balance_fungible_batch preserves order",
            "the batch view returns the count followed by one u64 balance for each requested serial",
            "balance_fungible_batch_unheld",
            false,
            vec![],
        ),
    ];

    for (id, name, description, function, funded, actions) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmFungibleView");
        if funded {
            steps.extend(fund_fresh_steps());
        }
        steps.push(tx_action_call(function, actions));
        steps.push(TestStep::MintBlock {
            description: format!("Mint {} tx", function),
        });
        register_success(registry, id, name, description, contract(), steps);
    }

    let revert_cases: Vec<(&str, &str, &str, Vec<ActionData>, &str)> = vec![
        (
            "VMS.8.5",
            "tx_message_single rejects two messages",
            "tx_message_single_rejects_two_messages",
            vec![message("FIRST"), message("SECOND")],
            "transaction must contain exactly one message",
        ),
        (
            "VMS.8.6",
            "tx_message_single rejects no message",
            "tx_message_single_rejects_no_message",
            vec![],
            "transaction must contain exactly one message",
        ),
        (
            "VMS.8.7",
            "balance_fungible rejects serial zero",
            "balance_fungible_rejects_zero_serial",
            vec![],
            "fungible serial 0 is not hac, sat, hacd, or an asset above 10",
        ),
        (
            "VMS.8.8",
            "balance_fungible rejects a reserved serial",
            "balance_fungible_rejects_reserved_serial",
            vec![],
            "fungible serial 4 is not hac, sat, hacd, or an asset above 10",
        ),
        (
            "VMS.8.12",
            "balance_table_check validates after a mismatch",
            "balance_table_check_reserved_after_mismatch",
            vec![],
            "fungible serial 4 is not hac, sat, hacd, or an asset above 10",
        ),
        (
            "VMS.8.14",
            "balance_fungible_batch rejects reserved serials",
            "balance_fungible_batch_rejects_reserved",
            vec![],
            "fungible serial 4 is not hac, sat, hacd, or an asset above 10",
        ),
    ];

    for (id, name, function, actions, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmFungibleView");
        steps.push(tx_action_call(function, actions));
        register_revert(registry, id, name, name, contract(), steps, expected);
    }

    let mut steps = deploy_steps(CONTRACT, "Deploy VmFungibleView");
    steps.push(tx_action_call(
        "balance_fungible_hac_rejects_sub_zhu",
        vec![],
    ));
    register_revert(
        registry,
        "VMS.8.9",
        "balance_fungible refuses a sub-zhu HAC balance",
        "the HAC row aborts on precision below zhu instead of flooring it the way hac_to_zhu does",
        contract(),
        steps,
        "has precision below unit 240",
    );
}
