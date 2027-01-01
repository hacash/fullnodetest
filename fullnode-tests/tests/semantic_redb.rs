//! Whole candidates from disk-backed snapshots, including a close and
//! reopen of the underlying database. The public storage factory exposes
//! an independent redb member via open_history_cache. Use that member as
//! a key/value device, partitioned into three stores per test.
#![cfg(feature = "redb")]
use base::types::BlockHeader;
use engine::{
    memstore::MemStorage,
    receipts::{BlockReceipts, ReceiptConfig},
    storage::{
        CommitMeta, DBRead, DBWrite, KvBlockDB, KvReceiptStore, SharedStorageBatch, SplitStorage,
        StateDB, Storage,
    },
    Engine,
};
use fullnode::{Backend, StoragePlan};
use mainnet::Mainnet;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Arc,
};
use sys::{Bytes, Rerr, Ret, ToHex};
mod s {
    pub type Snap = std::sync::Arc<dyn engine::state::StateSnapshot>;
    pub fn account(label: &str) -> sys::Account {
        sys::Account::create_by_password(label).unwrap()
    }
    pub fn addr(a: &sys::Account) -> field::Address {
        field::Address::from(*a.address())
    }
}
#[path = "../../tests/semantic/fault.rs"]
mod fault;
type Rows = BTreeMap<Vec<u8>, Vec<u8>>;
type Raw = Arc<dyn StateDB>;

struct Partition<T>(T, [u8; 3]);
fn cat(prefix: &[u8], k: &[u8]) -> Vec<u8> {
    [prefix, k].concat()
}
impl DBRead for Partition<Arc<dyn DBRead>> {
    fn get(&self, k: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.0.get(&cat(&self.1, k))
    }
    fn scan_prefix(&self, p: &[u8], visit: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        self.0.scan_prefix(&cat(&self.1, p), &mut |k, v| {
            assert!(k.starts_with(&self.1));
            visit(&k[self.1.len()..], v)
        })
    }
}

impl StateDB for Partition<Raw> {
    fn snapshot(&self) -> Ret<Arc<dyn DBRead>> {
        Ok(Arc::new(Partition(self.0.snapshot()?, self.1)))
    }
    fn write_sync(&self, writes: &[DBWrite<'_>]) -> Rerr {
        let keys = writes
            .iter()
            .map(|w| cat(&self.1, w.key))
            .collect::<Vec<_>>();
        let batch = keys
            .iter()
            .zip(writes)
            .map(|(key, w)| DBWrite {
                key,
                value: w.value,
            })
            .collect::<Vec<_>>();
        self.0.write_sync(&batch)
    }
    fn flush_interval(&self) -> Option<std::time::Duration> {
        self.0.flush_interval()
    }
    fn flush(&self) -> Rerr {
        self.0.flush()
    }
}

fn device(dir: &Path) -> Raw {
    let boot = StoragePlan::persistent(dir, Backend::Redb).open().unwrap();
    let storage = boot.open(mainnet::STATE_DB_VERSION).unwrap();
    storage
        .open_history_cache()
        .unwrap()
        .expect("physical redb member")
        .into()
}
fn bytes(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap();
    sys::bytes_from_hex(s.as_bytes(), s.len() / 2).unwrap()
}
fn part(db: &Raw, slot: u16, kind: u8) -> Box<dyn StateDB> {
    let [a, b] = slot.to_be_bytes();
    Box::new(Partition(db.clone(), [a, b, kind]))
}

struct Packet {
    key: String,
    data: Value,
    fault: Option<fault::ReadFailure>,
}
impl Packet {
    fn mount(&self, db: &Raw, slot: u16) -> Arc<SplitStorage> {
        let body = Box::new(KvBlockDB::new(part(db, slot, 1)));
        let world = part(db, slot, 2);
        if !self.data["receipts"].is_string() {
            return SplitStorage::open(body, world).unwrap();
        }
        let config = ReceiptConfig {
            open_height: 0,
            keep_blocks: 4096,
            features: BlockReceipts::decode(&bytes(&self.data["receipts"]))
                .unwrap()
                .features,
        };
        let receipts = Box::new(KvReceiptStore::open(part(db, slot, 3)).unwrap());
        SplitStorage::open_with_receipts(body, world, Some(config), Some(receipts)).unwrap()
    }

