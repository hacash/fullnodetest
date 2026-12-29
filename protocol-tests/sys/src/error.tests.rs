#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_classes_round_trip_through_their_numeric_origins() {
        for (class, origin, code) in [
            ("ledger_rule", 10, 0),
            ("invalid_format", 11, 0),
            ("not_found", 12, 0),
            ("missing_param_section", 13, 0),
            ("missing_registry_entry", 14, 0),
            ("already_registered", 15, 0),
            ("unsupported", 16, 0),
            ("out_of_gas", 17, 0),
            ("entry_limit", 18, 0),
            ("storage_read_failed", 20, 581),
            ("state_decode_failed", 21, 582),
        ] {
            let error = errc(class, "error");
            assert_eq!((error.origin, error.code), (origin, code));
            assert_eq!(error.class(), Some(class));
            assert!(error.is_fault());
            let numeric = from_parts(ErrorKind::Fault, code, origin, "error");
            assert_eq!(error, numeric);
            assert!(numeric.is(class));
            assert_eq!(fault_origin(origin, "other").class(), Some(class));
            assert_eq!(crate::errfc!(class, "{}", "error"), numeric);
            assert_eq!(crate::errc(class, "error"), numeric);
            assert_eq!(from_class(class, "error"), numeric);
        }
        assert_eq!(Error::fault_origin(19, "extension").class(), None);
    }

    #[test]
    fn merge_and_rethrow_keep_the_winning_origin() {
        let gas = from_parts(ErrorKind::Fault, 401, 17, "gas").with_extra_class("detail");
        let revert = from_parts(ErrorKind::Revert, 605, 18, "revert");
        assert!(revert.is_revert() && revert.is(codes::ENTRY_LIMIT));
        let thrown = revert.merge_upgrade(gas.clone());
        assert!(thrown.is_fault() && thrown.is(codes::OUT_OF_GAS) && thrown.is("detail"));
        assert_eq!(thrown.code, 401);
        let fatal = thrown.merge_upgrade(errc(codes::STORAGE_READ_FAILED, "disk"));
        assert!(fatal.is_fatal() && fatal.is("detail"));
        assert_eq!(fatal.class(), Some(codes::STORAGE_READ_FAILED));
        assert!(!fatal.is(codes::OUT_OF_GAS));
        assert_eq!(hacash_sys::Error::fault_origin(17, "base").class(), None);
        assert_eq!(hacash_sys::errc(codes::OUT_OF_GAS, "base").origin, 0);
        assert_eq!(fault_origin(254, "extension").class(), None);
    }
}
