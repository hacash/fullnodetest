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
//! carrying neither `ret:0` nor `hash`. `catch_compile_panic` converts
//! compiler panics into ordinary errors so one bad fixture cannot kill the
//! harness.

use super::*;

pub(super) fn action_ref(action: Box<dyn Action>) -> ActionRef {
    std::sync::Arc::from(action)
}

pub(super) fn tx_json(tx: &StdTransaction) -> String {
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
    if !body.contains("\"ret\":0") && !body.contains("\"hash\"") {
        return Err(format!("Submission ambiguous (no ret:0 or hash): {}", body));
    }
    Ok(body)
}

pub(super) fn record_submitted_tx(context: &mut TestContext, hash: String) {
    context.last_tx_hash = Some(hash.clone());
    context.submitted_tx_hashes.push(hash);
}

pub(super) fn standard_test_codecs() -> Result<app::Registry, String> {
    app::standard_registry_with_params(&crate::minter::TESTNET_PARAMS)
        .map_err(|e| format!("build codecs registry failed: {}", e))
}

pub(super) fn parse_raw_type3_message(raw: &[u8], what: &str) -> Result<StdTransaction, String> {
    let registry = standard_test_codecs()?;
    let (tx, used) = ::protocol::tx_std::create_transaction_type3(&registry, raw)
        .map_err(|e| format!("{} parse failed: {}", what, e))?;
    if used != raw.len() {
        return Err(format!(
            "{} parse consumed {} of {} bytes",
            what,
            used,
            raw.len()
        ));
    }
    // Explicit trait call: `tx.as_any()` would resolve to the blanket
    // `impl<T: Any + Send + Sync> ExecutionProfile for T` on the outer Arc
    // (whose Any is the Arc itself), never reaching Transaction::as_any.
    let concrete = base::Transaction::as_any(tx.as_ref())
        .downcast_ref::<StdTransaction>()
        .ok_or_else(|| format!("{} is not a standard type-3 transaction", what))?
        .clone();
    Ok(concrete)
}

pub(super) fn parse_last_raw_type3(context: &TestContext) -> Result<StdTransaction, String> {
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
    let hash = tx.hash().to_hex();
    context.last_tx_hex = Some(raw.to_hex());
    Ok((hash, note.into()))
}

pub(super) fn mutate_last_raw_transaction(
    context: &mut TestContext,
    mutation: &RawTxMutation,
) -> Result<(String, String), String> {
    let mut tx = parse_last_raw_type3(context)?;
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
            tx.timestamp = Timestamp::from(future);
            store_mutated_raw(
                context,
                tx.encode(),
                format!("timestamp set to future {}", future),
            )
        }
        RawTxMutation::SetGasMax { gas_max } => {
            tx.gas_max = Uint1::from(*gas_max);
            store_mutated_raw(context, tx.encode(), format!("gas_max set to {}", gas_max))
        }
    }
}

