//! IA-DEPLOY-02 / IA-DEPLOY-01 — `fitshc deploy` against a FAKE quote node.
//!
//! Drives the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) with a loopback
//! HTTP server that plays `GET /query/contract/storage_fee`, so the quote
//! pricing branch runs end to end — which no other suite does (the golden
//! pack pins the `protocol_cost` branch only).
//!
//! IA-DEPLOY-02: the deploy price is a fixed point — the price changes the
//! transaction's billing size, the billing size changes the type3 fee
//! purity, and the purity rescales the price. With a node floor purity
//! tuned to the purity the transaction exhibits at the *bigger* price
//! encoding, the price chases between two encodings and cannot settle; the
//! deploy must still succeed (exit code unchanged) but must WARN on stderr
//! with the last price and the move. A floor equal to the current purity
//! settles in one round and must stay silent.
//!
//! Everything is self-contained: fixtures live in a self-deleting /tmp
//! scratch dir, so the suite produces zero lock-file / golden drift.

use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// `protocol/codec/tx.rs` Type3 SIGN_ITEM_SIZE — the canonical billing size
/// of an unsigned single-signer tx is its encoded length plus one sign item.
const SIGN_ITEM_SIZE: usize = 97;

/// Self-deleting temp dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-deploy-quote-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Write the one-contract project wired to the fake node's port.
    fn project(&self, port: u16) {
        fs::write(
            self.0.join("Solo.fitsh"),
            "pragma fitsh 1.0.0\n\ncontract Solo {\n    function external ping(a: u64) -> u64 { return a }\n}\n",
        )
        .expect("contract fixture");
        fs::write(
            self.0.join("fitsh.toml"),
            format!(
                "[project]\nmain = \"Solo.fitsh\"\n\n\
                 [node]\napi = \"http://127.0.0.1:{port}\"\n\n\
                 [deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\n"
            ),
        )
        .expect("toml fixture");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("spawn the fitshc binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A loopback HTTP node serving a QUEUE of canned
/// `/query/contract/storage_fee` answers, one per connection.
struct FakeNode {
    port: u16,
    responses: Arc<Mutex<VecDeque<String>>>,
    requests: Arc<AtomicUsize>,
}

impl FakeNode {
    fn start(responses: Vec<String>) -> FakeNode {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the fake quote node");
        let port = listener.local_addr().expect("local addr").port();
        let node = FakeNode {
            port,
            responses: Arc::new(Mutex::new(responses.into())),
            requests: Arc::new(AtomicUsize::new(0)),
        };
        let responses = Arc::clone(&node.responses);
        let requests = Arc::clone(&node.requests);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                // Drain the whole request header before answering: the CLI
                // writes the request in several pieces, and closing early
                // would leave unread bytes -> RST instead of a clean FIN.
                let mut buf = Vec::new();
                let mut chunk = [0u8; 2048];
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                    }
                }
                requests.fetch_add(1, Ordering::SeqCst);
                let body = responses
                    .lock()
                    .expect("response queue")
                    .pop_front()
                    .unwrap_or_else(|| "\"no canned response\"".to_string());
                let mut stream = stream;
                stream
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\n\
                             Content-Type: application/json\r\n\
                             Content-Length: {}\r\n\
                             Connection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .ok();
            }
        });
        node
    }

    /// One storage-fee document: full price `full_u232` (u232 pricing
    /// sub-units), no discount tier, floor purity `floor_purity`.
    fn quote(full_u232: u128, floor_purity: u64) -> String {
        format!(
            "{{\"ret\":0,\"periods\":10,\"p_max\":10000,\
             \"fee_full_u232\":\"{full_u232}\",\"fee_discount_u232\":null,\
             \"next_periods_lo\":10,\"next_periods_hi\":20,\
             \"fee_purity_floor\":{floor_purity}}}"
        )
    }
}

/// Build the project once; deploy reads `tgt/<flavor>/Solo.code`.
fn build(scr: &Scratch) {
    let out = run_in(scr.path(), &["build", "--target", "tgt"]);
    assert!(out.status.success(), "build: {}", stderr_of(&out));
}

fn deploy(scr: &Scratch) -> Output {
    run_in(scr.path(), &["deploy", "--unit", "Solo", "--target", "tgt"])
}

fn submit(scr: &Scratch) -> Value {
    let text =
        fs::read_to_string(scr.path().join("tgt/release/Solo.submit.json")).expect("submit json");
    serde_json::from_str(&text).expect("submit json document")
}

fn tx_len(scr: &Scratch) -> usize {
    fs::read(scr.path().join("tgt/release/Solo.tx"))
        .expect("tx file")
        .len()
}

