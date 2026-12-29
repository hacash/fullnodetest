//! Test-only synchronous block production over the loopback node.
use reqwest::blocking::Client;
use serde_json::Value;
use std::time::Duration;

pub struct MintedBlock {
    pub height: u64,
    pub packed_txs: usize,
}

fn request(api_base: &str, route: &str, post: bool) -> Result<Value, String> {
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("{api_base}{route}");
    let req = if post {
        client.post(&url)
    } else {
        client.get(&url)
    };
    let body = req
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|e| format!("{url}: {e}"))?;
    let result: Value = serde_json::from_str(&body).map_err(|e| format!("{url}: {e}: {body}"))?;
    if result["ret"] != 0 {
        return Err(format!("{url}: {body}"));
    }
    Ok(result)
}

pub fn pool_pending_count(api_base: &str) -> Result<u64, String> {
    let value = request(api_base, "txpool", false)?;
    value["groups"]
        .as_array()
        .ok_or_else(|| format!("no pool groups: {value}"))?
        .iter()
        .map(|g| {
            g["count"]
                .as_u64()
                .ok_or_else(|| format!("missing pool count: {g}"))
        })
        .sum()
}

pub fn mine_block(api_base: &str) -> Result<MintedBlock, String> {
    let value = request(api_base, "test/mine", true)?;
    Ok(MintedBlock {
        height: value["height"]
            .as_u64()
            .ok_or_else(|| format!("missing height: {value}"))?,
        packed_txs: value["packed_txs"]
            .as_u64()
            .ok_or_else(|| format!("missing tx count: {value}"))? as usize,
    })
}
