//! F8.6 (FIX WP8a) — `state.json` schema conformance + parser round-trip.
//!
//! The schema file this test guards lives at `fitshc/schema/state.schema.json`
//! (JSON Schema draft 2020-12). No schema-validation crate was added (plan
//! rule: no new external dependencies), so the schema's key constraints are
//! mirrored here as hand-written checks over `serde_json::Value`
//! ([`constraint_check`]) and the anti-drift work is done two ways:
//!
//! 1. **Round-trip through the production parser**: sample text →
//!    `simchain::parse_state_json` → canonical JSON mirror → serialize →
//!    parse again → field-by-field equality. If the parser's field set or
//!    semantics drift, the mirror or the comparison breaks.
//! 2. **Drift guards**: the negative shapes both parsers reject (unknown
//!    fields, duplicate keys, decimals > 16, zero cap, non-canonical serials,
//!    bad literals) are pinned as failing cases.
//!
//! The chain-layer parser ([`devchain::sim::simchain::parse_state_json`]) is
//! the one exercised here (the world-layer twin lives in the fitshc crate and
//! has its own unit tests in `fitshc/src/teststate.rs`; the layer split is
//! documented in the schema description). Embedded samples are verbatim
//! corpus files; the full corpus sweep runs with
//! `WP8A_STATE_SAMPLES_DIR=<dir> cargo test -p testkit --offline --test
//! state_json_roundtrip` (kept out of the default run so the gate stays
//! hermetic — the corpus repo is not a fullnode dependency).

use std::collections::HashMap;

use devchain::sim::simchain::{SimStateSetup, parse_state_json};
use field::Address;
use serde_json::{Map, Value as Json, json};

// ---------------------------------------------------------------------------
// Embedded samples — verbatim corpus files (fullnodetest/defi-tests) plus one
// synthetic full-coverage document. Corpus is read-only; these are snapshots.
// ---------------------------------------------------------------------------

const SAMPLE_SMOKE: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "alice": { "pass": "smoke-alice-pass" },
    "bob": { "pass": "smoke-bob-pass" }
  },
  "balances": {
    "alice": { "hac": "100:248" },
    "bob": { "hac": "10:248" },
    "caller": { "hac": "10:248" }
  },
  "storage": {}
}"#;

const SAMPLE_CORE: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "alice": { "pass": "core-alice-pass" },
    "bob": { "pass": "core-bob-pass" }
  },
  "balances": {
    "alice": {
      "hac": "100:248",
      "sat": 100000,
      "diamonds": ["WTYUIA"],
      "assets": [{ "serial": 36, "amount": 1000000000 }]
    },
    "bob": { "hac": "10:248", "sat": 1000 },
    "caller": { "hac": "10:248" }
  },
  "storage": {}
}"#;

const SAMPLE_FLASHLOAN: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "deployer": { "pass": "flash-deployer-pass" },
    "pooler": { "pass": "flash-pooler-pass" },
    "alice": { "pass": "flash-alice-pass" },
    "bob": { "pass": "flash-bob-pass" }
  },
  "asset_metas": {
    "31": { "issuer": "Y2gDu9Ku32w6jSPCjX8y3QzT5t3XdPNkM", "cap": "1000000000000", "decimals": 8 }
  },
  "balances": {
    "deployer": { "hac": "100:248" },
    "pooler": { "hac": "100:248" },
    "alice": { "hac": "1000:248" },
    "caller": { "hac": "10:248" },
    "Y2gDu9Ku32w6jSPCjX8y3QzT5t3XdPNkM": { "assets": [{ "serial": 31, "amount": 1000000000000 }] }
  },
  "storage": {}
}"#;

const SAMPLE_FRAGMENT_NOMETA: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "alice": { "pass": "fragment-alice-pass" }
  },
  "balances": {
    "alice": { "hac": "100:248" }
  },
  "storage": {}
}"#;

const SAMPLE_FRAGMENT_NEGDEC: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "alice": { "pass": "fragment-alice-pass" },
    "HacdsFragment": "kTfTUVgLA4xrRVfruvvsWZpGxhd877GXQ"
  },
  "asset_metas": {
    "1028": { "issuer": "HacdsFragment", "cap": 1677721600000000, "decimals": 6 }
  },
  "balances": {
    "alice": { "hac": "100:248" },
    "HacdsFragment": { "assets": [{ "serial": 1028, "amount": 1677721600000000 }] }
  },
  "storage": {}
}"#;

