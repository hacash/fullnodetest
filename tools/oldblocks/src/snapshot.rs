//! Point-in-time file-copy snapshots of a (possibly LIVE) leveldb directory.
//!
//! The old node's data dirs are written by C++ leveldb (leveldb-sys) and may
//! belong to a running node. Opening such a directory with a leveldb
//! implementation would replay WALs, write new tables and delete obsolete
//! files — i.e. MUTATE it. This module therefore copies exactly the files a
//! read path needs (`CURRENT`, `MANIFEST-*`, `*.ldb`, `*.log`) into a
//! scratch directory and hands out only that copy.
//!
//! Consistency rules of a snapshot attempt:
//! - `.ldb` table files are immutable, so copying them races only with their
//!   deletion; a table referenced by the CURRENT manifest is never deleted
//!   while that manifest stays current.
//! - Hence a snapshot is consistent iff `CURRENT` and the manifest it names
//!   are byte-identical (mtime+size stable) across the whole copy window.
//!   Otherwise the attempt is discarded and retried.

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};

/// Files that are copied into a snapshot.
fn wanted(name: &str) -> bool {
    name == "CURRENT"
        || name.starts_with("MANIFEST-")
        || name.ends_with(".ldb")
        || name.ends_with(".log")
}

/// Owns a snapshot directory. By default the directory is deleted when this
/// guard drops; `keep` turns it into a plain handle.
#[derive(Debug)]
pub struct SnapshotGuard {
    path: PathBuf,
    keep: bool,
}

impl SnapshotGuard {
    /// A guard that deletes `path` on drop (best effort).
    pub fn managed(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    /// A guard that leaves `path` on disk (for `--keep-snapshot`).
    pub fn keep(path: PathBuf) -> Self {
        Self { path, keep: true }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn set_keep(&mut self, keep: bool) {
        self.keep = keep;
    }
}

impl Drop for SnapshotGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Default scratch root for snapshots: `$OLDBLOCKS_SCRATCH_DIR` or
/// `<system temp dir>/oldblocks-scratch`.
pub fn default_scratch_root() -> PathBuf {
    match std::env::var("OLDBLOCKS_SCRATCH_DIR") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => std::env::temp_dir().join("oldblocks-scratch"),
    }
}

fn mtime(path: &Path) -> Result<(SystemTime, u64)> {
    let meta = fs::metadata(path).map_err(|e| {
        Error::Io(std::io::Error::new(
            e.kind(),
            format!("stat {}: {}", path.display(), e),
        ))
    })?;
    Ok((meta.modified().unwrap_or(UNIX_EPOCH), meta.len()))
}

fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    match fs::copy(src, dst) {
        Ok(_) => Ok(()),
        // A live writer may delete (compact away) a file between readdir and
        // copy; surface as retryable.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Error::db(format!(
            "source file vanished during snapshot: {}",
            src.display()
        ))),
        Err(e) => Err(Error::Io(std::io::Error::new(
            e.kind(),
            format!("copy {} -> {}: {}", src.display(), dst.display(), e),
        ))),
    }
}

fn unique_run_dir(scratch_root: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos();
    scratch_root.join(format!("snap-{}-{}", process::id(), nanos))
}

/// Copies `source` into a fresh directory under `scratch_root`, retrying
/// while the source mutates under us (a small number of attempts; a busy
/// writer eventually yields a stable manifest window).
pub fn create_snapshot(
    source: &Path,
    scratch_root: &Path,
    keep: bool,
    attempts: usize,
) -> Result<SnapshotGuard> {
    let manifest_name = |dir: &Path| -> Result<String> {
        let raw = fs::read(dir.join("CURRENT")).map_err(|e| {
            Error::Io(std::io::Error::new(
                e.kind(),
                format!("read {}/CURRENT: {}", dir.display(), e),
            ))
        })?;
        let name = String::from_utf8_lossy(&raw).trim().to_string();
        if name.is_empty() {
            return Err(Error::corrupt(format!(
                "empty CURRENT in {}",
                dir.display()
            )));
        }
        Ok(name)
    };

    let mut last_err: Option<Error> = None;
    for _ in 0..attempts.max(1) {
        let run = unique_run_dir(scratch_root);
        fs::create_dir_all(&run)?;

        let attempt = (|| -> Result<()> {
            let manifest = manifest_name(source)?;
            let current_before = mtime(&source.join("CURRENT"))?;
            let manifest_before = mtime(&source.join(&manifest))?;

            copy_file(&source.join("CURRENT"), &run.join("CURRENT"))?;
            copy_file(&source.join(&manifest), &run.join(&manifest))?;

            for entry in fs::read_dir(source)? {
                let entry = entry.map_err(Error::Io)?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !wanted(&name) || name == manifest {
                    continue;
                }
                copy_file(&entry.path(), &run.join(name.as_ref()))?;
            }

            // Consistency verification: CURRENT and the manifest it names
            // must be unchanged across the copy window, and the copied
            // CURRENT must name the same manifest.
            let manifest_after_name = manifest_name(source)?;
            if manifest_after_name != manifest
                || mtime(&source.join("CURRENT"))? != current_before
                || mtime(&source.join(&manifest))? != manifest_before
            {
                return Err(Error::db(format!(
                    "source mutated during snapshot of {} (manifest switch or rewrite)",
                    source.display()
                )));
            }
            if manifest_name(&run)? != manifest {
                return Err(Error::db("snapshot CURRENT drifted from source CURRENT"));
            }
            Ok(())
        })();

        match attempt {
            Ok(()) => {
                let guard = if keep {
                    SnapshotGuard::keep(run)
                } else {
                    SnapshotGuard::managed(run)
                };
                return Ok(guard);
            }
            Err(e) => {
                last_err = Some(e);
                let _ = fs::remove_dir_all(&run);
            }
        }
    }
    Err(Error::db(format!(
        "could not take a stable snapshot of {} after {} attempts: {}",
        source.display(),
        attempts.max(1),
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unknown".to_string())
    )))
}
