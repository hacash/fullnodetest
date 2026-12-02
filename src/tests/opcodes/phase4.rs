use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    // `execute_bytecode` and the raw `vm::rt` module are gone (the VM runtime
    // module is internal now); the ACTION_* def tables are re-exported at the
    // `vm` root, and the raw-bytecode defer probe below was retired with that
    // removed API (2026-11-28 registration-integrity pass).
    use vm::{ACTION_DEFS, ACTION_ENV_DEFS, ACTION_VIEW_DEFS};

    #[test]
    fn act_hacd_1_insc_num_registered() {
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_insc_num")
        );
    }
    #[test]
    fn act_hacd_2_insc_get_registered() {
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_insc_get")
        );
    }
    #[test]
    fn act_hacd_3_name_list_registered() {
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_name_list")
        );
    }
    #[test]
    fn act_hacd_4_owner_addrs_registered() {
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_owner_addrs")
        );
    }

    #[test]
    fn all_14_action_defs() {
        assert_eq!(ACTION_DEFS.len(), 14);
    }
    #[test]
    // VM def tables grew: view 7 -> 21 (sigset_*, hacd_*, tx_message*, ...),
    // env 3 -> 5 (tx_message_num, tx_blob_num). Mirrors
    // vm/src/rt/action_defs.rs (registration-integrity pass 2026-11-28).
    fn all_21_action_view_defs() {
        assert_eq!(ACTION_VIEW_DEFS.len(), 21);
    }
    #[test]
    fn all_5_action_env_defs() {
        assert_eq!(ACTION_ENV_DEFS.len(), 5);
    }
}
