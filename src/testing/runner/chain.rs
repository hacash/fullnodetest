//! Chain-level helpers: HACD transfer submission, the submit-speed
//! benchmark, block minting (with retry), the cached chain height and
//! one-time chain initialization.
//!
//! Invariants: `mint_block` retries `mint_block_once` twice and fails with
//! the last error; every mint/query refreshes the cached height, which
//! `current_height_cached_or_query` reads to avoid redundant round trips;
//! `ensure_chain_initialized` runs once per runner (AtomicBool) and
//! best-effort mints a first block when the chain sits at height 0. The
//! HACD transfer resubmits with a VM-bootstrap `nop` AST action when the
//! node reports "vm not initialized" / "gas has run out". Minting itself
//! goes through `crate::mining` (pool pending count + mine route).

use super::protocol;
use super::*;

pub(super) enum HeightGoal {
    Minimum(u64),
    Additional(u64),
}

impl TestRunner {
    /// Override FULLNODETEST_LEGACY_HEIGHT=1 for this runner. The default
    /// advances by consecutive reward-only blocks without test transfers.
    pub fn set_legacy_height_transfers(&mut self, enabled: bool) {
        self.legacy_height_transfers = enabled;
    }

    pub(super) fn ensure_height(
        &self,
        context: &mut TestContext,
        goal: HeightGoal,
        password: &str,
        fee: &str,
        to: &str,
    ) -> Result<(u64, u64), String> {
        use crate::mining;
        let start = self.query_latest_height()?;
        context.current_block = start;
        let target = match goal {
            HeightGoal::Minimum(minimum) => minimum.max(start),
            HeightGoal::Additional(count) => start
                .checked_add(count)
                .ok_or_else(|| format!("height overflow: {start} + {count}"))?,
        };
        if target > BlockHeight::MAX {
            return Err(format!("height overflow: {target}"));
        }
        while context.current_block < target {
            let height = context.current_block;
            let next = if self.legacy_height_transfers {
                if mining::pool_pending_count(&self.api_base)? != 0 {
                    return Err("height advance requires an empty txpool".into());
                }
                let actions = [ActionData::new(
                    1,
                    "HacToTrs",
                    serde_json::json!({ "to": to, "zhu": height + 1 }),
                )];
                let tx = self.submit_transaction(password, fee, 0, &actions)?;
                mining::mine_height_transfer(&self.api_base, height, &tx.tx_id)
            } else {
                let count = (target - height).min(mining::MAX_ADVANCE_BLOCKS);
                mining::advance_height(&self.api_base, height, count)
            };
            match next {
                Ok(committed) => {
                    context.current_block = committed;
                    self.set_cached_height(committed);
                }
                Err(e) => {
                    // Refresh after partial progress without retrying an uncertain write.
                    self.set_cached_height(0);
                    let observed = match self.query_latest_height() {
                        Ok(h) => {
                            context.current_block = h;
                            h.to_string()
                        }
                        Err(query) => format!("unknown ({query})"),
                    };
                    return Err(format!(
                        "advancing {start}..{target}, observed height {observed}: {e}"
                    ));
                }
            }
        }
        Ok((start, target))
    }

