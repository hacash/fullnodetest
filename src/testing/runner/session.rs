//! Session/transaction plumbing: runner construction, unique tx timestamps
//! and nonce allocation, the build/submit/call/simulate API family, raw
//! type-3 transaction parsing/mutation, and submit-response validation.
//!
//! Invariants: every built tx takes a timestamp from
//! `next_unique_tx_timestamp`, which walks backwards past already-issued
//! stamps (chain dedup rejects an identical already-mined tx; past stamps
//! stay admission-legal, only future ones are rejected); `gas_max == 0` is
//! normalized to `DEFAULT_GAS_MAX` unless a caller explicitly preserves
//! zero; extra signers are de-duplicated and, in the contract-call path,
//! backed by a `RequiredSigners` guard action; `check_submit_response`
//! fails on HTTP errors, `"err"` / `"ret":1` bodies, and ambiguous bodies
//! carrying neither `ret:0` nor `id`. `catch_compile_panic` converts
//! compiler panics into ordinary errors so one bad fixture cannot kill the
//! harness.

use super::*;

/// Disjoint, non-adjacent inclusive ranges. During a burst the whole
/// timestamp ledger normally fits in a single entry.
#[derive(Default)]
pub(super) struct IssuedTimestamps(std::collections::BTreeMap<u64, u64>);

impl IssuedTimestamps {
    fn issue(&mut self, now: u64) -> u64 {
        let ranges = &mut self.0;
        let ts = match ranges.range(..=now).next_back() {
            Some((&start, &end)) if now <= end => start.checked_sub(1).expect("no timestamps left"),
            _ => now,
        };
        // The predecessor of the containing range is always free.
        // Inserting it can join two ranges, even after a clock jump.
        let end = ts
            .checked_add(1)
            .and_then(|next| ranges.remove(&next))
            .unwrap_or(ts);
        if let Some((_, prev)) = ranges.range_mut(..ts).next_back() {
            if *prev + 1 == ts {
                *prev = end;
                return ts;
            }
        }
        ranges.insert(ts, end);
        ts
    }
}

#[test]
fn issued_ranges_preserve_backwards_search_across_clock_jumps() {
    let mut stamps = IssuedTimestamps::default();
    let mut seen = std::collections::HashSet::new();
    for now in [
        500,
        503,
        503,
        501,
        502,
        489,
        530,
        530,
        503,
        0,
        u64::MAX,
        u64::MAX,
    ] {
        let mut expected = now;
        while !seen.insert(expected) {
            expected -= 1;
        }
        assert_eq!(stamps.issue(now), expected);
    }
    let mut burst = IssuedTimestamps::default();
    for offset in 0..20_000 {
        assert_eq!(burst.issue(100_000), 100_000 - offset);
    }
    assert_eq!(burst.0.len(), 1);
}

pub(super) fn tx_json(tx: &mainnet::Transaction) -> String {
    serde_json::json!({ "hex": hex::encode(tx.encode()) }).to_string()
}

pub(super) fn panic_payload_to_string(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        return (*s).to_string();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        return s.clone();
    }
    "unknown panic payload".to_string()
}

pub(super) fn catch_compile_panic<F, T>(f: F) -> Result<T, String>
where
    F: FnOnce() -> T,
{
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    std::panic::set_hook(hook);
    res.map_err(|e| format!("Compilation panic: {}", panic_payload_to_string(e.as_ref())))
}

pub(super) fn check_submit_response(
    response: reqwest::blocking::Response,
) -> Result<String, String> {
    let status = response.status();
    let body = response
        .text()
        .map_err(|e| format!("Failed to read response: {}", e))?;
    if !status.is_success() {
        return Err(format!("Submission failed HTTP {}: {}", status, body));
    }
    if body.contains("\"err\"") || body.contains("\"ret\":1") {
        return Err(format!("Submission failed: {}", body));
    }
    if !body.contains("\"ret\":0") && !body.contains("\"id\"") {
        return Err(format!("Submission ambiguous (no ret:0 or id): {}", body));
    }
    Ok(body)
}

