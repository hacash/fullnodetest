//! Restore a parent using only its opening, with the recorded out-of-band
//! interruption reapplied when required by the case.
use crate::{
    fault,
    s::{self, *},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
};

pub fn bytes(data: &Value) -> Vec<u8> {
    hex::decode(data.as_str().expect("full reference bytes")).unwrap()
}

pub fn restore(
    c: &Chain,
    b: &Value,
    bind: field::Hash,
    failed_read: Option<fault::ReadFailure>,
) -> (Snap, BTreeMap<Vec<u8>, Vec<u8>>) {
    use engine::state::ParentBind;
    let h = b["height"].as_u64().unwrap();
    let parent = c.parent(h);
    let mut fork = parent.fork();
    let pairs = b["publication"]["opening"].as_array().unwrap();
    let mut opening = BTreeMap::new();
    for row in pairs {
        let (key, data) = (bytes(&row[0]), bytes(&row[1]));
        fork.set(&key, data.clone());
        assert!(opening.insert(key, data).is_none());
    }
    for k in s::publication::materialize(&parent).keys() {
        if !opening.contains_key(k) {
            fork.del(k);
        }
    }
    fork.stamp_producing_bind(ParentBind {
        height: h - 1,
        block_hash: bind,
    });
    let p = fork.freeze().unwrap().0;
    assert_eq!(s::publication::materialize(&p), opening);
    if let Some(failure) = failed_read {
        note(match failure {
            fault::ReadFailure::Diamond => "DIA-032 requested a local read fault on YWWWWW",
            fault::ReadFailure::Account => "AST-040 requested a local balance read fault on B",
        });
        (failure.apply(&p).0, opening)
    } else {
        (p, opening)
    }
}

pub fn project(b: &Value, opening: &mut BTreeMap<Vec<u8>, Vec<u8>>) {
    for change in b["changes"].as_array().unwrap() {
        let key = bytes(&change[0]);
        let prev = opening.remove(&key);
        assert_eq!(prev, (!change[1].is_null()).then(|| bytes(&change[1])));
        if !change[2].is_null() {
            opening.insert(key, bytes(&change[2]));
        }
    }
}

pub fn read(path: &Path, mut visit: impl FnMut(Value)) {
    let mut child = if path.extension().is_some_and(|v| v == "zst") {
        Some(
            Command::new("zstd")
                .args(["-qdc", "--"])
                .arg(path)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    } else {
        None
    };
    let source: Box<dyn std::io::Read> = if let Some(proc) = &mut child {
        Box::new(proc.stdout.take().unwrap())
    } else {
        Box::new(std::fs::File::open(path).unwrap())
    };

    for line in BufReader::new(source).lines() {
        visit(serde_json::from_str(&line.unwrap()).unwrap());
    }
    if let Some(mut proc) = child {
        assert!(proc.wait().unwrap().success());
    }
}
