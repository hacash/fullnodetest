#[cfg(test)]
mod tests {
    use super::*;

    /// Self-deleting temp directory (no tempfile dev-dependency).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> TempDir {
            let base = std::env::temp_dir().join(format!(
                "fitshc-publish-{}-{}-{}",
                tag,
                std::process::id(),
                unix_nanos()
            ));
            fs::create_dir_all(&base).unwrap();
            TempDir(base)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn read(&self, name: &str) -> Option<Vec<u8>> {
            fs::read(self.0.join(name)).ok()
        }

        fn has_txn_dir(&self) -> bool {
            fs::read_dir(&self.0)
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.file_name().to_string_lossy().starts_with(".fitshc-txn-"))
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// All writes succeed.
    #[test]
    fn commit_publishes_all_staged_files() {
        let d = TempDir::new("all-ok");
        fs::write(d.path().join("keep.txt"), b"OLD").unwrap();
        let mut t = Publish::new();
        t.stage(d.path(), "fresh.txt", b"FRESH".to_vec());
        t.stage(d.path(), "keep.txt", b"NEW".to_vec());
        t.commit().unwrap();
        assert_eq!(d.read("fresh.txt").unwrap(), b"FRESH");
        assert_eq!(d.read("keep.txt").unwrap(), b"NEW");
    }

    /// Mid-commit failure in one dir: the old file's bytes restored as-is, the new file deleted.
    #[test]
    fn rollback_restores_old_bytes_and_removes_new_file() {
        let d = TempDir::new("mid-fail");
        fs::write(d.path().join("old1.txt"), b"OLD1").unwrap();
        fs::write(d.path().join("old2.txt"), b"OLD2").unwrap();
        let mut t = Publish::new();
        t.stage(d.path(), "new.txt", b"NEWFILE".to_vec());
        t.stage(d.path(), "old1.txt", b"NEW1".to_vec());
        t.stage(d.path(), "old2.txt", b"NEW2".to_vec());
        // renames: 1 = publish new.txt; 2 = backup old1; 3 = publish old1;
        // 4 = backup old2; 5 = publish old2 → fail here.
        t.fail_at_rename = Some(5);
        let err = t.commit().unwrap_err();
        assert!(err.contains("injected failure"));
        // Published old1 (had backup): new bytes deleted, old bytes restored.
        assert_eq!(d.read("old1.txt").unwrap(), b"OLD1");
        // Moved-without-replacement old2: backup moved back onto the target.
        assert_eq!(d.read("old2.txt").unwrap(), b"OLD2");
        // New file without backup: deleted.
        assert_eq!(d.read("new.txt"), None);
        assert!(!d.has_txn_dir());
    }

    /// Failure in the later dir of several: the earlier dir's published files roll back.
    #[test]
    fn rollback_spans_directories() {
        let d1 = TempDir::new("multi-a");
        let d2 = TempDir::new("multi-b");
        fs::write(d1.path().join("x.txt"), b"XOLD").unwrap();
        let mut t = Publish::new();
        t.stage(d1.path(), "x.txt", b"XNEW".to_vec());
        t.stage(d2.path(), "y.txt", b"Y".to_vec());
        // renames: 1 = backup d1/x.txt; 2 = publish d1/x.txt; 3 = publish
        // d2/y.txt (no target) → fail here, after d1 already published.
        t.fail_at_rename = Some(3);
        assert!(t.commit().is_err());
        // The earlier dir's published file rolled back to the original bytes.
        assert_eq!(d1.read("x.txt").unwrap(), b"XOLD");
        // The later dir has zero residue.
        assert_eq!(d2.read("y.txt"), None);
        assert!(!d1.has_txn_dir());
        assert!(!d2.has_txn_dir());
    }

    /// Drop without commit: rolled back (staging memory-only, zero disk change, no new dirs).
    #[test]
    fn drop_without_commit_writes_nothing() {
        let d = TempDir::new("drop");
        fs::write(d.path().join("keep.txt"), b"K").unwrap();
        let mut t = Publish::new();
        t.stage(d.path(), "keep.txt", b"NEW".to_vec());
        t.stage(d.path(), "a.txt", b"A".to_vec());
        drop(t);
        assert_eq!(d.read("keep.txt").unwrap(), b"K");
        assert_eq!(d.read("a.txt"), None);
        assert!(!d.has_txn_dir());
    }

