//! Test helpers shared by the integration tests (same paths as the binary,
//! no dataset dependency baked in).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use engine::storage::Storage;
use sys::Ret;

use crate::compare::{CompareReport, ScanSink};
use crate::run::{self, Config, Mode, StorageKind};

/// Dump/compare-only configuration (no replay loop).
#[derive(Clone, Debug, Default)]
pub struct DumpConfig {
    pub dump: Option<PathBuf>,
    pub compare: Option<PathBuf>,
}

/// A trusted/strict replay config over `data` to `to` with the default
/// replay backend and per-block commits.
pub fn run_config(data: PathBuf, to: u64, mode: Mode) -> Config {
    Config {
        mode,
        data,
        from: None,
        to,
        commit_every: 100,
        storage: StorageKind::Replay,
        dump: None,
        compare: None,
        progress_every: 0,
        save_ckpt: None,
        load_ckpt: None,
        validation_time: crate::run::ValidationTime::HostStart,
        side_hashes: Vec::new(),
    }
}

/// Run the replay loop (same entry as the binary).
pub fn run(cfg: Config) -> Ret<String> {
    run::run(cfg)
}

/// Dump + compare against a fixed dump/compare pair.
pub fn dump_and_compare(
    storage: &Arc<dyn Storage>,
    cfg: &DumpConfig,
) -> Ret<Option<String>> {
    run::dump_and_compare(storage, cfg.dump.as_deref(), cfg.compare.as_deref())
}

/// Compare a fixed row set against a synthetic old dump (no engine needed).
pub fn compare_rows(
    cfg: &DumpConfig,
    rows: impl IntoIterator<Item = (Vec<u8>, Vec<u8>)>,
) -> Ret<CompareReport> {
    let mut sink = ScanSink::new(cfg.dump.as_deref(), cfg.compare.as_deref())?;
    for (k, v) in rows {
        sink.row(&k, &v)?;
    }
    sink.finish()
}

/// All durable state rows through `storage` (sorted by key).
pub fn dump_rows(
    storage: &Arc<dyn Storage>,
    snapshot: &Arc<dyn engine::state::StateSnapshot>,
) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let mut rows = BTreeMap::new();
    storage
        .scan_state(snapshot.as_ref(), &mut |k, v| {
            rows.insert(k.to_vec(), v.to_vec());
        })
        .expect("scan");
    rows
}
