#[test]
fn persistent_storage_defaults_to_buffered_writes() {
    for backend in [Backend::LevelDb, Backend::Redb] {
        assert!(matches!(
            StoragePlan::persistent("data", backend),
            StoragePlan::Persistent { sync: false, .. }
        ));
    }
}
