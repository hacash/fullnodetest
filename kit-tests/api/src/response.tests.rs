#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_protocol_errors_keep_their_json_class_across_the_api_boundary() {
        for (origin, code, class) in [
            (10, 0, "ledger_rule"),
            (17, 401, "out_of_gas"),
            (18, 0, "entry_limit"),
            (20, 581, "storage_read_failed"),
            (21, 582, "state_decode_failed"),
        ] {
            let error = sys::error::from_parts(sys::ErrorKind::Fault, code, origin, "failure");
            let expected = json!({"ret":1, "err":"failure", "code":class});
            assert_eq!(failure(&error, false), expected);
            assert_eq!((ResponsePolicy::default().failure)(&error, false), expected);
        }
    }

    #[test]
    fn map_node_outcomes_for_v2_without_changing_legacy_codes() {
        for (ret, outcome, expected) in [
            (1, "stale", S::CONFLICT),
            (1, "already_known", S::CONFLICT),
            (1, "side_branch", S::CONFLICT),
            (2, "deferred", S::ACCEPTED),
            (2, "bid_window", S::SERVICE_UNAVAILABLE),
        ] {
            let mut body = json!({"ret":ret, "status":outcome});
            assert_eq!(status(&mut body), expected);
            assert_eq!(body["code"], outcome);
        }
        for (code, expected) in [
            ("transaction_not_found", S::NOT_FOUND),
            ("not_found", S::NOT_FOUND),
            ("pool_rejected", S::CONFLICT),
            ("cursor_invalidated", S::CONFLICT),
            ("response_too_large", S::PAYLOAD_TOO_LARGE),
            ("invalid_selector", S::BAD_REQUEST),
        ] {
            let mut body = json!({"ret":1, "code":code});
            assert_eq!(status(&mut body), expected);
            assert_eq!(body["code"], code);
        }
    }

    #[test]
    fn timeout_recovery_hints_keep_the_legacy_message() {
        for (hint, key, message) in [
            (None, "hash", "submission timed out; check by hash"),
            (
                Some("height"),
                "height",
                "submission timed out; check by height",
            ),
            (Some("mint"), "mint", "submission timed out; check by hash"),
        ] {
            let mut body = submission_timeout(hint);
            assert_eq!(status(&mut body), S::ACCEPTED);
            assert_eq!(body["retry"], false);
            assert_eq!(body["check_by"], key);
            assert_eq!(body["err"], message);
            assert_eq!(body["code"], "submission_unknown");
        }
    }

    #[test]
    fn preserve_public_error_class_and_retry_category() {
        let mut body = failure(&sys::errc("transaction_not_found", "missing"), false);
        assert_eq!(status(&mut body), S::NOT_FOUND);
        let mut body = failure(&sys::errc("node_tx_stale_head", "stale"), true);
        assert_eq!(body["category"], "read_conflict");
        assert_eq!(body["retry"], true);
        assert_eq!(status(&mut body), S::SERVICE_UNAVAILABLE);
    }
}