pub(super) fn record_submitted_tx(context: &mut TestContext, id: String) {
    context.last_tx_id = Some(id.clone());
    context.submitted_tx_ids.push(id);
}

pub(super) fn parse_raw_type3_message(
    raw: &[u8],
    what: &str,
) -> Result<mainnet::Transaction, String> {
    let (tx, used) = mainnet::Transaction::decode(raw, mainnet::params::address_policy().context())
        .map_err(|e| format!("{what} parse failed: {e}"))?;
    if used != raw.len() || tx.ty() != 3 {
        return Err(format!(
            "{what} expected a complete type-3 transaction, decoded type {} and {used}/{} bytes",
            tx.ty(),
            raw.len()
        ));
    }
    Ok(tx)
}

pub(super) fn parse_last_raw_type3(context: &TestContext) -> Result<mainnet::Transaction, String> {
    let raw_hex = context
        .last_tx_hex
        .as_ref()
        .ok_or_else(|| "No last raw transaction is available".to_string())?;
    let raw = hex::decode(raw_hex).map_err(|e| format!("last raw tx hex decode failed: {}", e))?;
    parse_raw_type3_message(&raw, "last raw tx")
}

pub(super) fn store_mutated_raw(
    context: &mut TestContext,
    raw: Vec<u8>,
    note: impl Into<String>,
) -> Result<(String, String), String> {
    let tx = parse_raw_type3_message(&raw, "mutated tx")
        .map_err(|e| format!("mutated tx parse failed: {}", e))?;
    let id = tx.id().to_hex();
    context.last_tx_hex = Some(raw.to_hex());
    Ok((id, note.into()))
}

pub(super) fn mutate_last_raw_transaction(
    context: &mut TestContext,
    mutation: &RawTxMutation,
) -> Result<(String, String), String> {
    let tx = parse_last_raw_type3(context)?;
    match mutation {
        RawTxMutation::FlipSignatureByte => {
            let mut raw = tx.encode();
            let Some(last) = raw.last_mut() else {
                return Err("last raw tx is empty".to_string());
            };
            *last ^= 0x01;
            store_mutated_raw(context, raw, "signature byte flipped")
        }
        RawTxMutation::SetFutureTimestamp { offset_secs } => {
            let future = curtimes().saturating_add(*offset_secs);
            let mut tx = Builder::from_transaction(tx);
            tx.set_timestamp(future).map_err(|e| e.to_string())?;
            let tx = tx.build();
            store_mutated_raw(
                context,
                tx.encode(),
                format!("timestamp set to future {}", future),
            )
        }
        RawTxMutation::SetGasMax { gas_max } => {
            let mut tx = Builder::from_transaction(tx);
            tx.set_gas_max(*gas_max).map_err(|e| e.to_string())?;
            let tx = tx.build();
            store_mutated_raw(context, tx.encode(), format!("gas_max set to {}", gas_max))
        }
    }
}

pub(super) fn parse_submit_id(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    v.get("id")
        .or_else(|| v.get("data").and_then(|d| d.get("id")))
        .and_then(|h| h.as_str())
        .map(str::to_string)
}

impl TestRunner {
    pub fn new(api_base: &str) -> Self {
        Self {
            api_base: api_base.to_string(),
            client: HttpClient::builder()
                .no_proxy()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_else(|_| HttpClient::new()),
            results: Vec::new(),
            stop_on_failure: false,
            legacy_height_transfers: std::env::var("FULLNODETEST_LEGACY_HEIGHT").as_deref()
                == Ok("1"),

            nonce_counter: AtomicU32::new(1),
            chain_init_checked: AtomicBool::new(false),
            cached_height: AtomicU64::new(0),
            tx_addr_nonce: AtomicU64::new(1),
            tx_timestamps_issued: Default::default(),
        }
    }

    /// Unique-per-submission tx timestamp: candidates start at `now` and walk
    /// backwards past every already-issued value. Across a run this yields
    /// strictly-unique stamps (chain tx dedup rejects an identical
    /// already-mined id; admission rejects only future stamps, so a small
    /// past skew is legal).
    pub(super) fn next_unique_tx_timestamp(&self) -> u64 {
        self.tx_timestamps_issued.lock().unwrap().issue(curtimes())
    }