const SAMPLE_FRAGMENT_NEGDIA: &str = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "addr": {
    "alice": { "pass": "fragment-alice-pass" },
    "HacdsFragment": "kTfTUVgLA4xrRVfruvvsWZpGxhd877GXQ"
  },
  "asset_metas": {
    "1028": { "issuer": "HacdsFragment", "cap": 1677721600000000, "decimals": 8 }
  },
  "balances": {
    "alice": { "hac": "100:248" },
    "HacdsFragment": { "assets": [{ "serial": 1028, "amount": 1677721600000000 }], "diamonds": ["WTYUIA"] }
  },
  "storage": {}
}"#;

/// Synthetic full-coverage sample: anchor-form `addr`, absent `author` /
/// `height`, string `cap`, `ticket` + `name` meta fields, and all three
/// storage literal forms (decimal integer, 0x bytes, readable address).
const SAMPLE_SYNTHETIC: &str = r#"{
  "addr": {
    "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "wacct": { "pass": "world-pass" }
  },
  "balances": {
    "vault": { "hac": "1,000:248", "sat": 0 },
    "wacct": { "diamonds": ["WTYUIA", "WWWTYU"], "assets": [{ "serial": 5, "amount": 7 }] }
  },
  "asset_metas": {
    "1001": { "issuer": "vault", "cap": "1000000000000000000", "decimals": 6,
              "ticket": "HUSD", "name": "Hacash Labs USD" }
  },
  "storage": {
    "vault": [
      { "key": "0x01", "value": "10" },
      { "key": "7", "value": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" }
    ]
  }
}"#;

const EMBEDDED: &[(&str, &str)] = &[
    ("smoke/state.json", SAMPLE_SMOKE),
    ("core/state.json", SAMPLE_CORE),
    ("flashloan/state.json", SAMPLE_FLASHLOAN),
    ("fragment/state.nometa.json", SAMPLE_FRAGMENT_NOMETA),
    ("fragment/state.negdec.json", SAMPLE_FRAGMENT_NEGDEC),
    ("fragment/state.negdia.json", SAMPLE_FRAGMENT_NEGDIA),
    ("synthetic/full-coverage", SAMPLE_SYNTHETIC),
];

// ---------------------------------------------------------------------------
// Hand-written schema key-constraint checker (mirrors
// fitshc/schema/state.schema.json; keeps the test dependency-free).
// ---------------------------------------------------------------------------

fn is_amount_text(s: &str) -> bool {
    // `<digits>:<unit>` / plain integer / decimal / comma grouping — the
    // `field::Amount::from` text surface (sign/cross-field exactness is
    // parser-level, per the schema description).
    let body = s.strip_prefix('-').unwrap_or(s);
    let (num, unit) = match body.split_once(':') {
        Some((n, u)) => (n, Some(u)),
        None => (body, None),
    };
    if let Some(u) = unit {
        return !u.is_empty() && u.bytes().all(|b| b.is_ascii_digit());
    }
    let num = num.replace(',', "");
    let (int_part, frac_ok) = match num.split_once('.') {
        Some((i, f)) => (i, !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit())),
        None => (num.as_str(), true),
    };
    !int_part.is_empty() && int_part.bytes().all(|b| b.is_ascii_digit()) && frac_ok
}

fn is_canonical_serial(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_digit())
        && (s.len() == 1 || !s.starts_with('0'))
        && s != "0"
}

fn is_u64_text(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok()
}

