//! State dump + old-dump comparison.
//!
//! Dump format (same as the old node's `state.jsonl`): `key_hex TAB
//! value_hex`, one row per line, rows visited in key order (`Storage::
//! scan_state` walks the merged state map, which is a `BTreeMap` — sorted).
//!
//! Compare: BOTH sides are sorted by key bytes, so the diff is a streaming
//! merge over the scan callback — no side is ever fully materialized in
//! memory. The old-node bookkeeping keys `_chain.root_hash` /
//! `_chain.root_height` are excluded from the diff (E-ORCH: not consensus
//! state; the engine keeps its own meta namespace).

use std::io::{BufRead, BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

use engine::state::StateSnapshot;
use engine::storage::Storage;
use sys::{errc, Ret, ToHex};

/// Old-node root markers excluded from the diff (E-ORCH acceptance rules).
pub const EXCLUDED_KEYS: [&[u8]; 2] = [b"_chain.root_hash", b"_chain.root_height"];

fn excluded(key: &[u8]) -> bool {
    EXCLUDED_KEYS.iter().any(|k| k == &key)
}

/// One differing key.
pub struct Diff {
    pub key_hex: String,
    /// Where the key is missing: "old" (only in the old dump), "replay"
    /// (only in ours) or "value" (present on both sides, different bytes).
    pub side: &'static str,
}

/// Outcome of a compare pass.
pub struct CompareReport {
    pub diff_count: usize,
    pub first: Vec<Diff>,
    /// Rows visited on each side (diagnostics).
    pub our_rows: u64,
    pub old_rows: u64,
}

/// The old dump reader: lazily pulls the next non-excluded `(key, value)`
/// row; asserts the file is sorted by key bytes (the merge relies on it).
struct OldReader {
    lines: std::io::Lines<std::io::BufReader<std::fs::File>>,
    pending: Option<(Vec<u8>, Vec<u8>)>,
    done: bool,
    rows: u64,
    last_key: Option<Vec<u8>>,
    path: String,
}

impl OldReader {
    fn open(path: &Path) -> Ret<Self> {
        let file = std::fs::File::open(path)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("open {}: {e}", path.display())))?;
        Ok(OldReader {
            lines: std::io::BufReader::new(file).lines(),
            pending: None,
            done: false,
            rows: 0,
            last_key: None,
            path: path.display().to_string(),
        })
    }

    /// Ensure `pending` holds the next row (or `done`).
    fn fill(&mut self) -> Ret<()> {
        if self.pending.is_some() || self.done {
            return Ok(());
        }
        while let Some(line) = self.lines.next() {
            let line = line
                .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("read {}: {e}", self.path)))?;
            let line = line.trim_end_matches(['\n', '\r']);
            if line.is_empty() {
                continue;
            }
            let (khex, vhex) = line.split_once('\t').ok_or_else(|| {
                errc(
                    sys::codes::INVALID_FORMAT,
                    format!("{}: row without TAB separator", self.path),
                )
            })?;
            let key = decode_hex(khex, self.path.as_str())?;
            let value = decode_hex(vhex, self.path.as_str())?;
            if let Some(last) = &self.last_key {
                if key < *last {
                    return Err(errc(
                        sys::codes::INVALID_FORMAT,
                        format!("{}: rows not sorted by key ({} after {})", self.path,
                            key.to_hex(), last.to_hex()),
                    ));
                }
            }
            self.last_key = Some(key.clone());
            if excluded(&key) {
                continue;
            }
            self.rows += 1;
            self.pending = Some((key, value));
            return Ok(());
        }
        self.done = true;
        Ok(())
    }

    fn peek(&mut self) -> Ret<Option<&(Vec<u8>, Vec<u8>)>> {
        self.fill()?;
        Ok(self.pending.as_ref())
    }

    fn advance(&mut self) {
        self.pending = None;
    }
}

fn decode_hex(s: &str, path: &str) -> Ret<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return Err(errc(
            sys::codes::INVALID_FORMAT,
            format!("{path}: odd-length hex field"),
        ));
    }
    sys::bytes_from_hex(s.as_bytes(), s.len() / 2).map_err(|e| {
        errc(sys::codes::INVALID_FORMAT, format!("{path}: bad hex field: {}", e.msg))
    })
}

