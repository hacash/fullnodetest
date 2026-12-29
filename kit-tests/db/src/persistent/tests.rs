use std::sync::Arc;

use engine::storage::{DBRead, DBWrite, StateDB};
use sys::Rerr;

use super::{open_db, Backend};

#[test]
fn storage_errors_retain_engine_classes() {
    use engine::codes;

    assert_eq!(codes::COMMIT_REJECTED, "engine_commit_rejected");
    assert_eq!(codes::COMMIT_FAILED, "engine_commit_failed");
    assert_eq!(codes::COMMIT_UNCERTAIN, "engine_commit_uncertain");
    assert_eq!(codes::STORAGE_CORRUPT, "engine_storage_corrupt");
}

fn put<'a>(key: &'a [u8], value: &'a [u8]) -> DBWrite<'a> {
    DBWrite {
        key,
        value: Some(value),
    }
}

// Exercise the engine's public imports against backends built on sys::kv.
fn check_kv(backend: Backend) -> Rerr {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data");
    {
        let db: Box<dyn StateDB> = open_db(&path, backend, true, true, true)?;
        let empty: Arc<dyn DBRead> = db.snapshot()?;
        db.write_sync(&[
            put(b"a2", b"old"),
            put(b"b", b"other"),
            put(b"a1", b"x"),
            put(b"a2", b"y"),
        ])?;
        assert!(empty.is_empty()?);

        let snapshot = db.snapshot()?;
        let mut rows = Vec::new();
        snapshot.scan_prefix(b"a", &mut |k, v| rows.push((k.to_vec(), v.to_vec())))?;
        assert_eq!(
            rows,
            [
                (b"a1".to_vec(), b"x".to_vec()),
                (b"a2".to_vec(), b"y".to_vec())
            ]
        );

        let mut visits = 0;
        let error = snapshot
            .try_scan_prefix(b"a", &mut |_, _| {
                visits += 1;
                Err(sys::errc("stop_scan", "stop"))
            })
            .unwrap_err();
        assert!(error.is("stop_scan"));
        assert_eq!(visits, 1);

        db.write_sync(&[DBWrite {
            key: b"a1",
            value: None,
        }])?;
        assert_eq!(snapshot.get(b"a1")?.as_deref(), Some(b"x".as_slice()));
        assert_eq!(db.get(b"a1")?, None);
    }
    let reopened = open_db(&path, backend, true, false, true)?;
    assert_eq!(reopened.get(b"a1")?, None);
    assert_eq!(reopened.get(b"a2")?.as_deref(), Some(b"y".as_slice()));
    Ok(())
}

#[cfg(feature = "leveldb")]
#[test]
fn leveldb_kv_contract() -> Rerr {
    check_kv(Backend::LevelDb)
}

#[cfg(feature = "redb")]
#[test]
fn redb_kv_contract() -> Rerr {
    check_kv(Backend::Redb)
}