fn check_balance_entry(who: &str, e: &Json) -> Result<(), String> {
    let obj = e
        .as_object()
        .ok_or_else(|| format!("balances.'{who}' must be an object"))?;
    for (k, val) in obj {
        match k.as_str() {
            "hac" => {
                let s = val
                    .as_str()
                    .ok_or_else(|| format!("balances.'{who}'.hac must be an amount string"))?;
                if !is_amount_text(s) {
                    return Err(format!("balances.'{who}'.hac '{s}' is not an amount text"));
                }
            }
            "sat" => {
                if !val.is_u64() {
                    return Err(format!(
                        "balances.'{who}'.sat must be a non-negative integer"
                    ));
                }
            }
            "diamonds" => {
                let arr = val
                    .as_array()
                    .ok_or_else(|| format!("balances.'{who}'.diamonds must be an array"))?;
                if arr.iter().any(|d| !d.is_string()) {
                    return Err(format!("balances.'{who}'.diamonds entries must be strings"));
                }
            }
            "assets" => {
                let arr = val
                    .as_array()
                    .ok_or_else(|| format!("balances.'{who}'.assets must be an array"))?;
                for a in arr {
                    let ao = a.as_object().ok_or_else(|| {
                        format!("balances.'{who}'.assets entries must be objects")
                    })?;
                    let serial = ao
                        .get("serial")
                        .ok_or_else(|| format!("balances.'{who}'.assets entry missing 'serial'"))?
                        .as_u64()
                        .ok_or_else(|| {
                            format!("balances.'{who}'.assets serial must be a non-negative integer")
                        })?;
                    let _ = serial;
                    let amount = ao
                        .get("amount")
                        .ok_or_else(|| format!("balances.'{who}'.assets entry missing 'amount'"))?;
                    let ok = amount.is_u64() || amount.as_str().map(is_u64_text).unwrap_or(false);
                    if !ok {
                        return Err(format!(
                            "balances.'{who}'.assets amount must be a non-negative integer or decimal string"
                        ));
                    }
                    for extra in ao.keys() {
                        if extra != "serial" && extra != "amount" {
                            return Err(format!(
                                "unknown field '{extra}' in balances.'{who}'.assets"
                            ));
                        }
                    }
                }
            }
            other => {
                return Err(format!("unknown field '{other}' in balances.'{who}'"));
            }
        }
    }
    Ok(())
}

fn check_asset_meta(serial_key: &str, m: &Json) -> Result<(), String> {
    if !is_canonical_serial(serial_key) {
        return Err(format!(
            "asset_metas key '{serial_key}' is not a canonical decimal serial"
        ));
    }
    let obj = m
        .as_object()
        .ok_or_else(|| format!("asset_metas.'{serial_key}' must be an object"))?;
    for (k, val) in obj {
        match k.as_str() {
            "issuer" => {
                if !val.is_string() {
                    return Err(format!(
                        "asset_metas.'{serial_key}'.issuer must be a string"
                    ));
                }
            }
            "cap" => {
                let ok = val.as_u64().map(|n| n >= 1).unwrap_or(false)
                    || val.as_str().map(is_u64_text).unwrap_or(false);
                if !ok {
                    return Err(format!(
                        "asset_metas.'{serial_key}'.cap must be a positive integer or decimal string"
                    ));
                }
            }
            "decimals" => {
                let d = val.as_u64().ok_or_else(|| {
                    format!("asset_metas.'{serial_key}'.decimals must be a non-negative integer")
                })?;
                if d > 16 {
                    return Err(format!(
                        "asset_metas.'{serial_key}'.decimals cannot exceed 16"
                    ));
                }
            }
            "ticket" => {
                let t = val
                    .as_str()
                    .ok_or_else(|| format!("asset_metas.'{serial_key}'.ticket must be a string"))?;
                if t.is_empty() || t.len() > 10 {
                    return Err(format!(
                        "asset_metas.'{serial_key}'.ticket length must be 1 ~ 10"
                    ));
                }
            }
            "name" => {
                let n = val
                    .as_str()
                    .ok_or_else(|| format!("asset_metas.'{serial_key}'.name must be a string"))?;
                if n.is_empty() || n.len() > 32 {
                    return Err(format!(
                        "asset_metas.'{serial_key}'.name length must be 1 ~ 32"
                    ));
                }
            }
            other => {
                return Err(format!(
                    "unknown field '{other}' in asset_metas.'{serial_key}'"
                ));
            }
        }
    }
    for req in ["issuer", "cap", "decimals"] {
        if !obj.contains_key(req) {
            return Err(format!("asset_metas.'{serial_key}' missing '{req}'"));
        }
    }
    Ok(())
}

fn check_storage_item(item: &Json) -> Result<(), String> {
    let obj = item
        .as_object()
        .ok_or_else(|| "storage entries must be objects".to_string())?;
    for (k, val) in obj {
        match k.as_str() {
            "key" | "value" => {
                if !val.is_string() {
                    return Err(format!("storage {k} must be a string"));
                }
            }
            other => return Err(format!("unknown field '{other}' in storage entry")),
        }
    }
    if !obj.contains_key("key") {
        return Err("storage entry missing 'key'".to_string());
    }
    if !obj.contains_key("value") {
        return Err("storage entry missing 'value'".to_string());
    }
    Ok(())
}

