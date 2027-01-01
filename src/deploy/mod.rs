use std::{collections::VecDeque, sync::Mutex, thread::*, time::Duration};

use reqwest::blocking::Client as HttpClient;

use crate::wire::Builder;
use crate::wire::curtimes;
use field::*;
use mainnet::{MainnetAction as ActionRef, Transaction};
use protocol::transfer::*;
use sys::*;

// Deploy tx queue: enqueued by deploy_tx on the main thread inside run(),
// drained FIFO by the start thread spawned at the end of run(). Formerly a
// `static mut` VecDeque (D1 SUSPECT #6): single-threaded use was only safe by
// accident and any additional enqueue/drain site would race across the
// run()->spawn thread boundary. The Mutex keeps the same FIFO order and the
// same start timing (all pushes complete before the consumer spawns).
// Send bound comes from base::Transaction (Encode + Send + Sync + Debug).
static TX_LIST: Mutex<VecDeque<Transaction>> = Mutex::new(VecDeque::new());

include! {"./common.rs"}
include! {"./trs.rs"}

fn local_http_client() -> HttpClient {
    HttpClient::builder()
        .no_proxy()
        .build()
        .unwrap_or_else(|_| HttpClient::new())
}

pub fn run(api_addr: &str) {
    drop(start_deploy(api_addr));
}

/// Autotests must not race the startup transaction for the first block.
pub fn start_deploy(api_addr: &str) -> JoinHandle<()> {
    eprintln!("[Deploy] run() called");
    deploy_base_transfer();
    eprintln!(
        "[Deploy] deploy_base_transfer() finished, TX_LIST length = {}",
        TX_LIST.lock().unwrap().len()
    );

    let api_addr = api_addr.to_string();
    spawn(move || start(&api_addr))
}

fn deploy_tx(tx: Transaction) {
    TX_LIST.lock().unwrap().push_back(tx)
}

fn start(api_addr: &str) {
    wait_for_server(api_addr);
    let count = TX_LIST.lock().unwrap().len();
    eprintln!("[Deploy] Processing {} transactions", count);
    while let Some(tx) = TX_LIST.lock().unwrap().pop_front() {
        submit_tx_with_mint_block(api_addr, tx)
    }
    eprintln!("[Deploy] Finished processing transactions");
}

fn wait_for_server(api_addr: &str) {
    let client = local_http_client();
    const POLL_MS: u64 = 100;
    const MAX_TRIES: u64 = 300;
    for i in 0..MAX_TRIES {
        match client.get(format!("{}latest", api_addr)).send() {
            Ok(resp) if resp.status().is_success() => {
                eprintln!("[Deploy] Server ready after {}ms", i * POLL_MS);
                return;
            }
            Err(_) => {
                sleep(Duration::from_millis(POLL_MS));
            }
            _ => {
                sleep(Duration::from_millis(POLL_MS));
            }
        }
    }
    eprintln!("[Deploy] Warning: Server not ready after 30 seconds, proceeding anyway");
}

fn submit_tx_with_mint_block(api_addr: &str, tx: Transaction) {
    submit_tx(api_addr, tx);
    mint_block(api_addr);
}

fn mint_block(api_addr: &str) {
    match crate::mining::mine_block(api_addr) {
        Ok(minted) => eprintln!(
            "[Deploy] minted block {} ({} tx from pool)",
            minted.height, minted.packed_txs
        ),
        Err(e) => eprintln!("[Deploy] mint_block error: {}", e),
    }
}

fn submit_tx(api_addr: &str, tx: Transaction) {
    let txdata = tx.encode();
    let url = &format!(
        "{}submit/transaction?encoding=raw&only_insert_txpool=true",
        api_addr
    );
    match local_http_client().post(url).body(txdata).send() {
        Ok(resp) => match resp.text() {
            Ok(text) => eprintln!("[Deploy] submit_tx response: {}", text),
            Err(e) => eprintln!("[Deploy] submit_tx read error: {}", e),
        },
        Err(e) => {
            eprintln!("[Deploy] submit_tx error: {}", e);
        }
    }
}