    pub(super) fn next_nonce(&self) -> u32 {
        self.nonce_counter.fetch_add(1, Ordering::SeqCst)
    }

    pub(super) fn append_tx_nonce_addr(
        &self,
        trs: &mut Builder,
        mut addrlist: Vec<Address>,
    ) -> Result<(), String> {
        let nonce = self.tx_addr_nonce.fetch_add(1, Ordering::SeqCst);
        let nonce_acc = Account::create_by_password(&format!("fullnodetest-tx-nonce-{}", nonce))
            .map_err(|e| format!("invalid tx nonce account {}: {}", nonce, e))?;
        addrlist.push(Address::from(*nonce_acc.address()));
        trs.set_addrlist(
            AddrOrList::from_list(addrlist).map_err(|e| format!("addrlist nonce: {:?}", e))?,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn with_stop_on_failure(mut self, stop: bool) -> Self {
        self.stop_on_failure = stop;
        self
    }

    pub(super) fn submit_transaction(
        &self,
        password: &str,
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
    ) -> Result<SubmitTxResult, String> {
        self.submit_transaction_with_signers(password, &[], fee, gas_max, actions)
    }

    pub(super) fn submit_transaction_with_signers(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
    ) -> Result<SubmitTxResult, String> {
        self.submit_transaction_with_signers_and_mode(
            password,
            extra_signers,
            fee,
            gas_max,
            actions,
            true,
        )
    }

    pub(super) fn submit_transaction_with_mode(
        &self,
        password: &str,
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
        only_insert_txpool: bool,
    ) -> Result<SubmitTxResult, String> {
        self.submit_transaction_with_signers_and_mode(
            password,
            &[],
            fee,
            gas_max,
            actions,
            only_insert_txpool,
        )
    }

    pub(super) fn submit_transaction_with_signers_and_mode(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
        only_insert_txpool: bool,
    ) -> Result<SubmitTxResult, String> {
        let built =
            self.build_transaction_with_signers(password, extra_signers, fee, gas_max, actions)?;
        self.submit_raw_transaction_hex(&built.tx_hex, only_insert_txpool)?;
        if !only_insert_txpool {
            self.wait_for_transaction_visibility(&built.tx_id)?;
        }
        Ok(built)
    }

    pub(super) fn build_transaction_with_signers(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
    ) -> Result<SubmitTxResult, String> {
        self.build_transaction_with_signers_and_gas_mode(
            password,
            extra_signers,
            fee,
            gas_max,
            actions,
            false,
        )
    }

    pub(super) fn build_transaction_with_signers_and_gas_mode(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        actions: &[ActionData],
        preserve_zero_gas: bool,
    ) -> Result<SubmitTxResult, String> {
        if actions.is_empty() {
            return Err("SubmitTransaction requires at least one action".to_string());
        }

        let acc = Account::create_by_password(password)
            .map_err(|e| format!("invalid tx password '{}': {}", password, e))?;
        let addr = Address::from(*acc.address());
        let fee = Amount::from(if fee.is_empty() { "1:248" } else { fee })
            .map_err(|e| format!("invalid tx fee '{}': {}", fee, e))?;
        let mut trs = Builder::standard_by(3, addr, fee.clone(), self.next_unique_tx_timestamp())
            .expect("type-3 transaction");
        let normalized_gas = if gas_max == 0 && !preserve_zero_gas {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.set_gas_max(normalized_gas)
            .expect("standard transaction");
        for action in actions {
            let act = self.build_action_from_data(action, &fee)?;
            trs.push_action(act)
                .map_err(|e| format!("Failed to add action '{}': {:?}", action.name, e))?;
        }

        let mut addrlist = vec![addr];
        if !extra_signers.is_empty() {
            for extra_password in extra_signers {
                let extra_acc = Account::create_by_password(extra_password).map_err(|e| {
                    format!("invalid extra signer password '{}': {}", extra_password, e)
                })?;
                let extra_addr = Address::from(*extra_acc.address());
                if !addrlist.contains(&extra_addr) {
                    addrlist.push(extra_addr);
                }
            }
        }
        self.append_tx_nonce_addr(&mut trs, addrlist)?;

        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .map_err(|e| format!("Signing failed: {:?}", e))?;
        let mut signed_addrs = HashSet::from([Address::from(*acc.address()).to_readable()]);
        for extra_password in extra_signers {
            let extra_acc = Account::create_by_password(extra_password).map_err(|e| {
                format!("invalid extra signer password '{}': {}", extra_password, e)
            })?;
            let extra_addr = Address::from(*extra_acc.address()).to_readable();
            if !signed_addrs.insert(extra_addr) {
                continue;
            }
            trs.fill_sign_account(&extra_acc, &mainnet::params::address_policy())
                .map_err(|e| {
                    format!(
                        "Signing failed for extra signer '{}': {:?}",
                        extra_password, e
                    )
                })?;
        }

        let trs = trs.build();

        let tx_json = tx_json(&trs);
        let tx_hex = hex::encode(trs.encode());
        let tx_id = trs.id().to_hex();

        Ok(SubmitTxResult {
            tx_json,
            tx_hex,
            tx_id,
        })
    }

    pub(super) fn call_contract_with_addrlist(
        &self,
        password: &str,
        fee: &str,
        gas_max: u8,
        bytecode: &[u8],
        lib_addrs: Option<Vec<Address>>,
    ) -> Result<(SubmitTxResult, Option<VmGasStats>), String> {
        self.call_contract_with_addrlist_and_signers(
            password,
            &[],
            fee,
            gas_max,
            bytecode,
            lib_addrs,
        )
    }

    pub(super) fn call_contract_with_addrlist_and_signers(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        bytecode: &[u8],
        lib_addrs: Option<Vec<Address>>,
    ) -> Result<(SubmitTxResult, Option<VmGasStats>), String> {
        self.call_contract_with_tx_extras(
            password,
            extra_signers,
            fee,
            gas_max,
            bytecode,
            lib_addrs,
            &[],
        )
    }

    pub(super) fn call_contract_with_tx_extras(
        &self,
        password: &str,
        extra_signers: &[String],
        fee: &str,
        gas_max: u8,
        bytecode: &[u8],
        lib_addrs: Option<Vec<Address>>,
        extra_actions: &[ActionData],
    ) -> Result<(SubmitTxResult, Option<VmGasStats>), String> {
        let acc = Account::create_by_password(password).unwrap();
        let main_addr = Address::from(*acc.address());
        let fee = Amount::from(if fee.is_empty() { "1:248" } else { fee }).unwrap();
        let mut trs =
            Builder::standard_by(3, main_addr, fee.clone(), self.next_unique_tx_timestamp())
                .expect("type-3 transaction");

        if let Some(addrs) = lib_addrs {
            let addrlist = std::iter::once(main_addr).chain(addrs).collect::<Vec<_>>();
            trs.set_addrlist(
                AddrOrList::from_list(addrlist)
                    .map_err(|e| format!("addrlist from_list: {:?}", e))?,
            )
            .map_err(|e| e.to_string())?;
        }

        let call_action = crate::wire::main_call(bytecode.to_vec())
            .map_err(|e| format!("Failed to create ContractMainCall: {:?}", e))?;

        trs.push_action(typed(call_action))
            .map_err(|e| format!("Failed to add Action: {:?}", e))?;
        for extra in extra_actions {
            let action = self.build_action_from_data(extra, &fee)?;
            trs.push_action(action)
                .map_err(|e| format!("Failed to add '{}' action: {:?}", extra.name, e))?;
        }

        let normalized_gas = if gas_max == 0 {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.set_gas_max(normalized_gas)
            .expect("standard transaction");

        let mut extra_accs = Vec::new();
        let mut signed_addrs = HashSet::from([main_addr.to_readable()]);
        for extra_password in extra_signers {
            let extra_acc = Account::create_by_password(extra_password).map_err(|e| {
                format!("invalid extra signer password '{}': {}", extra_password, e)
            })?;
            let extra_addr = Address::from(*extra_acc.address());
            if !signed_addrs.insert(extra_addr.to_readable()) {
                continue;
            }
            extra_accs.push(extra_acc);
        }
        if !extra_accs.is_empty() {
            let signers = extra_accs
                .iter()
                .map(|acc| AddrOrPtr::Addr(Address::from(*acc.address())))
                .collect::<Vec<_>>();
            let guard = paction::RequiredSigners::create_by(signers)
                .map_err(|e| format!("Failed to build RequiredSigners guard: {:?}", e))?;
            trs.push_action(typed(guard))
                .map_err(|e| format!("Failed to add RequiredSigners guard: {:?}", e))?;
        }

        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .map_err(|e| format!("Signing failed: {:?}", e))?;
        for extra_acc in &extra_accs {
            trs.fill_sign_account(extra_acc, &mainnet::params::address_policy())
                .map_err(|e| {
                    format!(
                        "Signing failed for extra signer {}: {:?}",
                        Address::from(*extra_acc.address()).to_readable(),
                        e
                    )
                })?;
        }

        let trs = trs.build();

        let tx_json = tx_json(&trs);
        let local_tx_size = trs.size();
        let local_fee_purity = trs.fee_purity(&mainnet::params::address_policy());
        let vm_gas_used = self.estimate_vm_gas_from_tx_json(&tx_json).unwrap_or(None);
        let txdata = trs.encode();
        let tx_hex = hex::encode(txdata.clone());
        let tx_id = trs.id().to_hex();
        let url = format!(
            "{}submit/transaction?encoding=raw&only_insert_txpool=true",
            self.api_base
        );
        let response = self
            .client
            .post(&url)
            .body(txdata)
            .send()
            .map_err(|e| format!("HTTP request failed: {}", e))?;
        check_submit_response(response).map_err(|e| {
            format!(
                "{} (local tx_size={}, local_fee_purity={})",
                e, local_tx_size, local_fee_purity
            )
        })?;

        Ok((
            SubmitTxResult {
                tx_json,
                tx_hex,
                tx_id,
            },
            vm_gas_used,
        ))
    }

    pub(super) fn call_contract(
        &self,
        password: &str,
        fee: &str,
        gas_max: u8,
        bytecode: &[u8],
    ) -> Result<(SubmitTxResult, Option<VmGasStats>), String> {
        self.call_contract_with_addrlist(password, fee, gas_max, bytecode, None)
    }

    pub(super) fn submit_raw_transaction_hex(
        &self,
        raw_hex: &str,
        only_insert_txpool: bool,
    ) -> Result<String, String> {
        let url = format!(
            "{}submit/transaction?encoding=hex{}",
            self.api_base,
            if only_insert_txpool {
                "&only_insert_txpool=true"
            } else {
                ""
            }
        );
        let response = self
            .client
            .post(&url)
            .body(raw_hex.to_string())
            .send()
            .map_err(|e| format!("raw submit HTTP request failed: {}", e))?;
        let body = check_submit_response(response)?;
        let id = parse_submit_id(&body)
            .ok_or_else(|| format!("submit response missing id: {}", body))?;
        if !only_insert_txpool {
            self.wait_for_transaction_visibility(&id)?;
        }
        Ok(id)
    }

    pub(super) fn wait_for_transaction_visibility(&self, tx_id: &str) -> Result<(), String> {
        const MAX_ATTEMPTS: u32 = 40;
        const DELAY: Duration = Duration::from_millis(50);

        let url = format!(
            "{}transaction?id={}",
            self.api_base,
            urlencoding::encode(tx_id)
        );
        let mut last_err = String::new();
        for _ in 0..MAX_ATTEMPTS {
            match self.client.get(&url).send() {
                Ok(resp) => match resp.text() {
                    Ok(body) => match serde_json::from_str::<serde_json::Value>(&body) {
                        Ok(v) if v["ret"].as_i64().unwrap_or(-1) == 0 => return Ok(()),
                        Ok(v) => last_err = v.to_string(),
                        Err(e) => last_err = format!("parse error: {} body={}", e, body),
                    },
                    Err(e) => last_err = format!("read response failed: {}", e),
                },
                Err(e) => last_err = format!("HTTP request failed: {}", e),
            }
            std::thread::sleep(DELAY);
        }

        Err(format!(
            "transaction {} was not visible via query/transaction before timeout (last={})",
            tx_id, last_err
        ))
    }

    pub(super) fn estimate_vm_gas_from_tx_json(
        &self,
        tx_json: &str,
    ) -> Result<Option<VmGasStats>, String> {
        let url = format!("{}contract/simulate", self.api_base);
        let response = self
            .client
            .post(&url)
            .header("content-type", "application/json")
            .body(tx_json.to_owned())
            .send()
            .map_err(|e| format!("estimate_gas HTTP request failed: {}", e))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|e| format!("estimate_gas read response failed: {}", e))?;
        if !status.is_success() {
            return Err(format!("estimate_gas HTTP {}: {}", status, body));
        }
        parse_simulation_response(&body).map(|(_, gas)| gas)
    }

    pub(super) fn simulate_contract_with_addrlist(
        &self,
        password: &str,
        fee: &str,
        gas_max: u8,
        bytecode: &[u8],
        lib_addrs: Option<Vec<Address>>,
    ) -> Result<(String, Option<VmGasStats>), String> {
        let acc = Account::create_by_password(password).unwrap();
        let main_addr = Address::from(*acc.address());
        let fee = Amount::from(if fee.is_empty() { "1:248" } else { fee }).unwrap();
        let mut trs =
            Builder::standard_by(3, main_addr, fee.clone(), self.next_unique_tx_timestamp())
                .expect("type-3 transaction");

        if let Some(addrs) = lib_addrs {
            let addrlist = std::iter::once(main_addr).chain(addrs).collect::<Vec<_>>();
            trs.set_addrlist(
                AddrOrList::from_list(addrlist)
                    .map_err(|e| format!("addrlist from_list: {:?}", e))?,
            )
            .map_err(|e| e.to_string())?;
        }

        let call_action = crate::wire::main_call(bytecode.to_vec())
            .map_err(|e| format!("Failed to create ContractMainCall: {:?}", e))?;
        trs.push_action(typed(call_action))
            .map_err(|e| format!("Failed to add Action: {:?}", e))?;
        let normalized_gas = if gas_max == 0 {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.set_gas_max(normalized_gas)
            .expect("standard transaction");
        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .map_err(|e| format!("Signing failed: {:?}", e))?;

        let trs = trs.build();

        let tx_json = tx_json(&trs);
        let url = format!(
            "{}contract/simulate?gas_max={}",
            self.api_base, normalized_gas
        );
        let response = self
            .client
            .post(&url)
            .header("content-type", "application/json")
            .body(tx_json)
            .send()
            .map_err(|e| format!("simulation HTTP request failed: {}", e))?;
        let body = response
            .text()
            .map_err(|e| format!("simulation read response failed: {}", e))?;
        parse_simulation_response(&body)
    }
}

#[cfg(test)]
mod raw_roundtrip_tests {
    use super::*;

    #[test]
    fn built_type3_roundtrip_parses() {
        let acc = Account::create_by_password("123456").unwrap();
        let addr = Address::from(*acc.address());
        let mut trs = Builder::standard_by(3, addr, Amount::from("1:248").unwrap(), curtimes())
            .expect("type-3 transaction");
        trs.set_gas_max(64u8).expect("standard transaction");
        let act = protocol::action::HacToTrs::create_by(addr, Amount::from("1:0").unwrap());
        trs.push_action(typed(act)).unwrap();
        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .unwrap();
        let raw = trs.build().encode();
        match parse_raw_type3_message(&raw, "last raw tx") {
            Ok(parsed) => {
                assert_eq!(parsed.ty(), 3);
                assert_eq!(parsed.gas_max_byte().unwrap(), 64);
                println!("roundtrip ok (len {})", raw.len());
            }
            Err(e) => panic!("roundtrip failed: {}", e),
        }
    }
}