/// One `addr` entry (PLAN §value unified world layer): a readable address
/// string (non-contract = keyless anchor; contract-version = world anchor
/// AND `fitsh.toml [addr]` override for `library`/`inherit`) or an object
/// `{ "pass": .. }` (a derivable signable account).
fn check_addr_entry(name: &str, e: &Json) -> Result<(), String> {
    match e {
        Json::String(s) => {
            if !is_readable_address(s) {
                return Err(format!("addr.'{name}' '{s}' is not a readable address"));
            }
            Ok(())
        }
        Json::Object(obj) => {
            for (k, val) in obj {
                match k.as_str() {
                    "pass" => {
                        if !val.is_string() {
                            return Err(format!("addr.'{name}'.pass must be a string"));
                        }
                    }
                    other => {
                        return Err(format!("unknown field '{other}' in addr.'{name}'"));
                    }
                }
            }
            if !obj.contains_key("pass") {
                return Err(format!("addr.'{name}' must carry a 'pass' field"));
            }
            Ok(())
        }
        _ => Err(format!(
            "addr.'{name}' must be a readable address string or an object {{ \"pass\": .. }}"
        )),
    }
}

/// One `const` entry (PLAN §value, priority level 3): literal text through the
/// ONE override grammar, or the native JSON boolean/integer forms that ride
/// the same law via their text form.
fn check_const_entry(name: &str, e: &Json) -> Result<(), String> {
    match e {
        Json::String(_) | Json::Bool(_) => Ok(()),
        Json::Number(n) => {
            if n.is_u64() {
                Ok(())
            } else {
                Err(format!("const.'{name}' must be a non-negative integer"))
            }
        }
        _ => Err(format!(
            "const.'{name}' must be a literal string (bool / decimal integer / \
             readable address / 0x hex), a boolean, or an integer"
        )),
    }
}