    /// No residual txn dirs after success (multi-dir, covering overrides and additions).
    #[test]
    fn commit_success_removes_txn_dirs() {
        let d1 = TempDir::new("txn-a");
        let d2 = TempDir::new("txn-b");
        fs::write(d1.path().join("over.txt"), b"O").unwrap();
        let mut t = Publish::new();
        t.stage(d1.path(), "over.txt", b"OVER-NEW".to_vec());
        t.stage(d1.path(), "add.txt", b"ADD".to_vec());
        t.stage(d2.path(), "other.txt", b"OTHER".to_vec());
        t.commit().unwrap();
        assert_eq!(d1.read("over.txt").unwrap(), b"OVER-NEW");
        assert_eq!(d1.read("add.txt").unwrap(), b"ADD");
        assert_eq!(d2.read("other.txt").unwrap(), b"OTHER");
        assert!(!d1.has_txn_dir());
        assert!(!d2.has_txn_dir());
    }

    /// IA-BUILD-12: a txn-dir cleanup failure must not report an already
    /// completed publish as failed — the artifacts are fully on disk, and an
    /// Err exit code would make the caller think the disk never changed.
    /// Degrades to a stderr warning and Ok; residual txn dirs are tolerated
    /// by the module's design.
    #[test]
    fn commit_succeeds_when_txn_cleanup_fails() {
        let d = TempDir::new("cleanup-fail");
        let mut t = Publish::new();
        t.stage(d.path(), "a.txt", b"A".to_vec());
        t.fail_remove_txn = true;
        t.commit()
            .expect("cleanup failure must not fail the commit");
        assert_eq!(d.read("a.txt").unwrap(), b"A");
        assert!(d.has_txn_dir());
    }

    /// the commit-phase `.fitshc-lock` gate. A held lock (live pid)
    /// blocks the second acquirer with a directed error naming the pid; a
    /// stale lock (dead pid / unparsable content) is stolen with a warning;
    /// dropping the guard removes the lock file.
    #[test]
    fn target_dir_lock_blocks_live_pid_and_steals_stale() {
        let d = TempDir::new("lock-b8");
        let lock_path = d.path().join(".fitshc-lock");

        // Fresh acquire: the lock file is created carrying our pid.
        let guard = match TargetDirLock::acquire(d.path()) {
            Ok(g) => g,
            Err(e) => panic!("fresh acquire must succeed: {e}"),
        };
        assert!(lock_path.is_file());
        assert_eq!(
            fs::read_to_string(&lock_path).unwrap(),
            std::process::id().to_string(),
            "the lock file records the holding pid"
        );
        // A second acquire in this process (our pid is alive) is refused.
        let err = match TargetDirLock::acquire(d.path()) {
            Err(e) => e,
            Ok(_) => panic!("a held lock must refuse the second acquirer"),
        };
        assert!(
            err.contains("locked by another fitshc")
                && err.contains(&std::process::id().to_string()),
            "{err}"
        );
        // Release: the lock file is gone, the next acquire succeeds.
        drop(guard);
        assert!(!lock_path.exists(), "drop removes the lock file");
        let re = match TargetDirLock::acquire(d.path()) {
            Ok(g) => g,
            Err(e) => panic!("re-acquire after release must succeed: {e}"),
        };
        drop(re);

        // Stale faces: a dead pid (u32 max — no such process) and an
        // unparsable/empty file both steal with the warning, not refuse.
        for stale in ["4294967295", "not-a-pid", ""] {
            fs::write(&lock_path, stale).unwrap();
            let stolen = match TargetDirLock::acquire(d.path()) {
                Ok(g) => g,
                Err(e) => panic!("a stale lock ({stale:?}) is stolen, not refused: {e}"),
            };
            drop(stolen);
        }
    }
}