/// The default `[deploy]` fee (`1:248`) in u232 pricing sub-units — the
/// numerator of the type3 fee purity the node's floor competes with.
fn fee_u232() -> u128 {
    field::Amount::from("1:248")
        .expect("fee amount")
        .to_unit_u128(base::FEE_PRICING_UNIT)
        .expect("fee in u232")
}

#[test]
fn an_unsettleable_price_warns_and_still_deploys() {
    // 255e6 u232 = mantissa 255 (1-byte amount encoding); 256e6 crosses the
    // 2-byte boundary, billing one extra byte and moving the purity.
    let small = 255_000_000u128;
    let big = 256_000_000u128;
    let f = fee_u232();

    // Probe round (floor 0 = never rescale): read off the encoded tx length
    // at both price encodings, hence the canonical billing sizes.
    let node = FakeNode::start(vec![FakeNode::quote(small, 0), FakeNode::quote(big, 0)]);
    let scr = Scratch::new("settle-warn");
    scr.project(node.port);
    build(&scr);

    let out = deploy(&scr);
    assert!(out.status.success(), "probe deploy: {}", stderr_of(&out));
    assert_eq!(submit(&scr)["protocol_cost"], "255:238", "probe price");
    let len_small = tx_len(&scr);
    let s_small = len_small + SIGN_ITEM_SIZE;
    // Zone sanity for the cycle below: the small price must lift across the
    // 2-byte encoding boundary by less than a whole 2-byte range, i.e. the
    // ceil lands in the 256..=259 mantissa zone (260+ would strip a zero
    // and read as a 1-byte amount again). The lift is 255e6/s_small u232,
    // so this holds for every billing size down to 64 bytes.
    assert!(s_small >= 64, "billing size {s_small} leaves the safe zone");

    let out = deploy(&scr);
    assert!(
        out.status.success(),
        "probe big deploy: {}",
        stderr_of(&out)
    );
    assert_eq!(submit(&scr)["protocol_cost"], "256:238", "probe big price");
    let len_big = tx_len(&scr);
    assert_eq!(len_big, len_small + 1, "the big price bills one more byte");
    let s_big = len_big + SIGN_ITEM_SIZE;

    // The real run: floor purity equals the purity the tx exhibits at the
    // BIG encoding, so from the big side the price is reproduced exactly
    // (255e6) while the small side always lifts across the boundary — a
    // 2-cycle the 4-round budget cannot settle.
    let floor = (f / s_big as u128) as u64;
    node.responses
        .lock()
        .expect("response queue")
        .push_back(FakeNode::quote(small, floor));

    let out = deploy(&scr);
    assert!(
        out.status.success(),
        "an unsettled price must not block the deploy: {}",
        stderr_of(&out)
    );
    let err = stderr_of(&out);
    assert!(err.contains("did not settle"), "stderr: {err}");
    assert!(err.contains("fitshc: warning:"), "stderr: {err}");
    assert!(err.contains("last price 255:238"), "stderr: {err}");
    // The price lands back on the small encoding after the round budget.
    assert_eq!(submit(&scr)["protocol_cost"], "255:238", "last price");
    assert_eq!(tx_len(&scr), len_small, "the warned deploy used that price");
    // The quote stayed visible on stdout and exactly three queries were made.
    assert!(
        stdout_of(&out).contains("node quote:"),
        "{}",
        stdout_of(&out)
    );
    assert_eq!(
        node.requests.load(Ordering::SeqCst),
        3,
        "one query per deploy"
    );
}

#[test]
fn a_settling_price_stays_silent() {
    // Floor purity equals the purity at the quoted (small) encoding: the
    // first round reproduces the price and the deploy must not warn.
    let small = 255_000_000u128;
    let f = fee_u232();

    let node = FakeNode::start(vec![FakeNode::quote(small, 0)]);
    let scr = Scratch::new("settle-ok");
    scr.project(node.port);
    build(&scr);

    let out = deploy(&scr);
    assert!(out.status.success(), "probe deploy: {}", stderr_of(&out));
    let len_small = tx_len(&scr);
    let s_small = len_small + SIGN_ITEM_SIZE;

    let floor = (f / s_small as u128) as u64;
    node.responses
        .lock()
        .expect("response queue")
        .push_back(FakeNode::quote(small, floor));

    let out = deploy(&scr);
    assert!(out.status.success(), "settling deploy: {}", stderr_of(&out));
    let err = stderr_of(&out);
    assert!(
        !err.contains("did not settle"),
        "a settled price must not warn: {err}"
    );
    assert_eq!(submit(&scr)["protocol_cost"], "255:238");
    assert_eq!(
        node.requests.load(Ordering::SeqCst),
        2,
        "one query per deploy"
    );
}