/// The schema's key constraints, checked over a parsed instance.
fn constraint_check(v: &Json) -> Result<(), String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "root must be an object".to_string())?;
    for (k, _) in obj {
        if !matches!(
            k.as_str(),
            "height" | "author" | "balances" | "asset_metas" | "storage" | "addr" | "const"
        ) {
            return Err(format!("unknown top-level field '{k}'"));
        }
    }
    if let Some(h) = obj.get("height") {
        if !h.is_u64() {
            return Err("height must be a non-negative integer".to_string());
        }
    }
    if let Some(a) = obj.get("author") {
        if !a.is_string() {
            return Err("author must be a readable address string".to_string());
        }
    }
    if let Some(bal) = obj.get("balances") {
        let bal = bal
            .as_object()
            .ok_or_else(|| "balances must be an object".to_string())?;
        for (who, e) in bal {
            check_balance_entry(who, e)?;
        }
    }
    if let Some(metas) = obj.get("asset_metas") {
        let metas = metas
            .as_object()
            .ok_or_else(|| "asset_metas must be an object".to_string())?;
        for (serial, m) in metas {
            check_asset_meta(serial, m)?;
        }
    }
    if let Some(st) = obj.get("storage") {
        let st = st
            .as_object()
            .ok_or_else(|| "storage must be an object".to_string())?;
        for (contract, list) in st {
            let list = list
                .as_array()
                .ok_or_else(|| format!("storage.'{contract}' must be an array"))?;
            for item in list {
                check_storage_item(item).map_err(|e| format!("storage.'{contract}': {e}"))?;
            }
        }
    }
    if let Some(addr) = obj.get("addr") {
        let addr = addr
            .as_object()
            .ok_or_else(|| "addr must be an object".to_string())?;
        for (name, e) in addr {
            check_addr_entry(name, e)?;
        }
    }
    if let Some(consts) = obj.get("const") {
        let consts = consts
            .as_object()
            .ok_or_else(|| "const must be an object".to_string())?;
        for (name, e) in consts {
            check_const_entry(name, e)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Names map + canonical mirror (round-trip through the production parser).
// ---------------------------------------------------------------------------

fn is_readable_address(s: &str) -> bool {
    Address::from_readable(s, test_address_policy().context()).is_ok()
}

/// Build the lookup map the chain parser needs: every name-like key anywhere
/// in the document maps to a distinct placeholder address (the parser only
/// resolves keys; address values don't affect parsing, but distinctness
/// matters so the mirror keeps balances/storage entries separate). `caller`
/// is the CLI's predefined account name (fitshc/src/txbuild.rs
/// `CALLER_NAME`).
fn build_names_map(v: &Json) -> HashMap<String, Address> {
    let mut map = HashMap::new();
    let mut seq = 0u8;
    let mut add_name = |s: &str, map: &mut HashMap<String, Address>| {
        if !is_readable_address(s) && !map.contains_key(s) {
            // Distinct placeholder per name: a supported version byte (the
            // parser's readable-address fallback goes through
            // `Address::from_readable`, which rejects unsupported versions),
            // sequence in byte 1. These placeholders are never written to a
            // chain — they only feed the parser's key resolution.
            let mut bytes = [0u8; Address::SIZE];
            bytes[0] = 5u8;
            bytes[1] = seq.wrapping_add(1);
            seq += 1;
            map.insert(s.to_string(), Address::from(bytes));
        }
    };
    if let Some(addr) = v.get("addr").and_then(|n| n.as_object()) {
        for k in addr.keys() {
            add_name(k, &mut map);
        }
    }
    if let Some(bal) = v.get("balances").and_then(|n| n.as_object()) {
        for k in bal.keys() {
            add_name(k, &mut map);
        }
    }
    if let Some(st) = v.get("storage").and_then(|n| n.as_object()) {
        for k in st.keys() {
            add_name(k, &mut map);
        }
    }
    if let Some(metas) = v.get("asset_metas").and_then(|n| n.as_object()) {
        for m in metas.values() {
            if let Some(issuer) = m.get("issuer").and_then(|i| i.as_str()) {
                add_name(issuer, &mut map);
            }
        }
    }
    map
}

/// Canonical JSON mirror of a parsed setup — what `parse_state_json` accepts
/// back must round-trip losslessly.
fn mirror(setup: &SimStateSetup) -> Json {
    let mut balances = Map::new();
    for (addr, bal) in &setup.balances {
        let mut e = Map::new();
        if let Some(hac) = &bal.hac {
            e.insert("hac".into(), json!(hac.to_fin_string()));
        }
        if let Some(sat) = bal.sat {
            e.insert("sat".into(), json!(sat));
        }
        if !bal.diamonds.is_empty() {
            e.insert("diamonds".into(), json!(bal.diamonds));
        }
        if !bal.assets.is_empty() {
            let list: Vec<Json> = bal
                .assets
                .iter()
                .map(|(serial, amount)| json!({ "serial": serial, "amount": amount }))
                .collect();
            e.insert("assets".into(), Json::Array(list));
        }
        balances.insert(addr.to_readable(), Json::Object(e));
    }
    let mut metas = Map::new();
    for smelt in &setup.asset_metas {
        metas.insert(
            smelt.serial.uint().to_string(),
            json!({
                "issuer": smelt.issuer.to_readable(),
                "cap": smelt.supply.uint(),
                "decimals": smelt.decimal.uint(),
                "ticket": String::from_utf8_lossy(smelt.ticket.as_ref()),
                "name": String::from_utf8_lossy(smelt.name.as_ref()),
            }),
        );
    }
    let mut storage = Map::new();
    for (addr, items) in &setup.storage {
        let list: Vec<Json> = items
            .iter()
            .map(|(k, v)| json!({ "key": value_text(k), "value": value_text(v) }))
            .collect();
        storage.insert(addr.to_readable(), Json::Array(list));
    }
    json!({
        "height": setup.height,
        "author": setup.author.to_readable(),
        "balances": Json::Object(balances),
        "asset_metas": Json::Object(metas),
        "storage": Json::Object(storage),
    })
}

/// Source text of a parsed storage literal (inverse of
/// `simchain::parse_fitsh_literal` for the forms it accepts).
fn value_text(v: &vm::Value) -> String {
    use vm::Value::*;
    match v {
        U64(n) => n.to_string(),
        U128(n) => n.to_string(),
        Bytes(b) => format!("0x{}", hex::encode(b)),
        Address(a) => a.to_readable(),
        other => format!("{other:?}"),
    }
}

/// Field-by-field equality of two parsed setups (the plan's round-trip law:
///
/// are key-sorted by serde_json's default map, so the object-backed
/// sections (balances / asset_metas / storage contracts) compare as sorted
/// multisets keyed by their identity; the order-bearing array sections
/// (balance sub-fields, per-contract storage item lists) compare in order.
fn assert_setup_eq(label: &str, a: &SimStateSetup, b: &SimStateSetup) {
    assert_eq!(a.height, b.height, "{label}: height");
    assert_eq!(
        a.author.to_readable(),
        b.author.to_readable(),
        "{label}: author"
    );

    // balances — multiset over the resolved address.
    let bal_bits = |s: &SimStateSetup| -> Vec<(
        String,
        (Option<String>, Option<u64>, Vec<String>, Vec<(u64, u64)>),
    )> {
        let mut v: Vec<_> = s
            .balances
            .iter()
            .map(|(addr, bal)| {
                (
                    addr.to_readable(),
                    (
                        bal.hac.as_ref().map(|h| h.to_fin_string()),
                        bal.sat,
                        bal.diamonds.clone(),
                        bal.assets.clone(),
                    ),
                )
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(bal_bits(a), bal_bits(b), "{label}: balances");

    // asset_metas — sorted by serial.
    let meta_bits = |s: &SimStateSetup| -> Vec<(u64, (u64, u8, String, Vec<u8>, Vec<u8>))> {
        let mut v: Vec<_> = s
            .asset_metas
            .iter()
            .map(|m| {
                (
                    m.serial.uint(),
                    (
                        m.supply.uint(),
                        m.decimal.uint(),
                        m.issuer.to_readable(),
                        m.ticket.as_ref().to_vec(),
                        m.name.as_ref().to_vec(),
                    ),
                )
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(meta_bits(a), meta_bits(b), "{label}: asset_metas");

    // storage — multiset over the contract address; per-contract item lists
    // stay in order.
    let st_bits = |s: &SimStateSetup| -> Vec<(String, Vec<(vm::Value, vm::Value)>)> {
        let mut v: Vec<_> = s
            .storage
            .iter()
            .map(|(addr, items)| (addr.to_readable(), items.clone()))
            .collect();
        v.sort_by(|x, y| {
            x.0.cmp(&y.0)
                .then(format!("{:?}", x.1).cmp(&format!("{:?}", y.1)))
        });
        v
    };
    assert_eq!(st_bits(a), st_bits(b), "{label}: storage");
}

/// One sample's full validation: serde parse → schema constraints →
/// production parser parse → mirror round-trip field-by-field.
fn validate_sample(label: &str, text: &str) {
    let v: Json =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{label}: serde parse: {e}"));

    //
    let reserialized =
        serde_json::to_string(&v).unwrap_or_else(|e| panic!("{label}: serde serialize: {e}"));
    let v2: Json = serde_json::from_str(&reserialized)
        .unwrap_or_else(|e| panic!("{label}: serde reparse: {e}"));
    assert_eq!(v, v2, "{label}: serde Value round-trip");

    constraint_check(&v).unwrap_or_else(|e| panic!("{label}: schema constraints: {e}"));

    let names = build_names_map(&v);
    let setup = parse_state_json(text, &names, test_address_policy().context())
        .unwrap_or_else(|e| panic!("{label}: chain parse_state_json: {e}"));
    let m = mirror(&setup);
    let m_text =
        serde_json::to_string_pretty(&m).unwrap_or_else(|e| panic!("{label}: mirror: {e}"));
    let setup2 = parse_state_json(&m_text, &names, test_address_policy().context())
        .unwrap_or_else(|e| panic!("{label}: chain parse of mirror: {e}\n{m_text}"));
    assert_setup_eq(label, &setup, &setup2);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn embedded_samples_validate_and_roundtrip() {
    for (label, text) in EMBEDDED {
        validate_sample(label, text);
    }
}

#[test]
fn drift_guards_reject_what_the_parser_rejects() {
    // Small name table so the key-resolution layer passes and the
    // field-level rejections below are what actually fire.
    let names: HashMap<String, Address> = ["a", "C"]
        .into_iter()
        .map(|n| {
            let mut bytes = [0u8; Address::SIZE];
            bytes[0] = 5u8;
            bytes[1] = 9;
            (n.to_string(), Address::from(bytes))
        })
        .collect();
    let parse =
        |text: &str| parse_state_json(text, &names, test_address_policy().context()).map(|_| ());

    // Unknown top-level field, with line.
    let err = parse(r#"{ "nope": 1 }"#).unwrap_err();
    assert!(
        format!("{err}").contains("unknown top-level field 'nope'"),
        "{err}"
    );
    // Duplicate keys (stricter than serde_json).
    let err = parse(r#"{ "height": 1, "height": 2 }"#).unwrap_err();
    assert!(format!("{err}").contains("duplicate object key"), "{err}");
    // height must be a non-negative integer.
    let err = parse(r#"{ "height": -1 }"#).unwrap_err();
    assert!(
        format!("{err}").contains("height must be a non-negative integer"),
        "{err}"
    );
    let err = parse(r#"{ "height": 1.5 }"#).unwrap_err();
    assert!(format!("{err}").contains("height must be"), "{err}");
    // Balance entry: unknown field / bad hac / bad sat / bad asset entry.
    let err = parse(r#"{ "balances": { "a": { "nope": 1 } } }"#).unwrap_err();
    assert!(format!("{err}").contains("unknown field 'nope'"), "{err}");
    let err = parse(r#"{ "balances": { "a": { "hac": "abc" } } }"#).unwrap_err();
    assert!(format!("{err}").contains("hac 'abc' invalid"), "{err}");
    let err = parse(r#"{ "balances": { "a": { "sat": "x" } } }"#).unwrap_err();
    assert!(
        format!("{err}").contains("sat must be a non-negative integer"),
        "{err}"
    );
    let err = parse(r#"{ "balances": { "a": { "assets": [{ "serial": 1 }] } } }"#).unwrap_err();
    assert!(format!("{err}").contains("missing amount"), "{err}");
    let err =
        parse(r#"{ "balances": { "a": { "assets": [{ "serial": 1, "amount": "1000" }] } } }"#)
            .unwrap_err();
    assert!(
        format!("{err}").contains("amount must be a non-negative integer"),
        "{err}"
    );
    // asset_metas: non-canonical serials / zero serial / missing fields /
    // zero cap / decimals bound / unknown field / bad ticket.
    let err = parse(r#"{ "asset_metas": { "0128": { "issuer": "a", "cap": 1, "decimals": 1 } } }"#)
        .unwrap_err();
    assert!(
        format!("{err}").contains("canonical decimal serial"),
        "{err}"
    );
    let err = parse(r#"{ "asset_metas": { "0": { "issuer": "a", "cap": 1, "decimals": 1 } } }"#)
        .unwrap_err();
    assert!(format!("{err}").contains("serial cannot be zero"), "{err}");
    let err = parse(r#"{ "asset_metas": { "11": { "cap": 1, "decimals": 1 } } }"#).unwrap_err();
    assert!(format!("{err}").contains("missing 'issuer'"), "{err}");
    let err = parse(r#"{ "asset_metas": { "11": { "issuer": "a", "cap": 0, "decimals": 1 } } }"#)
        .unwrap_err();
    assert!(format!("{err}").contains("greater than zero"), "{err}");
    let err = parse(r#"{ "asset_metas": { "11": { "issuer": "a", "cap": 1, "decimals": 17 } } }"#)
        .unwrap_err();
    assert!(format!("{err}").contains("cannot exceed 16"), "{err}");
    let err = parse(
        r#"{ "asset_metas": { "11": { "issuer": "a", "cap": 1, "decimals": 1, "nope": 0 } } }"#,
    )
    .unwrap_err();
    assert!(format!("{err}").contains("unknown field 'nope'"), "{err}");
    let err = parse(
        r#"{ "asset_metas": { "11": { "issuer": "a", "cap": 1, "decimals": 1, "ticket": "0123456789A" } } }"#,
    )
    .unwrap_err();
    assert!(format!("{err}").contains("ticket length"), "{err}");
    // Storage: unknown field / missing key or value / bad literal.
    let err =
        parse(r#"{ "storage": { "C": [{ "key": "0x01", "value": "1", "x": 0 }] } }"#).unwrap_err();
    assert!(format!("{err}").contains("unknown field 'x'"), "{err}");
    let err = parse(r#"{ "storage": { "C": [{ "key": "0x01" }] } }"#).unwrap_err();
    assert!(format!("{err}").contains("missing 'value'"), "{err}");
    let err = parse(r#"{ "storage": { "C": [{ "key": "0xzz", "value": "1" }] } }"#).unwrap_err();
    assert!(format!("{err}").contains("invalid hex"), "{err}");
    // Unknown resolves nowhere (name missing from the map, not an address).
    let err = parse(r#"{ "balances": { "ghost": { "hac": "1:0" } } }"#).unwrap_err();
    assert!(
        format!("{err}").contains("neither a registered name nor a readable address"),
        "{err}"
    );

    // The hand-written constraint checker pins the schema side of the same
    // shapes (plus the addr/const world-layer forms the chain parser skips).
    let check = |text: &str| constraint_check(&serde_json::from_str(text).unwrap()).map(|_| ());
    // `names` is RETIRED as a top-level field: unknown everywhere, with the
    // directed rename error at parser level (both layers).
    let err = parse(r#"{ "names": { "x": { "pass": "p" } } }"#).unwrap_err();
    assert!(
        format!("{err}").contains("unknown top-level field 'names'"),
        "{err}"
    );
    assert!(format!("{err}").contains("UNIFIED into 'addr'"), "{err}");
    assert!(
        check(r#"{ "names": { "x": { "pass": "p" } } }"#).is_err(),
        "names is a retired top-level field"
    );
    // `addr` entry shapes: integer entry / object without pass / unknown
    // field next to pass / non-readable address string.
    assert!(
        check(r#"{ "addr": { "x": 5 } }"#).is_err(),
        "addr integer entry"
    );
    assert!(
        check(r#"{ "addr": { "x": {} } }"#).is_err(),
        "addr entry without pass"
    );
    assert!(
        check(r#"{ "addr": { "x": { "pass": "p", "nope": 1 } } }"#).is_err(),
        "addr unknown field"
    );
    assert!(
        check(r#"{ "addr": { "x": "not-an-address" } }"#).is_err(),
        "addr non-readable anchor"
    );
    assert!(
        check(r#"{ "addr": { "x": { "pass": "p" } } }"#).is_ok(),
        "addr pass entry"
    );
    // `const` entry shapes: object value / negative integer rejected,
    // native bool + integer + literal string accepted.
    assert!(
        check(r#"{ "const": { "x": { "a": 1 } } }"#).is_err(),
        "const object value"
    );
    assert!(
        check(r#"{ "const": { "x": -5 } }"#).is_err(),
        "const negative integer"
    );
    assert!(check(r#"{ "const": { "x": true } }"#).is_ok(), "const bool");
    assert!(
        check(r#"{ "const": { "x": 42 } }"#).is_ok(),
        "const integer"
    );
    assert!(
        check(r#"{ "const": { "x": "0xAB" } }"#).is_ok(),
        "const literal text"
    );
    assert!(check(r#"{ "height": -1 }"#).is_err(), "negative height");
    assert!(
        check(r#"{ "asset_metas": { "11": { "issuer": "a", "cap": 0, "decimals": 1 } } }"#)
            .is_err(),
        "cap zero"
    );
    assert!(
        check(r#"{ "asset_metas": { "11": { "issuer": "a", "cap": "abc", "decimals": 1 } } }"#)
            .is_err(),
        "cap text"
    );
    assert!(
        check(r#"{ "storage": { "C": [{ "key": 1, "value": "1" }] } }"#).is_err(),
        "storage key non-string"
    );
    assert!(
        check(r#"{ "balances": { "a": { "assets": [{ "serial": 1, "amount": "1.5" }] } } }"#)
            .is_err(),
        "fractional amount text"
    );
    // And the checker accepts the string forms the schema documents.
    assert!(
        check(r#"{ "balances": { "a": { "assets": [{ "serial": 1, "amount": "1000" }] } } }"#)
            .is_ok()
    );
    assert!(
        check(r#"{ "asset_metas": { "11": { "issuer": "a", "cap": "1000", "decimals": 1 } } }"#)
            .is_ok()
    );
}

/// Full corpus sweep: copy the corpus `state*.json` / `*state.json` files to
/// one directory and point `WP8A_STATE_SAMPLES_DIR` at it. Kept behind the
/// env var so the default `cargo test -p testkit` gate stays hermetic.
#[test]
fn corpus_dir_sweep_from_env() {
    let Some(dir) = std::env::var_os("WP8A_STATE_SAMPLES_DIR") else {
        eprintln!(
            "corpus_dir_sweep_from_env: WP8A_STATE_SAMPLES_DIR not set — skipped \
             (set it to a directory of state.json copies for the corpus sweep)"
        );
        return;
    };
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading {:?}: {e}", dir))
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().map(|e| e == "json").unwrap_or(false))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no state samples found in {:?}", dir);
    for path in &files {
        let text =
            std::fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
        let label = path.file_name().unwrap().to_string_lossy().into_owned();
        validate_sample(&label, &text);
    }
    eprintln!(
        "corpus_dir_sweep_from_env: {} samples validated",
        files.len()
    );
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