    pub(super) fn transfer_hacd(
        &self,
        password: &str,
        fee: &str,
        contract_address: &str,
        diamond_name: &str,
        _amount: u32,
    ) -> Result<SubmitTxResult, String> {
        let acc = Account::create_by_password(password).unwrap();
        let main_addr = Address::from(*acc.address());
        let fee_amount = Amount::from(if fee.is_empty() { "1:248" } else { fee }).unwrap();

        let target_addr = Address::from_readable(
            contract_address,
            mainnet::params::address_policy().context(),
        )
        .map_err(|e| format!("Invalid contract address: {}", e))?;

        let name_bytes = diamond_name.as_bytes();
        if name_bytes.len() != 6 {
            return Err(format!(
                "Diamond name must be 6 characters, got: {}",
                diamond_name
            ));
        }

        let name_upper = diamond_name.to_uppercase();
        let name_array: [u8; 6] = name_upper
            .as_bytes()
            .try_into()
            .map_err(|_| "Diamond name must be exactly 6 characters".to_string())?;
        let diamond = field::DiamondName::from(name_array);
        let submit_hacd =
            |with_vm_bootstrap_ast: bool, gas: u8| -> Result<SubmitTxResult, String> {
                let mut trs = Builder::standard_by(
                    3,
                    main_addr,
                    fee_amount.clone(),
                    self.next_unique_tx_timestamp(),
                )
                .expect("type-3 transaction");

                let hacd_action = protocol::action::DiaFromToTrs::new(
                    main_addr.into(),
                    target_addr.into(),
                    DiamondNameListMax200::one(diamond.clone())
                        .map_err(|e| format!("invalid HACD transfer diamond: {e}"))?,
                );
                trs.push_action(typed(hacd_action))
                    .map_err(|e| format!("Failed to add HACD transfer Action: {:?}", e))?;

                if with_vm_bootstrap_ast {
                    trs.push_action(typed(protocol::action::AstSelect::nop()))
                        .map_err(|e| format!("Failed to add VM bootstrap AST Action: {:?}", e))?;
                }

                let addrlist = vec![main_addr.clone(), target_addr.clone()];
                trs.set_addrlist(
                    AddrOrList::from_list(addrlist)
                        .map_err(|e| format!("addrlist from_list: {:?}", e))?,
                )
                .map_err(|e| e.to_string())?;
                trs.set_gas_max(gas).expect("standard transaction");
                trs.fill_sign_account(&acc, &mainnet::params::address_policy())
                    .map_err(|e| format!("Signing failed: {:?}", e))?;

                let trs = trs.build();

                let tx_json = tx_json(&trs);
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
                check_submit_response(response)?;
                Ok(SubmitTxResult {
                    tx_json,
                    tx_hex,
                    tx_id,
                })
            };

        match submit_hacd(false, 255) {
            Ok(submitted) => Ok(submitted),
            Err(e) => {
                if e.contains("vm not initialized for this tx") || e.contains("gas has run out") {
                    submit_hacd(true, 255)
                } else {
                    Err(e)
                }
            }
        }
    }

    pub fn benchmark_submit_speed(&self, count: u32) -> Result<(u64, u64), String> {
        let start = Instant::now();
        for _ in 0..count {
            self.submit_transaction(MAIN_ACCOUNT_PASSWORD, "", DEFAULT_GAS_MAX, &[])?;
            self.mint_block()?;
        }
        let total_ms = start.elapsed().as_millis() as u64;
        let per_tx = if count > 0 {
            total_ms / count as u64
        } else {
            0
        };
        Ok((total_ms, per_tx))
    }

    pub(super) fn mint_block(&self) -> Result<u64, String> {
        const MINT_MAX_RETRIES: u32 = 2;

        let mut last_err = String::new();
        for _ in 0..MINT_MAX_RETRIES {
            match self.mint_block_once() {
                Ok(Some(height)) => return Ok(height),
                Ok(None) => last_err = "Block minting failed: ok:false (pool empty)".to_string(),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    pub(super) fn mint_block_once(&self) -> Result<Option<u64>, String> {
        if crate::mining::pool_pending_count(&self.api_base)? == 0 {
            return Ok(None);
        }
        let minted = crate::mining::mine_block(&self.api_base)?;
        self.set_cached_height(minted.height);
        if minted.packed_txs == 0 {
            return Ok(None);
        }
        Ok(Some(minted.height))
    }

    pub(super) fn set_cached_height(&self, height: u64) {
        self.cached_height.store(height, Ordering::SeqCst);
    }

    pub(super) fn current_height_cached_or_query(&self) -> Result<u64, String> {
        let cached = self.cached_height.load(Ordering::SeqCst);
        if cached > 0 {
            return Ok(cached);
        }
        let height = self.query_latest_height()?;
        self.set_cached_height(height);
        Ok(height)
    }

    pub(super) fn query_latest_height(&self) -> Result<u64, String> {
        let url = format!("{}latest", self.api_base);
        let response = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("Failed to read response: {}", e))?;
        let value: serde_json::Value =
            serde_json::from_str(&response).map_err(|e| format!("Invalid latest response: {e}"))?;
        if value["ret"] != 0 {
            return Err(format!("Latest height query failed: {response}"));
        }
        let height = value["height"]
            .as_u64()
            .ok_or_else(|| format!("Invalid latest height: {response}"))?;
        self.set_cached_height(height);
        Ok(height)
    }

    pub(super) fn ensure_chain_initialized(&self) -> Result<(), String> {
        if self.chain_init_checked.load(Ordering::SeqCst) {
            return Ok(());
        }
        let height = self.query_latest_height()?;
        if height == 0 {
            let _ = self.mint_block_once();
            let _ = self.query_latest_height();
        }
        self.chain_init_checked.store(true, Ordering::SeqCst);

        Ok(())
    }
}
