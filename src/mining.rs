use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use serde_json::Value;

const MINT_ATTEMPTS: u32 = 8;

pub struct MintedBlock {
    pub height: u64,

    pub packed_txs: usize,
}

struct PendingWork {
    height: u64,
    coinbase_nonce: String,

    transaction_body_list: Vec<Value>,
}

impl PendingWork {
    fn packed_txs(&self) -> usize {
        self.transaction_body_list.len().saturating_sub(1)
    }
}

fn client() -> Client {
    Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| Client::new())
}

fn get_json(client: &Client, url: &str) -> Result<Value, String> {
    let body = client
        .get(url)
        .send()
        .map_err(|e| format!("GET {} failed: {}", url, e))?
        .text()
        .map_err(|e| format!("GET {} read failed: {}", url, e))?;
    serde_json::from_str(&body)
        .map_err(|e| format!("GET {} returned invalid JSON: {} ({})", url, e, body))
}

pub fn pool_pending_count(api_base: &str) -> Result<u64, String> {
    let value = get_json(&client(), &format!("{}pool_summary", api_base))?;
    let groups = value
        .as_object()
        .ok_or_else(|| format!("pool_summary is not an object: {}", value))?;
    Ok(groups.values().filter_map(Value::as_u64).sum())
}

fn fetch_pending_work(client: &Client, api_base: &str) -> Result<PendingWork, String> {
    let url = format!(
        "{}query/miner/pending?stuff=true&transaction=true",
        api_base
    );
    let value = get_json(client, &url)?;
    if value.get("ret").and_then(Value::as_i64) != Some(0) {
        return Err(format!("miner pending work unavailable: {}", value));
    }
    let height = value
        .get("height")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("miner pending work has no height: {}", value))?;
    let coinbase_nonce = value
        .get("coinbase_nonce")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("miner pending work has no coinbase nonce: {}", value))?
        .to_string();
    let transaction_body_list = value
        .get("transaction_body_list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(PendingWork {
        height,
        coinbase_nonce,
        transaction_body_list,
    })
}

fn submit_miner_success(
    client: &Client,
    api_base: &str,
    height: u64,
    block_nonce: u32,
    coinbase_nonce: &str,
) -> Result<(), String> {
    let url = format!(
        "{}submit/miner/success?height={}&block_nonce={}&coinbase_nonce={}",
        api_base, height, block_nonce, coinbase_nonce
    );
    let value = get_json(client, &url)?;
    if value.get("ret").and_then(Value::as_i64) != Some(0) {
        return Err(format!("miner submit rejected: {}", value));
    }
    Ok(())
}

pub fn mine_block(api_base: &str) -> Result<MintedBlock, String> {
    let client = client();
    let mut last_err = String::from("miner submit failed");
    for attempt in 0..MINT_ATTEMPTS {
        if attempt > 0 {
            thread::sleep(Duration::from_millis(50));
        }
        let work = match fetch_pending_work(&client, api_base) {
            Ok(work) => work,
            Err(e) => {
                last_err = e;
                continue;
            }
        };
        let packed_txs = work.packed_txs();
        match submit_miner_success(
            &client,
            api_base,
            work.height,
            attempt,
            &work.coinbase_nonce,
        ) {
            Ok(()) => {
                return Ok(MintedBlock {
                    height: work.height,
                    packed_txs,
                });
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}