    fn rows(&self, close: bool) -> Rows {
        let b = &self.data;
        let mut rows = Rows::new();
        for item in b["publication"]["opening"].as_array().unwrap() {
            assert!(rows.insert(bytes(&item[0]), bytes(&item[1])).is_none());
        }
        if close && b["outcome"] == "ACCEPT" {
            for item in b["changes"].as_array().unwrap() {
                let k = bytes(&item[0]);
                let old = rows.remove(&k);
                assert_eq!(old, (!item[1].is_null()).then(|| bytes(&item[1])));
                if !item[2].is_null() {
                    rows.insert(k, bytes(&item[2]));
                }
            }
        }
        rows
    }

    fn seed(&self, raw: &Raw, slot: u16, header: &BlockHeader) {
        // Select a detached parent by height. Only its checkpoint and intro
        // are installed. No ancestor history is inferred from this marker.
        let h = header.height - 1;
        let parent = header.prev_hash.as_ref();
        let mut marker = b"HCS1".to_vec();
        marker.extend_from_slice(&1u64.to_be_bytes());
        marker.extend_from_slice(&h.to_be_bytes());
        marker.extend_from_slice(&bytes(&self.data["parent"]));
        marker.extend_from_slice(parent);
        let mut rows = vec![(b"\0split".to_vec(), marker)];
        rows.extend(
            self.rows(false)
                .into_iter()
                .map(|(k, v)| (cat(&[2], &k), v)),
        );
        let batch = rows
            .iter()
            .map(|(key, v)| DBWrite {
                key,
                value: Some(v),
            })
            .collect::<Vec<_>>();
        part(raw, slot, 2).write_sync(&batch).unwrap();
        if h > 0 {
            let intro = BlockHeader {
                height: h,
                ..Default::default()
            }
            .encode_intro();
            part(raw, slot, 1)
                .write_sync(&[
                    DBWrite {
                        key: b"_block.cursor",
                        value: Some(&h.to_be_bytes()),
                    },
                    DBWrite {
                        key: &cat(&[2], &h.to_be_bytes()),
                        value: Some(parent),
                    },
                    DBWrite {
                        key: &cat(&[1], parent),
                        value: Some(&intro),
                    },
                ])
                .unwrap();
        }
    }

    fn execute(&self, raw: &Raw, slot: u16, decoder: &Engine<Mainnet>) {
        let b = &self.data;
        let wire = Bytes::from_vec(bytes(&b["wire"]));
        let candidate = decoder.decode_block(wire.clone()).unwrap();
        assert_eq!(candidate.hash().as_ref().to_hex(), b["hash"]);
        let h = candidate.block().header.height;
        assert_eq!(h, b["height"].as_u64().unwrap());
        self.seed(raw, slot, &candidate.block().header);
        let db = self.mount(raw, slot);
        let parent = db.durable_snapshot();
        assert_eq!(parent.id().as_bytes().to_hex(), b["parent"]);
        assert_eq!(parent.bind().height, h - 1);
        assert_eq!(parent.bind().block_hash, candidate.block().header.prev_hash);
        let opening = self.rows(false);
        check_rows(&db, &parent, &opening);
        let p = if let Some(failure) = self.fault {
            failure.apply(&parent).0
        } else {
            parent.clone()
        };
        let e = Engine::open(Mainnet, MemStorage::with_receipts(db.receipt_config())).unwrap();
        match e.execute_block(p, &candidate, &e.cap_strict()) {
            Ok(out) => {
                assert_eq!(b["outcome"], "ACCEPT", "{}", self.key);
                assert_eq!(out.child_id.as_bytes().to_hex(), b["child"]);
                assert_eq!(
                    out.step.receipts().map(|r| r.encode()),
                    b["receipts"].is_string().then(|| bytes(&b["receipts"]))
                );
                let hash = candidate.hash();
                let batch = SharedStorageBatch {
                    steps: vec![out.step.clone()],
                    bodies: vec![(h, hash, wire)],
                    state_marker: Some(CommitMeta {
                        height: h,
                        hash,
                        marker: b"physical".to_vec(),
                    }),
                    meta_puts: vec![],
                    meta_dels: vec![],
                };
                let result = db.commit_batch_shared(parent.as_ref(), batch).unwrap();
                assert_eq!(result.id(), out.child_id);
                check_rows(&db, &result, &self.rows(true));
            }
            Err(err) => {
                assert_eq!(b["outcome"], "REJECT", "{} {err:?}", self.key);
                assert_eq!(b["error"], format!("{err:?}"));
                assert_eq!(db.durable_snapshot().id(), parent.id());
            }
        }
        check_rows(&db, &parent, &opening);
        // Seal this particular head after its block and optional receipt
        // dependencies. A device flush alone cannot publish the seal.
        db.flush().unwrap();
    }

