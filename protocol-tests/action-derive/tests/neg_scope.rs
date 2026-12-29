//! Negative compile tests for the inline scope assertions (D2).
//! Compiled only under an explicit cfg; verify by hand with:
//!
//! ```text
//! RUSTFLAGS='--cfg neg_scope_test' python3 fullnodetest/scripts/test-workspace.py protocol check -p action-derive --offline --test neg_scope
//! ```
//!
//! Expected errors (const-eval panics inside the expansion):
//! - a list `scope =` annotation that disagrees with the type's
//!   `ActionConf::SCOPE`;
//! - an UNANNOTATED list item whose type is CALL_ONLY (the
//!   "not silently CALL_ONLY" rule).
#![cfg(neg_scope_test)]

use field::Uint1;

// --- a wrong annotation is a compile error -----------------------------------

#[action_derive::action(kind = 70, tx_min = 1, scope = TOP)]
pub struct ActuallyTop {
    pub n: Uint1,
}

mod wrong_annotation {
    action_derive::baseline_types! {
        base: ::base,
        field: ::field,
        enum: BadList,
        profile: node,
        items: { action Bad = crate::ActuallyTop scope = TOP_ONLY, },
    }
    // ERROR: the list annotates `scope = TOP_ONLY`, but the type's
    // ActionConf::SCOPE is TOP — the const-eval exact-scope assertion panics.
}

// --- an unannotated CALL_ONLY item is a compile error -------------------------

#[action_derive::action(kind = 71, tx_min = 3, scope = CALL_ONLY)]
pub struct SneakySyscall {
    pub n: Uint1,
}

mod unannotated_call_only {
    action_derive::baseline_types! {
        base: ::base,
        field: ::field,
        enum: SneakyList,
        profile: node,
        items: { action Sneaky = crate::SneakySyscall, },
    }
    // ERROR: the list carries NO `scope` annotation, but the type IS
    // CALL_ONLY — an SDK-includable action may not silently be CALL_ONLY.
}

/// Keep the types referenced so the only failure is the scope assertion.
const _: () = {
    const fn assert_conf<T: base::ActionConf>() {}
    let _ = assert_conf::<ActuallyTop>;
    let _ = assert_conf::<SneakySyscall>;
};
