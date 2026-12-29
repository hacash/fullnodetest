#[test]
fn admission_and_relay_are_independent() {
    for queued in [false, true] {
        for (stored, status, present) in [
            (StoreOutcome::Stored, "stored", true),
            (StoreOutcome::Replaced, "replaced", true),
            (StoreOutcome::Duplicate, "duplicate", true),
            (
                StoreOutcome::NotStored(PoolRejection::Capacity),
                "capacity",
                false,
            ),
            (
                StoreOutcome::NotStored(PoolRejection::UnderpricedReplacement),
                "underpriced_replacement",
                false,
            ),
        ] {
            let v = PoolResult { stored, queued }.render(json!({"id":"i","hash":"h"}));
            assert_eq!(v["hash"], "h");
            assert_eq!(v["status"], status);
            assert_eq!(v["pool_accepted"], present);
            assert_eq!(v["relay_queued"], queued);
            assert_eq!(v.get("err").is_some(), !present && !queued);
            assert_eq!(
                v["ret"].as_i64().unwrap_or(0),
                i64::from(!present && !queued)
            );
        }
    }
}
