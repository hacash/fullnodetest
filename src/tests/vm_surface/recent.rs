use super::*;
use crate::testing::contracts::vm_recent_contract;

const CONTRACT: &str = "VmRecent";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_recent_contract())]
}

fn tx_call(function: &str) -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitsh {
            description: format!("Call {}", function),
            password: "123457".to_string(),
            fee: FEE.to_string(),
            gas_max: 0,
            lib_bindings: vec![("Recent".to_string(), CONTRACT.to_string())],
            fit_body: format!("var r = Recent.{}()\nassert r == 1\nreturn 0\n", function),
        },
        TestStep::MintBlock {
            description: format!("Mint {} transaction", function),
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    for (id, name, function) in [
        ("VMS.5.14", "REQ continues on true", "require_pass"),
        ("VMS.5.1", "MPATCH compare and swap", "memory_patch_success"),
        (
            "VMS.5.2",
            "MPATCH multi-record boundary",
            "memory_patch_insert_delete",
        ),
        ("VMS.5.3", "Byte21 address predicates", "address_boundaries"),
        (
            "VMS.5.4",
            "intent binding round trip",
            "intent_binding_roundtrip",
        ),
        (
            "VMS.5.5",
            "asset metadata fixed layout",
            "asset_meta_layout",
        ),
    ] {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmRecent");
        steps.extend(tx_call(function));
        register_success(
            registry,
            id,
            name,
            "Targeted regression coverage for the latest fullnode feature batch",
            contract(),
            steps,
        );
    }

    for (id, name, function, expected) in [
        (
            "VMS.5.15",
            "REQ aborts with its error value",
            "require_fail",
            "UserAbort(150): require failed:",
        ),
        (
            "VMS.5.6",
            "MPATCH rejects missing key",
            "memory_patch_missing",
            "memory patch key not found",
        ),
        (
            "VMS.5.7",
            "MPATCH rejects stale expectation",
            "memory_patch_mismatch",
            "memory patch expected mismatch",
        ),
        (
            "VMS.5.8",
            "MPATCH rejects overlapping records",
            "memory_patch_overlap",
            "patches offsets must be strictly increasing and non-overlapping",
        ),
        (
            "VMS.5.9",
            "intent rejects duplicate open kind",
            "intent_duplicate_kind",
            "intent kind already open for this contract",
        ),
        (
            "VMS.5.10",
            "intent rejects missing kind",
            "intent_missing_kind",
            "intent_use_kind found no open intent of this kind",
        ),
        (
            "VMS.5.11",
            "intent rejects zero page limit",
            "intent_page_zero",
            "intent open page limit must be positive",
        ),
        (
            "VMS.5.12",
            "asset metadata rejects zero serial",
            "asset_meta_zero",
            "asset serial cannot be zero",
        ),
        (
            "VMS.5.13",
            "asset metadata rejects unknown serial",
            "asset_meta_missing",
            "asset serial 999999 not found",
        ),
    ] {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmRecent");
        steps.extend(tx_call(function));
        register_revert(
            registry,
            id,
            name,
            "Boundary operation must fail closed with a transaction revert",
            contract(),
            steps,
            expected,
        );
    }
}
