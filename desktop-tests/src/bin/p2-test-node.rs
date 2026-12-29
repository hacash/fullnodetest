//! P2 fixture control node — TEST-ONLY tool, never shipped in the app.
//!
//! Starts the embedded devkit test chain (chain id 56832) in-process on a
//! data directory, optionally funds addresses at genesis (FRESH
//! directories), mints fixture blocks, optionally submits one signed
//! transaction from a hex file, prints a JSON snapshot on stdout and then
//! waits for SIGTERM/SIGINT to shut the node down cleanly.
//!
//! ```text
//! p2-test-node --dir <path> [--network devkit-test]
//!              [--fund <42-hex-address>=<mei>]... [--produce N]
//!              [--submit <hexfile>] [--once]
//! ```
//!
//! Every non-snapshot line on stdout is one JSON object, so the harness
//! reads events line by line and the final snapshot is the last line.
//! The Rust integration tests remain the primary evidence; this bin only
//! gives the later python UI harness deterministic start/stop commands.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use desktop_tests::local_node::{DevkitFunding, LocalNode, Network, NodeCallError, TxBytes};
use field::Address;
use sys::ToHex;

const HELP: &str = "\
usage: p2-test-node --dir <path> [--network devkit-test]
                    [--fund <42-hex-address>=<mei>]... [--produce N]
                    [--submit <hexfile>] [--once]

  --dir          data directory (created; locked while running)
  --network      only devkit-test is implemented for the fixture bin
  --fund         genesis funding ADDRESS=MEI (Amount::mei units; 1 unit = 1 HAC);
                 applies to FRESH directories, repeatable
  --produce      mint N canonical fixture blocks after startup
  --submit       path to a file with one signed transaction in hex
  --once         exit after the snapshot instead of waiting for a signal";

static STOP: AtomicBool = AtomicBool::new(false);
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

extern "C" fn on_signal(_signum: i32) {
    STOP.store(true, Ordering::SeqCst);
}

extern "C" {
    fn signal(signum: i32, handler: usize) -> usize;
}

fn install_signal_handlers() {
    // SAFETY: installs a minimal async-signal-safe handler that only
    // stores into an atomic; `on_signal` performs no allocation or locking.
    unsafe {
        signal(SIGINT, on_signal as *const () as usize);
        signal(SIGTERM, on_signal as *const () as usize);
    }
}

struct Args {
    dir: PathBuf,
    fund: Vec<DevkitFunding>,
    produce: u64,
    submit: Option<PathBuf>,
    once: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut dir = None;
    let mut fund = Vec::new();
    let mut produce = 0u64;
    let mut submit = None;
    let mut once = false;
    let mut network = Network::DevKitTest;
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        let mut value = |flag: &str| iter.next().ok_or_else(|| format!("{flag} needs a value"));
        match arg.as_str() {
            "--dir" => dir = Some(PathBuf::from(value("--dir")?)),
            "--network" => {
                let name = value("--network")?;
                network =
                    Network::from_name(&name).ok_or_else(|| format!("unknown network '{name}'"))?;
            }
            "--fund" => {
                let raw = value("--fund")?;
                let (addr_hex, amount) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("--fund expects ADDRESS=MEI, got '{raw}'"))?;
                let address = address_from_hex(addr_hex)?;
                let amount_mei: u64 = amount
                    .parse()
                    .map_err(|_| format!("--fund amount must be a u64, got '{amount}'"))?;
                fund.push(DevkitFunding {
                    address,
                    amount_mei,
                });
            }
            "--produce" => {
                let raw = value("--produce")?;
                produce = raw
                    .parse()
                    .map_err(|_| format!("--produce must be a u64, got '{raw}'"))?;
            }
            "--submit" => submit = Some(PathBuf::from(value("--submit")?)),
            "--once" => once = true,
            "--help" | "-h" => return Err(HELP.to_string()),
            other => return Err(format!("unknown argument '{other}'\n{HELP}")),
        }
    }
    if network != Network::DevKitTest {
        return Err("the fixture bin only runs devkit-test".to_string());
    }
    Ok(Args {
        dir: dir.ok_or_else(|| format!("--dir is required\n{HELP}"))?,
        fund,
        produce,
        submit,
        once,
    })
}

fn address_from_hex(hex: &str) -> Result<Address, String> {
    if hex.len() != Address::SIZE * 2 {
        return Err(format!(
            "address must be {} hex chars, got {}",
            Address::SIZE * 2,
            hex.len()
        ));
    }
    let bytes = sys::bytes_from_hex(hex.as_bytes(), Address::SIZE).map_err(|err| err.msg)?;
    let arr: [u8; Address::SIZE] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| "address hex size".to_string())?;
    Ok(Address::from(arr))
}

/// Read a hex transaction file with a hard 64 KiB source cap.
fn read_submit_file(path: &std::path::Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|err| err.to_string())?;
    if meta.len() > 64 * 1024 {
        return Err("submit file exceeds 64 KiB".to_string());
    }
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    Ok(text.trim().to_string())
}

