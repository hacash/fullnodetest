// ---------------------------------------------------------------------------
// the hook table's equivalence pins (behavior zero-change evidence)
// ---------------------------------------------------------------------------

use super::*;

/// The 20 hooks of C-7, in the historical order, must all still be
/// present (F8.9 keeps every hook; only the storage changed).
/// — the 20 hooks of the historic surface stay; every later
/// work package only ADDS rows, and the merge keeps ONE table. After
/// × /the table is the 20 C-7 hooks + `submit` +
/// (`advance_to`, `fee`, `expect_log`) + (`update`, six
/// `attach_transfer*`) + T5 `view_raw`; GP-T456 retires
/// `update_payload` (the `test.update` source form covers every real
/// scenario); adds the persistent-KV read `storage` (symmetric to
/// `set_storage`). The row count is `HOOK_NAMES.len()` — the additions
/// list below mirrors it exactly.
#[test]
fn all_c7_hooks_are_kept() {
    let c7 = [
        "deploy",
        "advance",
        "by",
        "signers",
        "gas",
        "message",
        "blob",
        "set_hac",
        "set_sat",
        "set_asset",
        "set_diamonds",
        "set_storage",
        "balance_hac",
        "balance_sat",
        "balance_fungible",
        "balance_diamonds",
        "view",
        "height",
        "log",
        "new_tx",
    ];
    for name in c7 {
        assert!(HOOK_NAMES.contains(&name), "hook {name} disappeared");
    }
    // Additive rows only: `submit`, then and 's hooks.
    // (GP-T456 `update_payload` is retired — absent by design.)
    let additions = [
        "submit",
        "advance_to",
        "fee",
        "expect_log",
        "update",
        "attach_transfer",
        "attach_transfer_sat",
        "attach_transfer_asset",
        "attach_transfer_post",
        "attach_transfer_sat_post",
        "attach_transfer_asset_post",
        "unlock",
        // the raw-selector view sibling.
        "view_raw",
        // the persistent-KV read symmetric to `set_storage`.
        "storage",
        // O4 : the structured failure facts — one lookup law
        // (expect_log's), three projected fields.
        "fail_kind",
        "fail_code",
        "fail_value",
        "fail_cause",
        "fail_stage",
        "fail_host",
    ];
    for name in additions {
        assert!(HOOK_NAMES.contains(&name), "hook {name} disappeared");
    }
    assert!(
        !HOOK_NAMES.contains(&"update_payload"),
        "update_payload is retired (GP-T456 T5) and must stay absent"
    );
    assert_eq!(HOOK_NAMES.len(), c7.len() + additions.len());
    // No duplicates: the table is the dispatch authority, so a repeated
    // name would silently collapse two hooks into one selector.
    let mut seen = std::collections::BTreeSet::new();
    for name in HOOK_NAMES {
        assert!(seen.insert(name), "duplicate hook name {name}");
    }
    assert_eq!(HOOK_NAMES.iter().filter(|n| **n == "submit").count(), 1);
}

/// Every hook's selector is `calc_func_sign(name)` — the exact pre-F8.9
/// derivation (the table stores the same bytes, it just stopped
/// duplicating the name).
#[test]
fn selectors_are_the_historic_calc_func_signs() {
    let hooks = HookSigns::new();
    for (i, name) in HOOK_NAMES.iter().enumerate() {
        assert_eq!(hooks.selectors[i], calc_func_sign(name), "{name}");
        assert_eq!(hooks.name_of(&calc_func_sign(name)), *name);
    }
}

/// Distinct hooks never share a selector (the dispatch reverse lookup is
/// unambiguous), and an unknown selector keeps the `??` carrier.
#[test]
fn selectors_are_unique_and_unknown_stays_question_marks() {
    let hooks = HookSigns::new();
    for i in 0..hooks.selectors.len() {
        for j in (i + 1)..hooks.selectors.len() {
            assert_ne!(
                hooks.selectors[i], hooks.selectors[j],
                "{} and {} collide",
                HOOK_NAMES[i], HOOK_NAMES[j]
            );
        }
    }
    assert_eq!(hooks.name_of(&[0, 0, 0, 0]), "??");
}
