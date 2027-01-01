use super::*;
use crate::testing::contracts::vm_volatile_contract;

const CONTRACT: &str = "VmVolatile";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_volatile_contract())]
}

fn call_step(function: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: "123457".to_string(),
        fee: FEE.to_string(),
        gas_max: 0,
        lib_bindings: vec![("Vol".to_string(), CONTRACT.to_string())],
        fit_body: format!("var r = Vol.{}()\nassert r == 1\nreturn 0\n", function),
    }
}

fn write_steps(function: &str, description: &str) -> Vec<TestStep> {
    vec![
        call_step(function, description),
        TestStep::MintBlock {
            description: format!("Mint {} tx", function),
        },
    ]
}

fn verify_view(steps: &mut Vec<TestStep>, function: &str, description: &str) {
    if keep_sandbox() {
        steps.extend(assert_returns_one(CONTRACT, function, description));
    }
    chain::mint_call(
        steps,
        CONTRACT,
        description,
        format!(
            "var r = Probe:{function}()\nassert type_id(r) == 5\nassert r == (1 as u64)\nreturn 0"
        ),
    );
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.2.20",
            "memory_init initializes only absent keys",
            "memory_init inserts true once, returns false for existing keys without clobbering, and initializes again after deletion",
            "init_if_absent",
        ),
        (
            "VMS.2.1",
            "memory_once initializes once",
            "memory_once writes a slot and leaves an existing distinct slot alone",
            "init_once",
        ),
        (
            "VMS.2.2",
            "memory_take reads and removes",
            "memory_take returns the stored value and empties the slot",
            "mem_take",
        ),
        (
            "VMS.2.3",
            "memory_put nil deletes",
            "memory_put(nil) clears a slot so memory_once can initialize it again",
            "mem_put_nil_deletes",
        ),
        (
            "VMS.2.4",
            "status map reads and overwrites",
            "status_put overwrites in place and status_get is Nil for unwritten keys",
            "status_flow",
        ),
        (
            "VMS.2.5",
            "status_put nil removes",
            "status_put(nil) removes an entry",
            "status_put_nil_removes",
        ),
        (
            "VMS.2.6",
            "storage_patch compare-and-swap",
            "storage_patch applies a patch_set only when the expectation holds and returns sha256(final)",
            "patch_cas",
        ),
        (
            "VMS.2.7",
            "storage_patch insert only",
            "an insert-only patch appends and a multi-record patch_set applies left to right",
            "patch_insert_only",
        ),
        (
            "VMS.2.8",
            "storage_stat shape",
            "storage_stat is Nil for a missing key and (live, recover) otherwise",
            "stat_shape",
        ),
        (
            "VMS.2.9",
            "storage_rent extends live blocks",
            "each rent period buys storage_period (100) live blocks and leaves recover alone",
            "rent_extends_live_blocks",
        ),
        (
            "VMS.2.10",
            "storage_recv adds recover blocks",
            "storage_recv buys recover credit without touching the live budget",
            "recv_adds_recover_blocks",
        ),
    ];

    for (id, name, description, function) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmVolatile");
        steps.extend(write_steps(function, description));
        register_success(registry, id, name, description, contract(), steps);
    }

    let mut steps = deploy_steps(CONTRACT, "Deploy VmVolatile");
    for function in [
        "init_once",
        "patch_cas",
        "patch_insert_only",
        "stat_shape",
        "rent_extends_live_blocks",
        "recv_adds_recover_blocks",
        "status_flow",
    ] {
        steps.extend(write_steps(function, function));
    }
    verify_view(
        &mut steps,
        "committed_snapshot",
        "read the committed status and storage values back in view mode",
    );
    register_success(
        registry,
        "VMS.2.11",
        "committed state reads back in view mode",
        "status and storage values written by earlier transactions are visible to a later view call",
        contract(),
        steps,
    );

    let mut steps = deploy_steps(CONTRACT, "Deploy VmVolatile");
    steps.extend(write_steps(
        "init_once",
        "Set memory in an earlier transaction",
    ));
    chain::verify_mined(&mut steps);
    verify_view(
        &mut steps,
        "memory_is_call_scoped",
        "memory slots are not visible to a later transaction",
    );
    register_success(
        registry,
        "VMS.2.12",
        "memory is call scoped",
        "a fresh call does not observe memory written by an earlier transaction",
        contract(),
        steps,
    );

    let revert_cases: Vec<(&str, &str, &str, &str, &str)> = vec![
        (
            "VMS.2.13",
            "memory_once rejects re-initialization",
            "a second memory_once on an initialized key reverts with MemoryKeyExists",
            "init_once_twice",
            "memory_once key already initialized",
        ),
        (
            "VMS.2.14",
            "memory_once rejects nil",
            "memory_once cannot be used to mark a slot deleted",
            "init_once_rejects_nil",
            "MemoryError(425):",
        ),
        (
            "VMS.2.15",
            "memory_take rejects a missing key",
            "memory_take on an unset slot reverts instead of returning nil",
            "mem_take_missing",
            "memory take value not found",
        ),
        (
            "VMS.2.16",
            "status map rejects over-budget writes",
            "a status write that pushes the whole map past 128 bytes reverts",
            "status_over_budget",
            "status payload too large, max 128 bytes but got 138",
        ),
        (
            "VMS.2.17",
            "storage_patch rejects a stale expectation",
            "a CAS whose expected bytes no longer match reverts with StoragePatchExpected",
            "patch_cas_mismatch",
            "StoragePatchExpected(562):",
        ),
        (
            "VMS.2.18",
            "storage_patch rejects a missing key",
            "storage_patch on a key that was never created reverts",
            "patch_missing_key",
            "StorageKeyNotFind(553):",
        ),
        (
            "VMS.2.19",
            "storage_recv rejects a missing key",
            "storage_recv on a key that was never created reverts",
            "recv_missing_key",
            "StorageKeyNotFind(553):",
        ),
    ];

    for (id, name, description, function, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmVolatile");
        steps.push(call_step(function, description));
        register_revert(registry, id, name, description, contract(), steps, expected);
    }
}