fn wait_running(node: &mut LocalNode) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = node.snapshot();
        if status.node.lifecycle == desktop_tests::contract::NodeLifecycle::Running {
            return Ok(());
        }
        if let Some(error) = status.error {
            return Err(format!("node failed to start: {error}"));
        }
        if Instant::now() > deadline {
            return Err("node did not reach Running within 30s".to_string());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn event(kind: &str, body: &str) -> String {
    format!("{{\"event\":{},{} }}", json_string(kind), body)
}

fn main() {
    install_signal_handlers();
    let args = match parse_args() {
        Ok(args) => args,
        Err(help) => {
            eprintln!("p2-test-node: {help}");
            std::process::exit(2);
        }
    };
    if let Err(exit) = run(args) {
        eprintln!("p2-test-node: {}", exit.msg);
        std::process::exit(1);
    }
}

fn run(args: Args) -> Result<(), sys::Error> {
    let mut node = LocalNode::with_network(args.dir.clone(), Network::DevKitTest);
    node.fund_devkit_accounts(args.fund.clone());
    node.start();
    wait_running(&mut node).map_err(sys::err)?;

    // Submit FIRST, produce SECOND (T09): the fixture pool is in-memory, so
    // with the old produce→submit order a `--submit … --produce N --once`
    // run minted its blocks on an EMPTY pool and the submitted transaction
    // was lost at shutdown — the block events could never include it. The
    // harness (ui/tests/wallet-p2-linux.py a-return-and-broadcast) needs the
    // submitted transaction inside the produced blocks.
    if let Some(path) = &args.submit {
        let hex = read_submit_file(path).map_err(sys::err)?;
        let outcome = node.submit_signed_tx(TxBytes::Hex(hex)).map_err(map_call)?;
        println!("{}", event("submit", &submit_json(&outcome)));
    }

    for _ in 0..args.produce {
        let (height, hash) = node.produce_devkit_block().map_err(map_call)?;
        println!(
            "{}",
            event(
                "block",
                &format!(
                    "\"height\":{height},\"hash\":{}",
                    json_string(&hash.as_ref().to_hex())
                )
            )
        );
    }

    println!("{}", snapshot_json(&mut node, &args.fund));

    if args.once {
        node.shutdown().map_err(sys::err)?;
        println!("{}", event("stopped", "\"clean\":true"));
        return Ok(());
    }
    while !STOP.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
    node.shutdown().map_err(sys::err)?;
    println!("{}", event("stopped", "\"clean\":true"));
    Ok(())
}

fn map_call(error: NodeCallError) -> sys::Error {
    match error {
        NodeCallError::Unavailable(err) => err,
        NodeCallError::NotRunning => sys::errc("node_not_running", "embedded node not running"),
        NodeCallError::InvalidInput(what) => sys::errc(sys::codes::INVALID_FORMAT, what),
        NodeCallError::NotSupported => sys::errc(sys::codes::UNSUPPORTED, "not supported here"),
    }
}

fn submit_json(outcome: &desktop_tests::local_node::SubmitOutcome) -> String {
    use desktop_tests::local_node::SubmitOutcome as O;
    let (kind, extra) = match outcome {
        O::Accepted { relay } => ("accepted", format!("\"relay\":{relay}")),
        O::KnownDuplicate => ("duplicate", String::new()),
        O::Rejected { class } => ("rejected", format!("\"reason\":{}", json_string(class))),
        O::Unknown { class } => (
            "unknown",
            match class {
                Some(class) => format!("\"reason\":{}", json_string(class)),
                None => String::new(),
            },
        ),
    };
    let mut body = format!("\"outcome\":{}", json_string(kind));
    if !extra.is_empty() {
        body.push(',');
        body.push_str(&extra);
    }
    body
}

fn snapshot_json(node: &mut LocalNode, funded: &[DevkitFunding]) -> String {
    let status = node.snapshot();
    let snapshot = status.node.snapshot;
    let chain = snapshot.chain;
    let tip = snapshot.tip;
    let mut out = String::new();
    out.push_str("\"network\":");
    out.push_str(&json_string(node.network().name()));
    out.push_str(",\"lifecycle\":");
    out.push_str(&json_string(&format!("{:?}", status.node.lifecycle)));
    if let Some(chain) = chain {
        out.push_str(&format!(
            ",\"chain_id\":{},\"genesis\":{}",
            chain.chain_id,
            json_string(&chain.genesis_hash.as_ref().to_hex())
        ));
    }
    if let Some(tip) = tip {
        out.push_str(&format!(
            ",\"height\":{},\"head_hash\":{},\"tip_timestamp\":{}",
            tip.height,
            json_string(&tip.hash.as_ref().to_hex()),
            tip.timestamp
        ));
    }
    if !funded.is_empty() {
        out.push_str(",\"balances\":[");
        let rows: Vec<String> = funded
            .iter()
            .map(|row| {
                let line = match node.balance(&row.address) {
                    Ok(report) => format!(
                        "{{\"addr\":{},\"amount\":{},\"height\":{}}}",
                        json_string(&report.address.as_ref().to_hex()),
                        json_string(&report.amount.to_fin_string()),
                        report.height
                    ),
                    Err(error) => format!(
                        "{{\"addr\":{},\"error\":{}}}",
                        json_string(&row.address.as_ref().to_hex()),
                        json_string(&map_call(error).msg)
                    ),
                };
                line
            })
            .collect();
        out.push_str(&rows.join(","));
        out.push(']');
    }
    format!("{{\"event\":\"snapshot\",{out}}}")
}
