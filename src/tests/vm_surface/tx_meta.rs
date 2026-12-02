use field::Address;
use sys::Account;

use super::*;
use crate::testing::contracts::vm_tx_meta_contract;

const CONTRACT: &str = "VmTxMeta";
const CALLER: &str = "123457";

const OUTSIDER_PASSWORD: &str = "vm_surface_outsider";

const STRANGER_PASSWORD: &str = "vm_surface_stranger";

const AUTHOR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

fn address_of(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("account");
    Address::from(*acc.address()).to_readable()
}

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(
        CONTRACT,
        &vm_tx_meta_contract(
            &address_of(CALLER),
            &address_of(OUTSIDER_PASSWORD),
            &address_of(STRANGER_PASSWORD),
            AUTHOR,
        ),
    )]
}

fn payload_actions() -> Vec<ActionData> {
    vec![
        ActionData::new(
            0x0401,
            "Message",
            serde_json::json!({ "data": "MSG-PAYLOAD" }),
        ),
        ActionData::new(0x0402, "Blob", serde_json::json!({ "data": "BLOBS" })),
    ]
}

fn tx_action_call(function: &str, with_payloads: bool, with_cosigner: bool) -> TestStep {
    TestStep::CallContractFitshTxActions {
        description: format!("Call {} with tx actions", function),
        password: CALLER.to_string(),
        extra_signers: if with_cosigner {
            vec![OUTSIDER_PASSWORD.to_string()]
        } else {
            vec![]
        },
        fee: FEE.to_string(),
        gas_max: 0,
        lib_bindings: vec![("Meta".to_string(), CONTRACT.to_string())],
        fit_body: format!("var r = Meta.{}()\nassert r == 1\nreturn 0\n", function),
        actions: if with_payloads {
            payload_actions()
        } else {
            vec![]
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    let payload_cases: Vec<(&str, &str, &str, &str, bool)> = vec![
        (
            "VMS.4.1",
            "tx message and blob readers",
            "tx_message_num / tx_blob_num / tx_message / tx_blob_size / tx_blob mirror the carrying transaction",
            "tx_payloads",
            false,
        ),
        (
            "VMS.4.2",
            "signature set views",
            "sigset_count / sigset_at_least / check_signature resolve against the transaction's own signers",
            "tx_sigset",
            true,
        ),
    ];

    for (id, name, description, function, with_cosigner) in payload_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmTxMeta");
        steps.push(tx_action_call(function, true, with_cosigner));
        steps.push(TestStep::MintBlock {
            description: format!("Mint {} tx", function),
        });
        register_success(registry, id, name, description, contract(), steps);
    }

    let caller_only_cases: Vec<(&str, &str, &str, &str, bool)> = vec![
        (
            "VMS.4.3",
            "tx payload envs are zero without actions",
            "tx_message_num and tx_blob_num report zero when the transaction carries no payload actions",
            "tx_payloads_empty",
            false,
        ),
        (
            "VMS.4.4",
            "single signer signature set",
            "with only the caller's signature the co-signer key stays out of the set",
            "tx_sigset_single_signer",
            false,
        ),
        (
            "VMS.4.5",
            "balance_coin layout",
            "balance_coin is 4 diamond bytes + 8 satoshi bytes + a canonical Amount",
            "balance_coin_layout",
            false,
        ),
        (
            "VMS.4.6",
            "balance_asset for unheld serial",
            "balance_asset reports zero for a serial the address does not hold",
            "balance_asset_zero_for_unheld_serial",
            false,
        ),
        (
            "VMS.4.7",
            "environment rows",
            "block_height / tx_main_addr / block_author_addr / context_address agree with the executing tx",
            "env_layout",
            false,
        ),
        (
            "VMS.4.8",
            "hacd_name_list paging",
            "hacd_name_list pages the owner's 6 byte diamond names and returns empty for an owner with none",
            "hacd_name_list_paging",
            false,
        ),
    ];

    for (id, name, description, function, with_cosigner) in caller_only_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmTxMeta");
        steps.push(tx_action_call(function, false, with_cosigner));
        steps.push(TestStep::MintBlock {
            description: format!("Mint {} tx", function),
        });
        register_success(registry, id, name, description, contract(), steps);
    }

    let mut steps = deploy_steps(CONTRACT, "Deploy VmTxMeta");
    steps.push(tx_action_call(
        "hacd_owner_addrs_resolves_owner",
        false,
        false,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint hacd_owner_addrs_resolves_owner tx".to_string(),
    });
    register_success(
        registry,
        "VMS.4.18",
        "hacd_owner_addrs resolves real names",
        "hacd_owner_addrs turns a wire diamond name list into the owner's raw 21 byte address",
        contract(),
        steps,
    );

    let revert_cases: Vec<(&str, &str, &str, &str, bool, bool, &str)> = vec![
        (
            "VMS.4.10",
            "tx_message rejects an out-of-range index",
            "tx_message reverts when the transaction carries no message at that index",
            "tx_message_out_of_range",
            false,
            false,
            "transaction message index 1 out of range",
        ),
        (
            "VMS.4.11",
            "tx_blob rejects an inverted range",
            "tx_blob reverts when start is past end",
            "tx_blob_inverted_range",
            true,
            false,
            "blob range [3..1] out of range for size 5",
        ),
        (
            "VMS.4.12",
            "tx_blob rejects a range past the end",
            "tx_blob reverts when end is past the blob's length",
            "tx_blob_range_past_end",
            true,
            false,
            "blob range [0..6] out of range for size 5",
        ),
        (
            "VMS.4.13",
            "sigset threshold zero is refused",
            "sigset_at_least reverts for a threshold of zero",
            "tx_sigset_zero_threshold",
            false,
            false,
            "sigset threshold 0 not in 1..=1",
        ),
        (
            "VMS.4.14",
            "sigset threshold above the key count is refused",
            "sigset_at_least reverts when the threshold exceeds the number of keys",
            "tx_sigset_threshold_over_keys",
            false,
            false,
            "sigset threshold 2 not in 1..=1",
        ),
        (
            "VMS.4.15",
            "sigset duplicate keys are refused",
            "sigset_count reverts when the same key appears twice",
            "tx_sigset_duplicate_key",
            false,
            false,
            "sigset address 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K is duplicated",
        ),
        (
            "VMS.4.16",
            "balance_asset rejects serial zero",
            "balance_asset treats serial zero as invalid",
            "balance_asset_rejects_zero_serial",
            false,
            false,
            "asset serial cannot be zero",
        ),
        (
            "VMS.4.17",
            "hacd_owner_addrs rejects an unknown name",
            "a diamond name that does not exist cannot be resolved to an owner",
            "hacd_owner_addrs_unknown_name",
            false,
            false,
            "diamond AAAAAA not found",
        ),
        (
            "VMS.4.9",
            "hacd_owner_addrs rejects an empty list",
            "an empty diamond name list is refused instead of resolving to no owner",
            "hacd_owner_addrs_empty_list",
            false,
            false,
            "diamonds quantity cannot be zero",
        ),
    ];

    for (id, name, description, function, with_payloads, with_cosigner, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmTxMeta");
        steps.push(tx_action_call(function, with_payloads, with_cosigner));
        register_revert(registry, id, name, description, contract(), steps, expected);
    }
}