pub(super) fn parse_submit_hash(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    v.get("hash")
        .or_else(|| v.get("data").and_then(|d| d.get("hash")))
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

            nonce_counter: AtomicU32::new(1),
            chain_init_checked: AtomicBool::new(false),
            cached_height: AtomicU64::new(0),
            tx_addr_nonce: AtomicU64::new(1),
            tx_timestamps_issued: std::sync::Mutex::new(std::collections::HashSet::new()),
        }
    }

    /// Unique-per-submission tx timestamp: candidates start at `now` and walk
    /// backwards past every already-issued value. Across a run this yields
    /// strictly-unique stamps (chain tx dedup rejects an identical
    /// already-mined hash; admission rejects only future stamps, so a small
    /// past skew is legal).
    pub(super) fn next_unique_tx_timestamp(&self) -> u64 {
        let mut issued = self.tx_timestamps_issued.lock().unwrap();
        let mut ts = curtimes();
        while issued.contains(&ts) {
            ts -= 1;
        }
        issued.insert(ts);
        ts
    }

    pub(super) fn next_nonce(&self) -> u32 {
        self.nonce_counter.fetch_add(1, Ordering::SeqCst)
    }

    pub(super) fn append_tx_nonce_addr(&self, trs: &mut StdTransaction) -> Result<(), String> {
        let nonce = self.tx_addr_nonce.fetch_add(1, Ordering::SeqCst);
        let nonce_acc = Account::create_by_password(&format!("fullnodetest-tx-nonce-{}", nonce))
            .map_err(|e| format!("invalid tx nonce account {}: {}", nonce, e))?;
        let mut addrlist = trs.addrlist.to_list();
        addrlist.push(Address::from(*nonce_acc.address()));
        trs.addrlist =
            AddrOrList::from_list(addrlist).map_err(|e| format!("addrlist nonce: {:?}", e))?;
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
            self.wait_for_transaction_visibility(&built.tx_hash)?;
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
        let mut trs = StdTransaction::new_by(3, addr, fee.clone(), self.next_unique_tx_timestamp());
        let normalized_gas = if gas_max == 0 && !preserve_zero_gas {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.gas_max = Uint1::from(normalized_gas);
        for action in actions {
            let act = self.build_action_from_data(action, &fee)?;
            trs.push_action(action_ref(act))
                .map_err(|e| format!("Failed to add action '{}': {:?}", action.name, e))?;
        }

        if !extra_signers.is_empty() {
            let mut addrlist = trs.addrlist.to_list();
            for extra_password in extra_signers {
                let extra_acc = Account::create_by_password(extra_password).map_err(|e| {
                    format!("invalid extra signer password '{}': {}", extra_password, e)
                })?;
                let extra_addr = Address::from(*extra_acc.address());
                if !addrlist.contains(&extra_addr) {
                    addrlist.push(extra_addr);
                }
            }
            trs.addrlist = AddrOrList::from_list(addrlist)
                .map_err(|e| format!("addrlist extra signers: {:?}", e))?;
        }
        self.append_tx_nonce_addr(&mut trs)?;

        trs.fill_sign_account(&acc)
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
            trs.fill_sign_account(&extra_acc).map_err(|e| {
                format!(
                    "Signing failed for extra signer '{}': {:?}",
                    extra_password, e
                )
            })?;
        }

        let tx_json = tx_json(&trs);
        let tx_hex = hex::encode(trs.encode());
        let tx_hash = trs.hash().to_hex();

        Ok(SubmitTxResult {
            tx_json,
            tx_hex,
            tx_hash,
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
            StdTransaction::new_by(3, main_addr, fee.clone(), self.next_unique_tx_timestamp());

        if let Some(addrs) = lib_addrs {
            let addrlist = std::iter::once(main_addr).chain(addrs).collect::<Vec<_>>();
            trs.addrlist = AddrOrList::from_list(addrlist)
                .map_err(|e| format!("addrlist from_list: {:?}", e))?;
        }

        let call_action = vm::action::ContractMainCall::from_bytecode(bytecode.to_vec())
            .map_err(|e| format!("Failed to create ContractMainCall: {:?}", e))?;

        trs.push_action(action_ref(Box::new(call_action)))
            .map_err(|e| format!("Failed to add Action: {:?}", e))?;
        for extra in extra_actions {
            let action = self.build_action_from_data(extra, &fee)?;
            trs.push_action(action_ref(action))
                .map_err(|e| format!("Failed to add '{}' action: {:?}", extra.name, e))?;
        }

        let normalized_gas = if gas_max == 0 {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.gas_max = Uint1::from(normalized_gas);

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
            trs.push_action(action_ref(Box::new(guard)))
                .map_err(|e| format!("Failed to add RequiredSigners guard: {:?}", e))?;
        }

        trs.fill_sign_account(&acc)
            .map_err(|e| format!("Signing failed: {:?}", e))?;
        for extra_acc in &extra_accs {
            trs.fill_sign_account(extra_acc).map_err(|e| {
                format!(
                    "Signing failed for extra signer {}: {:?}",
                    Address::from(*extra_acc.address()).to_readable(),
                    e
                )
            })?;
        }

        let tx_json = tx_json(&trs);
        let local_tx_size = trs.size();
        let local_fee_purity = trs.type3_fee_purity();
        let vm_gas_used = self.estimate_vm_gas_from_tx_json(&tx_json).unwrap_or(None);
        let txdata = trs.encode();
        let tx_hex = hex::encode(txdata.clone());
        let tx_hash = trs.hash().to_hex();
        let url = format!(
            "{}submit/transaction?hexbody=false&only_insert_txpool=true",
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
                tx_hash,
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
            "{}submit/transaction?hexbody=true{}",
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
        let hash = parse_submit_hash(&body)
            .ok_or_else(|| format!("submit response missing hash: {}", body))?;
        if !only_insert_txpool {
            self.wait_for_transaction_visibility(&hash)?;
        }
        Ok(hash)
    }

    pub(super) fn wait_for_transaction_visibility(&self, tx_hash: &str) -> Result<(), String> {
        const MAX_ATTEMPTS: u32 = 40;
        const DELAY: Duration = Duration::from_millis(50);

        let url = format!(
            "{}query/transaction?hash={}",
            self.api_base,
            urlencoding::encode(tx_hash)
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
            tx_hash, last_err
        ))
    }

    pub(super) fn estimate_vm_gas_from_tx_json(
        &self,
        tx_json: &str,
    ) -> Result<Option<VmGasStats>, String> {
        let url = format!("{}query/transaction/simulate", self.api_base);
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
            StdTransaction::new_by(3, main_addr, fee.clone(), self.next_unique_tx_timestamp());

        if let Some(addrs) = lib_addrs {
            let addrlist = std::iter::once(main_addr).chain(addrs).collect::<Vec<_>>();
            trs.addrlist = AddrOrList::from_list(addrlist)
                .map_err(|e| format!("addrlist from_list: {:?}", e))?;
        }

        let call_action = vm::action::ContractMainCall::from_bytecode(bytecode.to_vec())
            .map_err(|e| format!("Failed to create ContractMainCall: {:?}", e))?;
        trs.push_action(action_ref(Box::new(call_action)))
            .map_err(|e| format!("Failed to add Action: {:?}", e))?;
        let normalized_gas = if gas_max == 0 {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.gas_max = Uint1::from(normalized_gas);
        trs.fill_sign_account(&acc)
            .map_err(|e| format!("Signing failed: {:?}", e))?;

        let tx_json = tx_json(&trs);
        let url = format!(
            "{}query/transaction/simulate?gas_max={}",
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
        let mut trs = StdTransaction::new_by(3, addr, Amount::from("1:248").unwrap(), curtimes());
        trs.gas_max = Uint1::from(64u8);
        let act = protocol::action::HacToTrs::create_by(addr, Amount::from("1:0").unwrap());
        trs.push_action(action_ref(Box::new(act))).unwrap();
        trs.fill_sign_account(&acc).unwrap();
        let raw = trs.encode();
        match parse_raw_type3_message(&raw, "last raw tx") {
            Ok(parsed) => {
                assert_eq!(parsed.ty.uint(), 3);
                assert_eq!(parsed.gas_max.uint(), 64);
                println!("roundtrip ok (len {})", raw.len());
            }
            Err(e) => panic!("roundtrip failed: {}", e),
        }
    }
}