/// The diff sink: optional dump writer + optional old-side merge, driven by
/// one `scan_state` pass.
pub struct ScanSink {
    writer: Option<BufWriter<std::fs::File>>,
    old: Option<OldReader>,
    pub diffs: Vec<Diff>,
    pub diff_count: usize,
    pub our_rows: u64,
}

impl ScanSink {
    /// Prepare the sink: `dump` writes the scan, `compare` diffs against the
    /// old dump.
    pub fn new(dump: Option<&Path>, compare: Option<&Path>) -> Ret<Self> {
        let writer = match dump {
            Some(path) => {
                let file = std::fs::File::create(path).map_err(|e| {
                    errc(sys::codes::STORAGE_READ_FAILED, format!("create {}: {e}", path.display()))
                })?;
                Some(BufWriter::new(file))
            }
            None => None,
        };
        let old = match compare {
            Some(path) => Some(OldReader::open(path)?),
            None => None,
        };
        Ok(ScanSink { writer, old, diffs: Vec::new(), diff_count: 0, our_rows: 0 })
    }

    fn note_diff(&mut self, key: &[u8], side: &'static str) {
        self.diff_count += 1;
        if self.diffs.len() < 20 {
            self.diffs.push(Diff { key_hex: key.to_hex(), side });
        }
    }

    /// The scan_state callback.
    pub fn row(&mut self, key: &[u8], value: &[u8]) -> Ret<()> {
        self.our_rows += 1;
        if let Some(w) = &mut self.writer {
            let mut line = String::with_capacity(key.len() * 2 + value.len() * 2 + 2);
            line.push_str(&key.to_hex());
            line.push('\t');
            line.push_str(&value.to_hex());
            line.push('\n');
            w.write_all(line.as_bytes())
                .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("write dump: {e}")))?;
        }
        // Merge-compare against the old side (both sorted by key bytes).
        loop {
            let peeked = match self.old.as_mut() {
                None => return Ok(()),
                Some(old) => match old.peek()? {
                    None => {
                        self.note_diff(key, "replay");
                        return Ok(());
                    }
                    Some((k, v)) => (k.clone(), v.clone()),
                },
            };
            let (okey, ovalue) = peeked;
            if okey.as_slice() < key {
                self.note_diff(&okey, "old");
                if let Some(old) = self.old.as_mut() {
                    old.advance();
                }
                continue;
            }
            if okey.as_slice() == key {
                if ovalue != value {
                    self.note_diff(key, "value");
                }
                if let Some(old) = self.old.as_mut() {
                    old.advance();
                }
                return Ok(());
            }
            // okey > key: our key is missing on the old side.
            self.note_diff(key, "replay");
            return Ok(());
        }
    }

    /// Finish the scan: drain the remaining old-side rows and flush.
    pub fn finish(&mut self) -> Ret<CompareReport> {
        let mut old_rows = 0u64;
        let mut old = self.old.take();
        if let Some(reader) = old.as_mut() {
            loop {
                let peeked = match reader.peek()? {
                    None => break,
                    Some((k, _)) => k.clone(),
                };
                self.note_diff(&peeked, "old");
                reader.advance();
            }
            old_rows = reader.rows;
        }
        if let Some(w) = &mut self.writer {
            w.flush()
                .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("flush dump: {e}")))?;
        }
        Ok(CompareReport {
            diff_count: self.diff_count,
            first: std::mem::take(&mut self.diffs),
            our_rows: self.our_rows,
            old_rows,
        })
    }
}

/// Scan the durable state through `storage` into the sink. The scan
/// callback cannot return errors, so a sink failure aborts further rows and
/// surfaces once the scan returns.
pub fn scan_into_sink(
    storage: &Arc<dyn Storage>,
    snapshot: Arc<dyn StateSnapshot>,
    sink: &mut ScanSink,
) -> Ret<()> {
    let mut failure: Option<String> = None;
    let _ = storage.scan_state(snapshot.as_ref(), &mut |k, v| {
        if failure.is_some() {
            return;
        }
        if let Err(e) = sink.row(k, v) {
            failure = Some(e.msg);
        }
    });
    match failure {
        Some(msg) => Err(errc(sys::codes::STORAGE_READ_FAILED, msg)),
        None => Ok(()),
    }
}
