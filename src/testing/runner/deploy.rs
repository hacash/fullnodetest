//! Contract deployment and update submission paths: plain deploy, deploy
//! with an atomic in-tx `AssetCreate`, and contract update.
//!
//! Invariants: the deploy nonce comes from the plan made in `execute_test`
//! (`ContractSource.nonce`, or `next_nonce()` when unset) and fixes the
//! contract address via `ContractAddress::calculate(deployer, nonce)`;
//! `protocol_cost` is the max of the configured cost and the auto-estimated
//! one (see `gas.rs`), so a fixture can never undershoot the chain's
//! minimum protocol fee. `update_contract` replaces every code-carrying
//! section (abstcalls, userfuncs, calcfuncs) — not just userfuncs — because
//! abstract-hook-only edits must land on chain too; its compilation is
//! wrapped in `catch_compile_panic` (session.rs) so a compiler panic
//! becomes an ordinary step failure instead of killing the harness.

use super::protocol;
use super::*;

impl TestRunner {
    pub(super) fn deploy_contract(
        &self,
        contract: &ContractSource,
        gas_max: u8,
    ) -> Result<DeployContractResult, String> {
        let compile_result = Self::compile_contract_source(
            &normalize_fitsh_source(&contract.fitsh_code),
            &contract.rv64im_bindings,
            &contract.link_addrs,
        )
        .map_err(|e| format!("Compilation error: {e}"))?;

        let (contract_obj, _source_maps, _name) = compile_result;

        let acc = Account::create_by_password(MAIN_ACCOUNT_PASSWORD).unwrap();
        let addr = Address::from(*acc.address());
        let configured_protocol_cost =
            Amount::from(&contract.protocol_cost).unwrap_or_else(|_| Amount::zero());
        let fee = Amount::from("1:248").unwrap();

        let nonce = if contract.nonce == 0 {
            self.next_nonce()
        } else {
            contract.nonce
        };
        let nonce_u4 = Uint4::from(nonce);

        let contract_sto = contract_obj.into_sto();
        let contract_bytes = contract_sto.encode();
        let contract_hex = hex::encode(&contract_bytes);
        let contract_size = contract_bytes.len() as u64;
        let construct_argv = BytesW2::from(contract.construct_argv.clone())
            .map_err(|e| format!("construct_argv error: {}", e))?;
        let estimated_protocol_cost =
            estimate_contract_protocol_cost_auto(&fee, nonce_u4, &construct_argv, &contract_sto);
        let protocol_cost = max_amount_by_238(&configured_protocol_cost, &estimated_protocol_cost);

        let contract_addr =
            vm::ContractAddress::calculate(&addr, &nonce_u4, &mainnet::params::address_policy())
                .unwrap();
        let submit_deploy =
            |with_vm_bootstrap_ast: bool, gas: u8| -> Result<SubmitTxResult, String> {
                let mut deploy_action = crate::wire::deploy_action();
                deploy_action.nonce = nonce_u4;
                deploy_action.contract = contract_sto.clone();
                deploy_action.construct_argv = construct_argv.clone();
                deploy_action.protocol_cost = protocol_cost.clone().into();

                let mut trs =
                    Builder::standard_by(3, addr, fee.clone(), self.next_unique_tx_timestamp())
                        .expect("type-3 transaction");
                trs.push_action(typed(deploy_action))
                    .map_err(|e| format!("Failed to add Action: {:?}", e))?;
                if with_vm_bootstrap_ast {
                    trs.push_action(typed(protocol::action::AstSelect::nop()))
                        .map_err(|e| format!("Failed to add VM bootstrap AST Action: {:?}", e))?;
                }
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

        let submitted = submit_deploy(false, gas_max)?;

        Ok(DeployContractResult {
            contract_address: contract_addr.to_readable(),
            tx_json: submitted.tx_json,
            tx_hex: submitted.tx_hex,
            tx_id: submitted.tx_id,
            contract_hex,
            contract_size,
        })
    }

    pub(super) fn update_contract(
        &self,
        password: &str,
        contract: &ContractSource,
        contract_address: &str,
        new_revision: u16,
        gas_max: u8,
    ) -> Result<UpdateContractResult, String> {
        let compile_result = catch_compile_panic(|| {
            Self::compile_contract_source(
                &contract.fitsh_code,
                &contract.rv64im_bindings,
                &contract.link_addrs,
            )
        })?
        .map_err(|e| format!("Compilation error: {e}"))?;

        let (contract_obj, _source_maps, _name) = compile_result;
        let contract_sto = contract_obj.clone().into_sto();
        let contract_bytes = contract_sto.encode();
        let contract_hex = hex::encode(&contract_bytes);
        let contract_size = contract_bytes.len() as u64;
        let contract_edit = {
            let mut edit = vm::contract::ContractEdit::default();
            edit.new_revision = field::Uint2::from(new_revision);

            // Replace every code-carrying section, not just userfuncs — the
            // V2 sources of several update tests only change an abstract hook
            // body (e.g. PayableHAC), which must land on chain too.
            edit.abstcalls = contract_sto.abstcalls.clone();
            edit.userfuncs = contract_sto.userfuncs.clone();
            edit.calcfuncs = contract_sto.calcfuncs.clone();
            edit
        };

        let acc = Account::create_by_password(password).unwrap();
        let addr = Address::from(*acc.address());
        let target_addr = Address::from_readable(
            contract_address,
            mainnet::params::address_policy().context(),
        )
        .map_err(|e| format!("invalid contract address '{}': {}", contract_address, e))?;
        let fee = Amount::from("16:248").unwrap();

        let mut update_action = crate::wire::update_action();
        update_action.address = target_addr;
        update_action.edit = contract_edit;
        update_action.protocol_cost = Amount::from("200:251").unwrap().into();

        let mut trs = Builder::standard_by(3, addr, fee, self.next_unique_tx_timestamp())
            .expect("type-3 transaction");
        trs.push_action(typed(update_action))
            .map_err(|e| format!("Failed to add ContractUpdate action: {:?}", e))?;
        trs.set_gas_max(gas_max).expect("standard transaction");
        self.append_tx_nonce_addr(&mut trs, vec![addr])?;
        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .map_err(|e| format!("Signing failed: {:?}", e))?;

        let trs = trs.build();

        let tx_json = tx_json(&trs);
        let tx_hex = hex::encode(trs.encode());
        let tx_id = trs.id().to_hex();
        let txdata = trs.encode();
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

        Ok(UpdateContractResult {
            tx_json,
            tx_hex,
            tx_id,
            contract_hex,
            contract_size,
        })
    }

    pub(super) fn deploy_contract_with_asset(
        &self,
        contract: &ContractSource,
        serial: u64,
        supply: u64,
        decimal: u8,
        ticket: &str,
        name: &str,
        asset_protocol_cost: &str,
        fee_text: &str,
        gas_max: u8,
    ) -> Result<DeployContractResult, String> {
        let compile_result = Self::compile_contract_source(
            &normalize_fitsh_source(&contract.fitsh_code),
            &contract.rv64im_bindings,
            &contract.link_addrs,
        )
        .map_err(|e| format!("Compilation error: {e}"))?;
        let (contract_obj, _source_maps, _name) = compile_result;
        let acc = Account::create_by_password(MAIN_ACCOUNT_PASSWORD)
            .map_err(|e| format!("invalid deploy account: {:?}", e))?;
        let deployer = Address::from(*acc.address());
        let fee = Amount::from(if fee_text.is_empty() {
            "1:248"
        } else {
            fee_text
        })
        .map_err(|e| format!("invalid transaction fee '{}': {}", fee_text, e))?;
        let nonce = if contract.nonce == 0 {
            self.next_nonce()
        } else {
            contract.nonce
        };
        let nonce_u4 = Uint4::from(nonce);
        let contract_addr = vm::ContractAddress::calculate(
            &deployer,
            &nonce_u4,
            &mainnet::params::address_policy(),
        )
        .unwrap();
        let contract_sto = contract_obj.into_sto();
        let contract_bytes = contract_sto.encode();
        let contract_hex = hex::encode(&contract_bytes);
        let contract_size = contract_bytes.len() as u64;
        let construct_argv = BytesW2::from(contract.construct_argv.clone())
            .map_err(|e| format!("construct_argv error: {}", e))?;
        let configured_protocol_cost =
            Amount::from(&contract.protocol_cost).unwrap_or_else(|_| Amount::zero());
        let estimated_protocol_cost =
            estimate_contract_protocol_cost_auto(&fee, nonce_u4, &construct_argv, &contract_sto);
        let deploy_protocol_cost =
            max_amount_by_238(&configured_protocol_cost, &estimated_protocol_cost);

        let asset_protocol_cost = Amount::from(asset_protocol_cost)
            .map_err(|e| format!("invalid AssetCreate protocol cost: {}", e))?;
        let ticket = BytesW1::from(ticket.as_bytes().to_vec())
            .map_err(|e| format!("invalid AssetCreate ticket: {}", e))?;
        let name = BytesW1::from(name.as_bytes().to_vec())
            .map_err(|e| format!("invalid AssetCreate name: {}", e))?;
        let metadata = AssetSmelt {
            serial: Fold64::from(serial).map_err(|e| format!("AssetCreate.serial: {}", e))?,
            supply: Fold64::from(supply).map_err(|e| format!("AssetCreate.supply: {}", e))?,
            decimal: Uint1::from(decimal),
            issuer: *contract_addr,
            ticket,
            name,
        };
        let asset_create =
            ::protocol::mainnet::asset::AssetCreate::new(metadata, asset_protocol_cost);

        let mut deploy = crate::wire::deploy_action();
        deploy.nonce = nonce_u4;
        deploy.contract = contract_sto;
        deploy.construct_argv = construct_argv;
        deploy.protocol_cost = deploy_protocol_cost;

        let mut trs = Builder::standard_by(3, deployer, fee, self.next_unique_tx_timestamp())
            .expect("type-3 transaction");
        trs.push_action(typed(asset_create))
            .map_err(|e| format!("Failed to add AssetCreate action: {:?}", e))?;
        trs.push_action(typed(deploy))
            .map_err(|e| format!("Failed to add ContractDeploy action: {:?}", e))?;
        trs.set_gas_max(gas_max).expect("standard transaction");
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

        Ok(DeployContractResult {
            contract_address: contract_addr.to_readable(),
            tx_json,
            tx_hex,
            tx_id,
            contract_hex,
            contract_size,
        })
    }
}
