use super::*;
use crate::testing::contracts::vm_intent_flat_contract;

const CONTRACT: &str = "VmIntentFlat";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_intent_flat_contract())]
}

fn tx_call(function: &str) -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitsh {
            description: format!("Call {}", function),
            password: "123457".to_string(),
            fee: FEE.to_string(),
            gas_max: 0,
            lib_bindings: vec![("Flat".to_string(), CONTRACT.to_string())],
            fit_body: format!("var r = Flat.{}()\nassert r == 1\nreturn 0\n", function),
        },
        TestStep::MintBlock {
            description: format!("Mint {} transaction", function),
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    for (id, name, function) in [
        ("VMS.9.1", "flat kv intent round trip", "flat_kv_roundtrip"),
        (
            "VMS.9.2",
            "flat kv merges into an open intent",
            "flat_kv_overwrites_existing_key",
        ),
    ] {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIntentFlat");
        steps.extend(tx_call(function));
        register_success(
            registry,
            id,
            name,
            "intent_new_flat_kv fills a new intent from one flat pair list",
            contract(),
            steps,
        );
    }

    for (id, name, function, expected) in [
        (
            "VMS.9.3",
            "flat kv rejects an odd pair list",
            "flat_kv_rejects_odd_list",
            "native ctl 'intent_new_flat_kv' requires list(key,value,...)",
        ),
        (
            "VMS.9.4",
            "flat kv rejects a duplicate key",
            "flat_kv_rejects_duplicate_key",
            "intent put_pairs duplicate key in batch",
        ),
        (
            "VMS.9.5",
            "flat kv rejects a non-list argument",
            "flat_kv_rejects_non_list",
            "native ctl 'intent_new_flat_kv' requires list argument",
        ),
    ] {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIntentFlat");
        steps.extend(tx_call(function));
        register_revert(
            registry,
            id,
            name,
            "The pair list is validated before any key is written",
            contract(),
            steps,
            expected,
        );
    }
}
