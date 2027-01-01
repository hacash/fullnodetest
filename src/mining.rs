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
    let response = req.send().map_err(|e| format!("{url}: {e}"))?;
    let status = response.status();
    let body = response.text().map_err(|e| format!("{url}: {e}"))?;
    if !status.is_success() {
        return Err(format!("{url}: HTTP {status}: {body}"));
    }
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

pub const MAX_ADVANCE_BLOCKS: u64 = 128;

pub(crate) fn advance_target(start: u64, count: u64) -> Result<u64, String> {
    if !(1..=MAX_ADVANCE_BLOCKS).contains(&count) {
        return Err(format!("count must be in 1..={MAX_ADVANCE_BLOCKS}"));
    }
    let target = start
        .checked_add(count)
        .ok_or_else(|| "height overflow".to_string())?;
    if target > field::BlockHeight::MAX {
        return Err(format!("height overflow: {target}"));
    }
    Ok(target)
}

/// Commit one bounded batch of reward-only blocks. Never retry a submission
/// automatically: a timeout can occur after one or more blocks committed.
pub fn advance_height(api_base: &str, start: u64, count: u64) -> Result<u64, String> {
    let target = advance_target(start, count)?;
    let route = format!("test/advance?start={start}&count={count}");
    let value = request(api_base, &route, true)?;
    if value["start"] != start || value["height"] != target || value["packed_txs"] != 0 {
        return Err(format!(
            "invalid reward-only batch {start}..{target}: {value}"
        ));
    }
    Ok(target)
}

pub(crate) fn mine_height_transfer(api_base: &str, start: u64, id: &str) -> Result<u64, String> {
    let target = advance_target(start, 1)?;
    let route = format!("test/mine?start={start}&only_tx={id}");
    let value = request(api_base, &route, true)?;
    if value["height"] != target || value["packed_txs"] != 1 {
        return Err(format!(
            "invalid height transfer block at {target}: {value}"
        ));
    }
    Ok(target)
}