    fn reopen(&self, raw: &Raw, slot: u16, report: &mut dyn Write) {
        let db = self.mount(raw, slot);
        let head = db.durable_snapshot();
        let b = &self.data;
        let accepted = b["outcome"] == "ACCEPT";
        let height = b["height"].as_u64().unwrap();
        let id = if accepted { "child" } else { "parent" };
        assert_eq!(head.id().as_bytes().to_hex(), b[id]);
        assert_eq!(head.bind().height, height - u64::from(!accepted));
        let generation = db.checkpoint().generation();
        assert_eq!(generation, if accepted { 2 } else { 1 });
        let hash = field::Hash::from(<[u8; 32]>::try_from(bytes(&b["hash"])).unwrap());
        if accepted {
            assert_eq!(head.bind().block_hash, hash);
        }
        assert_eq!(
            db.read_body(&hash).unwrap(),
            accepted.then(|| bytes(&b["wire"]))
        );
        assert_eq!(
            db.load_receipts(height, &hash).unwrap().map(|r| r.encode()),
            b["receipts"].is_string().then(|| bytes(&b["receipts"]))
        );
        let final_state = self.rows(true);
        check_rows(&db, &head, &final_state);
        writeln!(
            report,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.key,
            hash.as_ref().to_hex(),
            b["outcome"].as_str().unwrap(),
            head.bind().height,
            head.id().as_bytes().to_hex(),
            generation,
            final_state.len(),
            u8::from(b["receipts"].is_string())
        )
        .unwrap();
    }
}

fn check_rows(db: &SplitStorage, snapshot: &s::Snap, expected: &Rows) {
    let mut actual = Rows::new();
    db.scan_state(snapshot.as_ref(), &mut |k, v| {
        assert!(actual.insert(k.to_vec(), v.to_vec()).is_none())
    })
    .unwrap();
    assert_eq!(&actual, expected);
}

// Every batch gets an isolated temporary redb. Partitioning bounds setup
// time without sharing a state key, receipt key, block body, or head.
fn compare(packets: &mut Vec<Packet>, decoder: &Engine<Mainnet>, report: &mut dyn Write) {
    if packets.is_empty() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let raw = device(dir.path());
    for (i, v) in packets.iter().enumerate() {
        v.execute(&raw, i.try_into().unwrap(), decoder);
    }
    raw.flush().unwrap();
    assert_eq!(Arc::strong_count(&raw), 1);
    drop(raw);
    let reopened = device(dir.path());
    for (i, v) in packets.drain(..).enumerate() {
        v.reopen(&reopened, i.try_into().unwrap(), report);
    }
    drop(reopened);
    dir.close().unwrap();
    report.flush().unwrap();
}

#[test]
#[ignore = "requires archived signed openings from semantic-campaign.py"]
fn reopened_physical_heads() {
    reopen_selection(None);
}

// Additional streams retain complete opening images. Their row numbers are
// local to a single source, so we can divide large grids by line number and
// require an independent, complete join of all partitions in the reader.
#[test]
#[ignore = "requires a completed stream with full opening images"]
fn reopened_additional_heads() {
    let slice = std::env::var("SEMANTIC_REDB_SLICE").unwrap();
    let (part, total) = slice.split_once('/').unwrap();
    let part = part.parse::<usize>().unwrap();
    let total = total.parse::<usize>().unwrap();
    assert!(part < total);
    let other = match std::env::var("SEMANTIC_REDB_SELECT").as_deref() {
        Ok("all") => false,
        Ok("additional") => true,
        _ => panic!("choose all or additional records"),
    };
    reopen_selection(Some((part, total, other)));
}

fn reopen_selection(selection: Option<(usize, usize, bool)>) {
    let decoder = Engine::open(Mainnet, MemStorage::with_receipts(None)).unwrap();
    let cases = include_str!("../../semantics/catalog/cases.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split('\t').next().unwrap())
        .collect::<BTreeSet<_>>();
    let mut seen = BTreeSet::new();
    let output = std::env::var_os("SEMANTIC_REDB_OUTPUT").expect("new TSV output path");
    let mut report = BufWriter::new(std::fs::File::create_new(output).unwrap());
    writeln!(report,"source\tline\tid\tordinal\thash\tdecision\thead_height\tsnapshot\tgeneration\trows\treceipts").unwrap();
    let mut packets = vec![];
    let mut count = 0;
    let files = std::env::var_os("SEMANTIC_JOURNALS").unwrap();
    let limit = std::env::var("SEMANTIC_REDB_LIMIT")
        .ok()
        .map(|x| x.parse::<usize>().unwrap());
    if selection.is_some() {
        assert!(limit.is_none());
        assert_eq!(std::env::split_paths(&files).count(), 1);
    }
    for path in std::env::split_paths(&files) {
        let name = path.file_name().unwrap().to_str().unwrap();
        let group = name.strip_suffix(".jsonl.zst").unwrap();
        let group = group.strip_prefix("semantic_").unwrap_or(group);
        let filter = matches!(group, "assets" | "receivers" | "contracts" | "ledger");
        let mut proc = Command::new("zstd")
            .args(["-qdc", "--"])
            .arg(&path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(proc.stdout.take().unwrap());
        for (line, raw) in reader.lines().enumerate() {
            let text = raw.unwrap();
            if let Some((part, total, _)) = selection {
                if line % total != part {
                    continue;
                }
            }
            let mut row: Value = serde_json::from_str(&text).unwrap();
            let id = row["id"].as_str().unwrap().to_owned();
            let primary = cases.contains(id.as_str());
            if let Some((_, _, additional)) = selection {
                if additional && primary {
                    continue;
                }
            } else {
                if filter && !primary {
                    continue;
                }
                if primary {
                    assert!(seen.insert(id.clone()));
                }
            }
            for (i, b) in row["blocks"].as_array_mut().unwrap().iter_mut().enumerate() {
                if b.get("stage").is_some() {
                    assert_eq!(b["outcome"], "REJECT");
                    continue;
                }
                let key = format!("{name}\t{}\t{id}\t{i}", line + 1);
                packets.push(Packet {
                    key,
                    data: b.take(),
                    fault: fault::ReadFailure::at(&id, i),
                });
                count += 1;
                if packets.len() >= 128 {
                    compare(&mut packets, &decoder, &mut report);
                }
                if limit == Some(count) {
                    compare(&mut packets, &decoder, &mut report);
                    let _ = proc.kill();
                    proc.wait().unwrap();
                    return;
                }
            }
        }
        assert!(proc.wait().unwrap().success());
        compare(&mut packets, &decoder, &mut report);
        println!("{} done, {} physical candidate reads", name, count);
    }
    if selection.is_none() {
        assert_eq!(seen.len(), cases.len());
    }
    assert!(count > 0);
}
