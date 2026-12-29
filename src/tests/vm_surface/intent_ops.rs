use super::*;
use crate::testing::contracts::vm_intent_ops_contract;

const CONTRACT: &str = "VmIntentOps";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_intent_ops_contract())]
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.18.1",
            "intent read/write conditional core",
            "put/get/get_or/require/require_eq/require_absent/put_if_absent/put_if_absent_or_match/replace/replace_if pin their exact semantics",
            "ir_ops_core",
        ),
        (
            "VMS.18.2",
            "intent removal family",
            "take removes and returns, take_or never inserts, take_if removes only on a value match, del_if mirrors it",
            "ir_take_family",
        ),
        (
            "VMS.18.3",
            "intent counters and append",
            "inc starts an absent key at zero of the delta width, add/sub are checked uint math, append extends bytes and answers the new length",
            "ir_counters",
        ),
        (
            "VMS.18.4",
            "intent key listing and paging",
            "keys lists in sorted byte order, keys_page returns index-addressed pages, keys_after resumes past a start key",
            "ir_keys_pages",
        ),
        (
            "VMS.18.5",
            "intent batch predicates and batches",
            "has_all/has_any answer over key lists, require_many/take_many read or remove in order, del_many answers the removed count",
            "ir_batches",
        ),
        (
            "VMS.18.6",
            "intent consume destroys when emptied",
            "consuming the last key destroys the now-empty intent, so the handle no longer reports as owned",
            "ir_consume_destroy",
        ),
        (
            "VMS.18.7",
            "intent rename moves a key",
            "rename removes the source key and plants the value under the destination key",
            "ir_rename",
        ),
        (
            "VMS.18.8",
            "intent kind binding and lifecycle",
            "use_kind binds the single open intent of a kind, kind/kind_is report it, clear empties, destroy_if_empty destroys",
            "ir_use_kind_clear",
        ),
    ];

    for (id, name, description, function) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIntentOps");
        steps.extend(assert_returns_one(CONTRACT, function, description));
        register_success(registry, id, name, description, contract(), steps);
    }

    let revert_cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.18.9",
            "intent require_eq mismatch rejected",
            "ir_require_eq_mismatch",
            "IntentValueMismatch(723): intent value mismatch",
        ),
        (
            "VMS.18.10",
            "intent del on a missing key rejected",
            "ir_del_missing",
            "IntentMissingKey(706): intent key not found",
        ),
        (
            "VMS.18.11",
            "intent sub underflow rejected",
            "ir_sub_underflow",
            "IntentUnderflow(729): intent sub underflow",
        ),
        (
            "VMS.18.12",
            "intent inc on a non-uint target rejected",
            "ir_inc_non_uint",
            "IntentExpectedUint(725): intent inc target must be uint",
        ),
        (
            "VMS.18.13",
            "intent keys_page zero limit rejected",
            "ir_keys_page_zero_limit",
            "IntentPageLimit(730): intent keys page limit must be positive",
        ),
        (
            "VMS.18.14",
            "intent rename onto an existing key rejected",
            "ir_rename_dst_exists",
            "IntentKeyExists(722): intent destination key already exists",
        ),
        (
            "VMS.18.15",
            "intent put_if_absent_or_match mismatch rejected",
            "ir_piaom_mismatch",
            "IntentValueMismatch(723): intent existing value mismatch",
        ),
        (
            "VMS.18.16",
            "intent read without a binding rejected",
            "ir_unbound_get",
            "IntentUnbound(709): intent 'intent_get' requires bound intent",
        ),
    ];

    for (id, name, function, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIntentOps");
        steps.push(sandbox_step(CONTRACT, function, name));
        register_revert(registry, id, name, name, contract(), steps, expected);
    }
}
