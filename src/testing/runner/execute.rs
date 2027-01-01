//! Test execution: the run entry points (`run_all` / `run_category` /
//! `run_single` / `run_tests`), the `execute_test` state machine,
//! setup-failure reporting, txpool draining and the `execute_step`
//! interpreter that dispatches every `TestStep` variant (including
//! `execute_update_contract_step`).
//!
//! `execute_test` invariants (strict mode): an empty test fails closed;
//! all contract addresses are pre-planned from deploy nonces before the
//! first step; in a `Failure`-expecting case a failing step is only
//! accepted when an adjacent `Verify{TxFailure}` follows it (possibly
//! across MintBlock/MintBlockDrain/EnsureMinHeight/Wait steps) — an
//! unlabeled failing step fails the test; a `Verify{TxFailure}` without
//! `error_contains` is a weak label: any error text is accepted but a
//! warning is emitted so the missing error code can be filled in later;
//! only cleanup mints between a failure and its label are skipped. Each
//! label consumes a single failure. Later steps run normally. `context.last_error`
//! is cleared before every non-verify step so each Verify judges only
//! fresh state.
//! Dispatch delegates: deploys/updates to `deploy.rs`, tx build/submit to
//! `session.rs`, scenarios to `scenarios.rs`, queries to `query.rs`, gas
//! bookkeeping to `gas.rs`.

use super::*;

impl TestRunner {
    pub(super) fn plan_contracts(
        &self,
        contracts: &[ContractSource],
        context: &mut TestContext,
    ) -> HashMap<String, ContractSource> {
        let mut contracts_map: HashMap<String, ContractSource> = HashMap::new();

        let deployer = Account::create_by_password(MAIN_ACCOUNT_PASSWORD)
            .expect("main test account must be constructible");
        let deployer_addr = Address::from(*deployer.address());
        for source in contracts {
            let mut planned = source.clone();
            let nonce = if planned.nonce == 0 {
                self.next_nonce()
            } else {
                planned.nonce
            };
            planned.nonce = nonce;
            let planned_addr = vm::ContractAddress::calculate(
                &deployer_addr,
                &Uint4::from(nonce),
                &mainnet::params::address_policy(),
            )
            .unwrap();
            context.set_contract(&planned.name, &planned_addr.to_readable());
            contracts_map.insert(planned.name.clone(), planned);
        }
        contracts_map
    }

    pub fn run_all(&mut self, registry: &TestRegistry) -> Vec<TestResult> {
        let tests = registry.all_tests();
        self.run_tests(tests)
    }

    pub fn run_category(
        &mut self,
        registry: &TestRegistry,
        category: TestCategory,
    ) -> Vec<TestResult> {
        let tests = registry.by_category(category);
        self.run_tests(tests)
    }

    pub fn run_single(&mut self, test: &dyn TestCase) -> TestResult {
        self.execute_test(test)
    }

    pub fn run_tests(&mut self, tests: Vec<&dyn TestCase>) -> Vec<TestResult> {
        self.results.clear();

        for test in tests {
            let result = self.execute_test(test);
            let failed = !result.success;
            self.results.push(result);

            if failed && self.stop_on_failure {
                break;
            }
        }

        self.results.clone()
    }

    pub(super) fn execute_test(&self, test: &dyn TestCase) -> TestResult {
        let start = Instant::now();
        let metadata = test.metadata();
        let mut result = TestResult::new(metadata.clone());
        let steps = test.steps();

        if steps.is_empty() {
            result.success = false;
            result.actual_outcome = ActualOutcome::Failure {
                error_code: None,
                error_message: "Test has no executable steps".to_string(),
            };
            result.error_message = Some(
                "Test has no executable steps; empty success cases are not allowed".to_string(),
            );
            result.execution_time_ms = start.elapsed().as_millis() as u64;
            return result;
        }

        if let Err(error) = self.ensure_chain_initialized() {
            return self.setup_failure_result(result, start, "Chain initialization", error);
        }

        if let Err(error) = self.drain_txpool_before_test() {
            return self.setup_failure_result(result, start, "Transaction-pool drain", error);
        }
        let mut context = TestContext::new();
        if steps.iter().any(|step| {
            matches!(
                step,
                TestStep::Verify {
                    assertion: Assertion::SubmittedTxNotMined { .. },
                    ..
                }
            )
        }) {
            context.exclusion_start = match self.query_latest_height() {
                Ok(height) => Some(height),
                Err(error) => {
                    return self.setup_failure_result(
                        result,
                        start,
                        "Begin competing-spend check",
                        error,
                    );
                }
            };
        }
        // Collect IDs while their block bodies still exist in the rolling history.
        // Pool acceptance alone is insufficient, including for setup transactions.
        let mut unconfirmed = HashSet::new();

        // Expected-failure state machine: observed_* records that some step
        // failed as intended, verified_* that a later Verify{TxFailure}
        // confirmed it — both are required for a Failure case to pass.
        let mut observed_expected_failure = false;
        let mut verified_expected_failure = None;
        let mut expected_failure_error: Option<String> = None;

        let contracts_map = self.plan_contracts(&test.contracts(), &mut context);

        for (idx, step) in steps.iter().enumerate() {
            let submitted_before = context.submitted_tx_ids.len();
            if metadata.expected == ExpectedOutcome::Failure
                && matches!(
                    step,
                    TestStep::Verify {
                        assertion: Assertion::TxFailure { .. },
                        ..
                    }
                )
            {
                // One failing operation can satisfy exactly one TxFailure. A
                // later successful operation must not inherit a previous error.
                context.last_error = expected_failure_error.take();
            }
            let step_result = if expected_failure_error.is_some()
                && matches!(
                    step,
                    TestStep::MintBlock { .. } | TestStep::MintBlockDrain { .. }
                ) {
                let mut skipped =
                    StepResult::new(idx, "MintBlock", "Skipped after expected failure");
                skipped.success = true;
                skipped.output =
                    "Skipped cleanup mint; preserving target failure for TxFailure assertion"
                        .to_string();
                skipped
            } else {
                self.execute_step(idx, step, &mut context, &contracts_map)
            };

            if let Some(height) = step_result.block_height
                && !result.block_heights.contains(&height)
            {
                result.block_heights.push(height);
            }

            unconfirmed.extend(context.submitted_tx_ids[submitted_before..].iter().cloned());
            if step_result.success {
                if let TestStep::Verify {
                    assertion: Assertion::SubmittedTxNotMined { offset_from_end },
                    ..
                } = step
                {
                    // A competing spend may be intentionally excluded. Only a
                    // successful explicit assertion exempts that particular ID.
                    if let Ok(id) = self.submitted_id_from_end(&context, *offset_from_end) {
                        unconfirmed.remove(id);
                    }
                }
                if let Some(height) = step_result.block_height
                    && !unconfirmed.is_empty()
                {
                    match self.query_debug_block_tx_ids(height) {
                        Ok(ids) => {
                            for id in ids {
                                unconfirmed.remove(&id);
                            }
                        }
                        Err(error) => {
                            return self.setup_failure_result(
                                result,
                                start,
                                "Confirm block transaction IDs",
                                error,
                            );
                        }
                    }
                }
            }
            let step_success = step_result.success;
            result.steps.push(step_result);

            if step_success
                && observed_expected_failure
                && matches!(
                    step,
                    TestStep::Verify {
                        assertion: Assertion::TxFailure { .. },
                        ..
                    }
                )
            {
                // Weak label (no error_contains): accepted for now, but
                // flagged so the real error code can be filled in later.
                if let TestStep::Verify {
                    description,
                    assertion:
                        Assertion::TxFailure {
                            error_contains: None,
                        },
                } = step
                {
                    eprintln!(
                        "[AutoTest][WARN] {} - weak TxFailure label (no error_contains) at step {}: {}",
                        metadata.id, idx, description
                    );
                }
                verified_expected_failure = context.last_error.clone();
            }

            if !step_success {
                if metadata.expected == ExpectedOutcome::Failure {
                    if matches!(step, TestStep::Verify { .. }) {
                        result.success = false;
                        result.actual_outcome = ActualOutcome::Failure {
                            error_code: None,
                            error_message: context.last_error.clone().unwrap_or_default(),
                        };
                        result.error_message = Some(context.last_error.clone().unwrap_or_default());
                        break;
                    }

                    let target_operation = match step {
                        TestStep::MintBlock { .. }
                        | TestStep::MintBlockDrain { .. }
                        | TestStep::EnsureMinHeight { .. }
                        | TestStep::EnsureHeightAdvance { .. }
                        | TestStep::Wait { .. }
                        | TestStep::Verify { .. } => false,

                        _ => is_expected_failure_target(&steps, idx),
                    };
                    if !target_operation {
                        // Strict mode: an unlabeled failing step is a test
                        // failure. Every expected failure must be confirmed
                        // by an adjacent Verify{TxFailure} (possibly across
                        // Mint/Wait steps); the legacy "any failing step
                        // concludes the test" leniency is gone.
                        let error = context.last_error.clone().unwrap_or_default();
                        result.success = false;
                        result.actual_outcome = ActualOutcome::Failure {
                            error_code: None,
                            error_message: error.clone(),
                        };
                        result.error_message = Some(format!(
                            "Unlabeled failing step (no adjacent Verify{{TxFailure}}): {}",
                            error
                        ));
                        break;
                    }
                    observed_expected_failure = true;
                    expected_failure_error = Some(context.last_error.clone().unwrap_or_default());
                } else {
                    result.success = false;
                    result.actual_outcome = ActualOutcome::Failure {
                        error_code: None,
                        error_message: context.last_error.clone().unwrap_or_default(),
                    };
                    result.error_message = Some(context.last_error.clone().unwrap_or_default());
                    break;
                }
            }
        }

        match metadata.expected {
            ExpectedOutcome::Success if result.steps.iter().all(|s| s.success) => {
                result.success = true;
                result.actual_outcome = ActualOutcome::Success {
                    return_value: context.last_return.clone(),
                };
            }
            ExpectedOutcome::Failure
                if observed_expected_failure
                    && verified_expected_failure.is_some()
                    && expected_failure_error.is_none()
                    && result.error_message.is_none()
                    && result.steps.len() == steps.len() =>
            {
                result.success = true;
                result.actual_outcome = ActualOutcome::Failure {
                    error_code: None,
                    error_message: verified_expected_failure.unwrap_or_default(),
                };
            }
            ExpectedOutcome::Failure => {
                if result.error_message.is_some() {
                    result.execution_time_ms = start.elapsed().as_millis() as u64;
                    return result;
                }
                result.success = false;
                result.actual_outcome = if observed_expected_failure {
                    ActualOutcome::Failure {
                        error_code: None,
                        error_message: context.last_error.clone().unwrap_or_default(),
                    }
                } else {
                    ActualOutcome::Success {
                        return_value: context.last_return.clone(),
                    }
                };
                result.error_message = Some(if observed_expected_failure {
                    "Expected failure was not verified by a succeeding TxFailure assertion"
                        .to_string()
                } else {
                    "Expected failure but every executable step succeeded".to_string()
                });
            }
            _ => {}
        }

        result.tx_ids = context.submitted_tx_ids;
        result.contract_addresses = context.contracts;
        if result.success && !unconfirmed.is_empty() {
            // Some older cases stop at TxSuccess and previously relied on the
            // next case's pre-drain. Finish them within their own lifetime.
            if let Err(error) = self.confirm_remaining(&mut unconfirmed, &mut result) {
                return self.setup_failure_result(
                    result,
                    start,
                    "Confirm submitted transactions",
                    error,
                );
            }
        }
        result.execution_time_ms = start.elapsed().as_millis() as u64;

        result
    }

    fn confirm_remaining(
        &self,
        unconfirmed: &mut HashSet<String>,
        result: &mut TestResult,
    ) -> Result<(), String> {
        // A drain or a multi-transaction scenario may have minted more than one block.
        for id in unconfirmed.clone() {
            if let Some(receipt) = self.query_debug_transaction_receipt_optional(&id)?
                && !receipt.pending
                && receipt.status == "mined"
                && let Some(height) = receipt.block_height
                && self.query_debug_block_tx_ids(height)?.contains(&id)
            {
                unconfirmed.remove(&id);
            }
        }
        for _ in 0..64 {
            if unconfirmed.is_empty() {
                return Ok(());
            }
            let Some(height) = self.mint_block_once()? else {
                break;
            };
            result.block_heights.push(height);
            for id in self.query_debug_block_tx_ids(height)? {
                unconfirmed.remove(&id);
            }
        }
        if unconfirmed.is_empty() {
            return Ok(());
        }
        Err(format!(
            "Submitted IDs absent from mined blocks: {unconfirmed:?}"
        ))
    }

    pub(super) fn setup_failure_result(
        &self,
        mut result: TestResult,
        start: Instant,
        operation: &str,
        error: String,
    ) -> TestResult {
        result.success = false;
        let mut step = StepResult::new(usize::MAX, "Setup", operation);
        step.output = format!("{} failed: {}", operation, error);
        step.execution_time_ms = start.elapsed().as_millis() as u64;
        result.steps.push(step);
        result.actual_outcome = ActualOutcome::Failure {
            error_code: None,
            error_message: error.clone(),
        };
        result.error_message = Some(error);
        result.execution_time_ms = start.elapsed().as_millis() as u64;
        result
    }

    pub(super) fn drain_txpool_before_test(&self) -> Result<(), String> {
        const MAX_DRAIN_ROUNDS: u32 = 64;
        for _ in 0..MAX_DRAIN_ROUNDS {
            match self.mint_block_once() {
                Ok(Some(height)) => {
                    self.set_cached_height(height);
                }
                Ok(None) => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub(super) fn execute_step(
        &self,
        idx: usize,
        step: &TestStep,
        context: &mut TestContext,
        contracts: &HashMap<String, ContractSource>,
    ) -> StepResult {
        let start = Instant::now();

        if !matches!(
            step,
            TestStep::Verify { .. } | TestStep::ExpectStepFailure { .. }
        ) {
            context.last_error = None;
        }

        match step {
            TestStep::UpdateContract {
                description,
                contract_key,
                new_contract_name,
                gas_max,
            } => self.execute_update_contract_step(
                idx,
                "UpdateContract",
                description,
                MAIN_ACCOUNT_PASSWORD,
                contract_key,
                new_contract_name,
                *gas_max,
                context,
                contracts,
                start,
                true,
            ),

            TestStep::UpdateContractWithSigner {
                description,
                password,
                contract_key,
                new_contract_name,
                gas_max,
            } => self.execute_update_contract_step(
                idx,
                "UpdateContractWithSigner",
                description,
                password,
                contract_key,
                new_contract_name,
                *gas_max,
                context,
                contracts,
                start,
                false,
            ),

            TestStep::ExpectStepFailure {
                description,
                error_contains,
                step,
            } => {
                let mut result = StepResult::new(idx, "ExpectStepFailure", description);
                let inner = self.execute_step(idx, step, context, contracts);

                if inner.success {
                    result.success = false;
                    result.output = format!(
                        "Expected inner step '{}' to fail, but it succeeded: {}",
                        inner.description, inner.output
                    );
                    context.last_error = Some(result.output.clone());
                } else {
                    let captured = context
                        .last_error
                        .clone()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| inner.output.clone());
                    if let Some(expected) = error_contains {
                        if !captured.contains(expected) {
                            result.success = false;
                            result.output = format!(
                                "Expected failure containing '{}', actual failure: {}",
                                expected, captured
                            );
                            context.last_error = Some(captured);
                            result.execution_time_ms = start.elapsed().as_millis() as u64;
                            return result;
                        }
                    }

                    result.success = true;
                    result.output = format!("Expected failure observed: {}", captured);
                    result.tx_json = inner.tx_json;
                    result.vm_gas_used = inner.vm_gas_used;
                    result.vm_gas_compute = inner.vm_gas_compute;
                    result.vm_gas_resource = inner.vm_gas_resource;
                    result.vm_gas_storage = inner.vm_gas_storage;
                    result.contract_hex = inner.contract_hex;
                    result.contract_size = inner.contract_size;
                    result.fitsh_code = inner.fitsh_code;
                    context.last_error = Some(captured);
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::DeployContract {
                contract_name,
                description,
                gas_max,
            } => {
                let mut result = StepResult::new(idx, "DeployContract", description);

                if let Some(contract) = contracts.get(contract_name) {
                    let mut contract_to_deploy = contract.clone();
                    // BTP (addresses out of source): every already-deployed
                    // contract is available as a link address for this one.
                    contract_to_deploy.link_addrs = context
                        .contracts
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    match resolve_contract_placeholders(&contract.fitsh_code, &context.contracts) {
                        Ok(code) => {
                            contract_to_deploy.fitsh_code = code;
                            result.fitsh_code = Some(contract_to_deploy.fitsh_code.clone());
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Placeholder resolution failed: {}", e);
                            context.last_error = Some(e);
                            result.execution_time_ms = start.elapsed().as_millis() as u64;
                            return result;
                        }
                    }

                    let gas = gas_max.unwrap_or(DEFAULT_GAS_MAX);

                    // The deploy nonce is the one planned in execute_test
                    // (contract.nonce); deploy_contract reads it from the
                    // contract itself.
                    match self.deploy_contract(&contract_to_deploy, gas) {
                        Ok(deploy_result) => {
                            context.set_contract(contract_name, &deploy_result.contract_address);
                            context.mark_contract_deployed(contract_name);
                            result.success = true;
                            result.output =
                                format!("Contract address: {}", deploy_result.contract_address);
                            result.tx_json = Some(deploy_result.tx_json);
                            context.last_tx_hex = Some(deploy_result.tx_hex);
                            record_submitted_tx(context, deploy_result.tx_id);
                            result.contract_hex = Some(deploy_result.contract_hex);
                            result.contract_size = Some(deploy_result.contract_size);
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Deployment failed: {}", e);
                            context.last_error = Some(e);
                        }
                    }
                } else {
                    result.success = false;
                    result.output = format!("Contract not found: {}", contract_name);
                    context.last_error = Some(format!("Contract not found: {}", contract_name));
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::DeployContractWithAsset {
                contract_name,
                description,
                serial,
                supply,
                decimal,
                ticket,
                name,
                asset_protocol_cost,
                fee,
                gas_max,
            } => {
                let mut result = StepResult::new(idx, "DeployContractWithAsset", description);
                if let Some(contract) = contracts.get(contract_name) {
                    let mut contract_to_deploy = contract.clone();
                    // BTP (addresses out of source): every already-deployed
                    // contract is available as a link address for this one.
                    contract_to_deploy.link_addrs = context
                        .contracts
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    match resolve_contract_placeholders(
                        &contract_to_deploy.fitsh_code,
                        &context.contracts,
                    ) {
                        Ok(code) => {
                            contract_to_deploy.fitsh_code = code;
                            result.fitsh_code = Some(contract_to_deploy.fitsh_code.clone());
                            match self.deploy_contract_with_asset(
                                &contract_to_deploy,
                                *serial,
                                *supply,
                                *decimal,
                                ticket,
                                name,
                                asset_protocol_cost,
                                fee,
                                *gas_max,
                            ) {
                                Ok(deploy_result) => {
                                    context.set_contract(
                                        contract_name,
                                        &deploy_result.contract_address,
                                    );
                                    context.mark_contract_deployed(contract_name);
                                    result.success = true;
                                    result.output = format!(
                                        "Asset serial {} issued and contract deployed atomically at {}",
                                        serial, deploy_result.contract_address
                                    );
                                    result.tx_json = Some(deploy_result.tx_json);
                                    result.contract_hex = Some(deploy_result.contract_hex);
                                    result.contract_size = Some(deploy_result.contract_size);
                                }
                                Err(e) => {
                                    result.success = false;
                                    result.output =
                                        format!("Atomic asset issuance/deployment failed: {}", e);
                                    context.last_error = Some(e);
                                }
                            }
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Placeholder resolution failed: {}", e);
                            context.last_error = Some(e);
                        }
                    }
                } else {
                    result.success = false;
                    result.output = format!("Contract not found: {}", contract_name);
                    context.last_error = Some(format!("Contract not found: {}", contract_name));
                }
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SubmitTransaction {
                description,
                password,
                fee,
                gas_max,
                actions,
            } => {
                let mut result = StepResult::new(idx, "SubmitTransaction", description);

                let resolved_actions = actions
                    .iter()
                    .map(|action| resolve_action_placeholders(action, &context.contracts))
                    .collect::<Result<Vec<_>, _>>();
                match resolved_actions
                    .and_then(|actions| self.submit_transaction(password, fee, *gas_max, &actions))
                {
                    Ok(submitted) => {
                        result.success = true;
                        result.output = "Transaction submitted successfully".to_string();
                        result.tx_json = Some(submitted.tx_json);
                        context.last_tx_hex = Some(submitted.tx_hex);
                        record_submitted_tx(context, submitted.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Transaction submission failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SubmitTransactionMultiSig {
                description,
                password,
                extra_signers,
                fee,
                gas_max,
                actions,
            } => {
                let mut result = StepResult::new(idx, "SubmitTransactionMultiSig", description);

                match self.submit_transaction_with_signers(
                    password,
                    extra_signers,
                    fee,
                    *gas_max,
                    actions,
                ) {
                    Ok(submitted) => {
                        result.success = true;
                        result.output = "Multisig transaction submitted successfully".to_string();
                        result.tx_json = Some(submitted.tx_json);
                        context.last_tx_hex = Some(submitted.tx_hex);
                        record_submitted_tx(context, submitted.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Multisig transaction submission failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SubmitTransactionMode {
                description,
                password,
                fee,
                gas_max,
                only_insert_txpool,
                actions,
            } => {
                let mut result = StepResult::new(idx, "SubmitTransactionMode", description);

                match self.submit_transaction_with_mode(
                    password,
                    fee,
                    *gas_max,
                    actions,
                    *only_insert_txpool,
                ) {
                    Ok(submitted) => {
                        result.success = true;
                        result.output = format!(
                            "Transaction submitted successfully (only_insert_txpool={})",
                            only_insert_txpool
                        );
                        result.tx_json = Some(submitted.tx_json);
                        context.last_tx_hex = Some(submitted.tx_hex);
                        record_submitted_tx(context, submitted.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Transaction submission failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::BuildTransaction {
                description,
                password,
                fee,
                gas_max,
                actions,
            } => {
                let mut result = StepResult::new(idx, "BuildTransaction", description);

                match self.build_transaction_with_signers(password, &[], fee, *gas_max, actions) {
                    Ok(built) => {
                        result.success = true;
                        result.output =
                            format!("Transaction built successfully (id={})", built.tx_id);
                        result.tx_json = Some(built.tx_json);
                        context.last_tx_hex = Some(built.tx_hex);
                        context.last_tx_id = Some(built.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Transaction build failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::BuildTransactionRawGas {
                description,
                password,
                fee,
                gas_max,
                actions,
            } => {
                let mut result = StepResult::new(idx, "BuildTransactionRawGas", description);

                match self.build_transaction_with_signers_and_gas_mode(
                    password,
                    &[],
                    fee,
                    *gas_max,
                    actions,
                    true,
                ) {
                    Ok(built) => {
                        result.success = true;
                        result.output = format!(
                            "Raw-gas transaction built successfully (id={}, gas_max={})",
                            built.tx_id, gas_max
                        );
                        result.tx_json = Some(built.tx_json);
                        context.last_tx_hex = Some(built.tx_hex);
                        context.last_tx_id = Some(built.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Raw-gas transaction build failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SubmitLastRawTransaction {
                description,
                only_insert_txpool,
            } => {
                let mut result = StepResult::new(idx, "SubmitLastRawTransaction", description);

                let raw_hex = match context.last_tx_hex.clone() {
                    Some(v) => v,
                    None => {
                        result.success = false;
                        let msg = "No last raw transaction is available".to_string();
                        result.output = msg.clone();
                        context.last_error = Some(msg);
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                match self.submit_raw_transaction_hex(&raw_hex, *only_insert_txpool) {
                    Ok(tx_id) => {
                        result.success = true;
                        result.output = format!(
                            "Raw transaction submitted successfully (id={}, only_insert_txpool={})",
                            tx_id, only_insert_txpool
                        );
                        record_submitted_tx(context, tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Raw transaction submission failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::MutateLastRawTransaction {
                description,
                mutation,
            } => {
                let mut result = StepResult::new(idx, "MutateLastRawTransaction", description);

                match mutate_last_raw_transaction(context, mutation) {
                    Ok((tx_id, note)) => {
                        result.success = true;
                        result.output = format!("Raw transaction mutated ({}, id={})", note, tx_id);
                        context.last_tx_id = Some(tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Raw transaction mutation failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::CallContract {
                description,
                password,
                fee,
                gas_max,
                bytecode,
            } => {
                let mut result = StepResult::new(idx, "CallContract", description);

                match self.call_contract(password, fee, *gas_max, bytecode) {
                    Ok((submitted, vm_gas_used)) => {
                        result.success = true;
                        result.output = match vm_gas_used {
                            Some(gas) => {
                                format!(
                                    "Contract call succeeded (vm_gas_used={})",
                                    vm_gas_total_u64(gas)
                                )
                            }
                            None => "Contract call succeeded".to_string(),
                        };
                        result.tx_json = Some(submitted.tx_json);
                        context.last_tx_hex = Some(submitted.tx_hex);
                        record_submitted_tx(context, submitted.tx_id);
                        apply_vm_gas_to_step(&mut result, vm_gas_used);
                        context.last_vm_gas_used = vm_gas_used.map(vm_gas_total_u64);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Contract call failed: {}", e);
                        context.last_error = Some(e);
                        context.last_vm_gas_used = None;
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::CallContractFitsh {
                description,
                password,
                fee,
                gas_max,
                lib_bindings,
                fit_body,
            } => {
                let mut result = StepResult::new(idx, "CallContractFitsh", description);

                let lib_addrs = match resolve_lib_addrs(context, lib_bindings) {
                    Ok(addrs) => addrs,
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Lib addr resolution failed: {}", e);
                        context.last_error = Some(e);
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                match compile_and_call_fitsh(context, lib_bindings, fit_body) {
                    Ok(bytecode) => match self
                        .call_contract_with_addrlist(password, fee, *gas_max, &bytecode, lib_addrs)
                    {
                        Ok((submitted, vm_gas_used)) => {
                            result.success = true;
                            result.output = match vm_gas_used {
                                Some(gas) => {
                                    format!(
                                        "Contract call succeeded (vm_gas_used={})",
                                        vm_gas_total_u64(gas)
                                    )
                                }
                                None => "Contract call succeeded".to_string(),
                            };
                            result.tx_json = Some(submitted.tx_json);
                            context.last_tx_hex = Some(submitted.tx_hex);
                            record_submitted_tx(context, submitted.tx_id);
                            apply_vm_gas_to_step(&mut result, vm_gas_used);
                            context.last_vm_gas_used = vm_gas_used.map(vm_gas_total_u64);
                        }
                        Err(e) => {
                            result.success = false;
                            let err = format!("{}: {}", description, e);
                            result.output = format!("Contract call failed: {}", err);
                            context.last_error = Some(err);
                            context.last_vm_gas_used = None;
                        }
                    },
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Fitsh compile failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::CallContractFitshMultiSig {
                description,
                password,
                extra_signers,
                fee,
                gas_max,
                lib_bindings,
                fit_body,
            } => {
                let mut result = StepResult::new(idx, "CallContractFitshMultiSig", description);

                let lib_addrs = match resolve_lib_addrs(context, lib_bindings) {
                    Ok(addrs) => addrs,
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Lib addr resolution failed: {}", e);
                        context.last_error = Some(e);
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                match compile_and_call_fitsh(context, lib_bindings, fit_body) {
                    Ok(bytecode) => match self.call_contract_with_addrlist_and_signers(
                        password,
                        extra_signers,
                        fee,
                        *gas_max,
                        &bytecode,
                        lib_addrs,
                    ) {
                        Ok((submitted, vm_gas_used)) => {
                            result.success = true;
                            result.output = match vm_gas_used {
                                Some(gas) => {
                                    format!(
                                        "Contract multisig call succeeded (vm_gas_used={})",
                                        vm_gas_total_u64(gas)
                                    )
                                }
                                None => "Contract multisig call succeeded".to_string(),
                            };
                            result.tx_json = Some(submitted.tx_json);
                            context.last_tx_hex = Some(submitted.tx_hex);
                            record_submitted_tx(context, submitted.tx_id);
                            apply_vm_gas_to_step(&mut result, vm_gas_used);
                            context.last_vm_gas_used = vm_gas_used.map(vm_gas_total_u64);
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Contract multisig call failed: {}", e);
                            context.last_error = Some(e);
                            context.last_vm_gas_used = None;
                        }
                    },
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Fitsh compile failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::CallContractFitshTxActions {
                description,
                password,
                extra_signers,
                fee,
                gas_max,
                lib_bindings,
                fit_body,
                actions,
            } => {
                let mut result = StepResult::new(idx, "CallContractFitshTxActions", description);

                let lib_addrs = match resolve_lib_addrs(context, lib_bindings) {
                    Ok(addrs) => addrs,
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Lib addr resolution failed: {}", e);
                        context.last_error = Some(e);
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                match compile_and_call_fitsh(context, lib_bindings, fit_body) {
                    Ok(bytecode) => {
                        let resolved_actions = actions
                            .iter()
                            .map(|action| resolve_action_placeholders(action, &context.contracts))
                            .collect::<Result<Vec<_>, _>>();
                        match resolved_actions.and_then(|actions| {
                            self.call_contract_with_tx_extras(
                                password,
                                extra_signers,
                                fee,
                                *gas_max,
                                &bytecode,
                                lib_addrs,
                                &actions,
                            )
                        }) {
                            Ok((submitted, vm_gas_used)) => {
                                result.success = true;
                                result.output = format!(
                                    "Contract call with {} extra action(s) succeeded",
                                    actions.len()
                                );
                                result.tx_json = Some(submitted.tx_json);
                                record_submitted_tx(context, submitted.tx_id);
                                apply_vm_gas_to_step(&mut result, vm_gas_used);
                                context.last_vm_gas_used = vm_gas_used.map(vm_gas_total_u64);
                            }
                            Err(e) => {
                                result.success = false;
                                result.output =
                                    format!("Contract call with tx actions failed: {}", e);
                                context.last_error = Some(e);
                                context.last_vm_gas_used = None;
                            }
                        }
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Fitsh compile failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SimulateContractFitsh {
                description,
                password,
                fee,
                gas_max,
                lib_bindings,
                fit_body,
            } => {
                let mut result = StepResult::new(idx, "SimulateContractFitsh", description);

                let lib_addrs = match resolve_lib_addrs(context, lib_bindings) {
                    Ok(addrs) => addrs,
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Lib addr resolution failed: {}", e);
                        context.last_error = Some(e);
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                match compile_and_call_fitsh(context, lib_bindings, fit_body) {
                    Ok(bytecode) => match self.simulate_contract_with_addrlist(
                        password, fee, *gas_max, &bytecode, lib_addrs,
                    ) {
                        Ok((ret_json, gas_used)) => {
                            result.success = true;
                            result.output = match gas_used {
                                Some(gas) => {
                                    format!(
                                        "Simulation succeeded (vm_gas_used={})",
                                        vm_gas_total_u64(gas)
                                    )
                                }
                                None => "Simulation succeeded".to_string(),
                            };
                            context.last_return = Some(ret_json);
                            apply_vm_gas_to_step(&mut result, gas_used);
                            context.last_vm_gas_used = gas_used.map(vm_gas_total_u64);
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Simulation failed: {}", e);
                            context.last_error = Some(e);
                            context.last_vm_gas_used = None;
                        }
                    },
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Fitsh compile failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::MintBlock { description } => {
                let mut result = StepResult::new(idx, "MintBlock", description);

                match self.mint_block() {
                    Ok(height) => {
                        result.success = true;
                        result.output = format!("Block {} minted", height);
                        result.block_height = Some(height);
                        context.current_block = height;
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Block minting failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::MintBlockDrain { description } => {
                let mut result = StepResult::new(idx, "MintBlockDrain", description);

                const MAX_DRAIN_ROUNDS: u32 = 64;
                let mut minted_blocks = 0u32;
                let mut last_height: Option<u64> = None;

                for _ in 0..MAX_DRAIN_ROUNDS {
                    match self.mint_block_once() {
                        Ok(Some(height)) => {
                            minted_blocks += 1;
                            last_height = Some(height);
                            context.current_block = height;
                        }
                        Ok(None) => {
                            result.success = true;
                            result.output = if minted_blocks == 0 {
                                "Pool empty (ok:false), no block minted".to_string()
                            } else {
                                format!(
                                    "Drained txpool: minted {} block(s), last height {}",
                                    minted_blocks,
                                    last_height.unwrap_or(0)
                                )
                            };
                            result.block_height = last_height;
                            break;
                        }
                        Err(e) => {
                            result.success = false;
                            result.output = format!("Mint drain failed: {}", e);
                            context.last_error = Some(e);
                            break;
                        }
                    }
                }
                if result.output.is_empty() {
                    result.success = false;
                    result.output = format!(
                        "Mint drain reached max rounds ({}) without empty pool",
                        MAX_DRAIN_ROUNDS
                    );
                    context.last_error = Some(result.output.clone());
                    result.block_height = last_height;
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::EnsureMinHeight {
                description,
                min_height: amount,
                password,
                fee,
                to,
            }
            | TestStep::EnsureHeightAdvance {
                description,
                blocks: amount,
                password,
                fee,
                to,
            } => {
                let (kind, goal) = if matches!(step, TestStep::EnsureMinHeight { .. }) {
                    ("EnsureMinHeight", HeightGoal::Minimum(*amount))
                } else {
                    ("EnsureHeightAdvance", HeightGoal::Additional(*amount))
                };
                let mut result = StepResult::new(idx, kind, description);
                match self.ensure_height(context, goal, password, fee, to) {
                    Ok((from, to)) => {
                        result.success = true;
                        result.output = format!(
                            "Advanced from height {from} to {to} by minting {} block(s)",
                            to - from
                        );
                        result.block_height = Some(to);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("{kind} failed: {e}");
                        context.last_error = Some(e);
                    }
                }
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SandboxQuery {
                description,
                bytecode,
            } => {
                let mut result = StepResult::new(idx, "SandboxQuery", description);

                match self.sandbox_query(bytecode) {
                    Ok(output) => {
                        result.success = true;
                        result.output = output.clone();
                        context.last_return = Some(output);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Sandbox query failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SandboxCall {
                description,
                contract_key,
                function,
                params,
            } => {
                let mut result = StepResult::new(idx, "SandboxCall", description);

                let addr = match context.contracts.get(contract_key) {
                    Some(a) => a,
                    None => {
                        result.success = false;
                        result.output = format!("Contract {} not found in context", contract_key);
                        context.last_error = Some(result.output.clone());
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                let mut height = context.current_block;
                let mut retries = 0u8;
                loop {
                    match self.sandbox_call(addr, function, params, height) {
                        Ok(callres) => {
                            result.success = true;
                            result.output = callres.output.clone();
                            apply_vm_gas_to_step(&mut result, callres.gas_used);
                            context.last_return = Some(callres.output);
                            context.last_vm_gas_used = callres.gas_used.map(vm_gas_total_u64);
                            break;
                        }
                        Err(e) => {
                            if e.contains("NotFindContract(102)") && retries < 3 {
                                retries += 1;
                                match self.mint_block_once() {
                                    Ok(Some(h)) => {
                                        height = h;
                                        context.current_block = h;
                                        continue;
                                    }
                                    Ok(None) => {
                                        if let Ok(h) = self.query_latest_height() {
                                            height = h;
                                            context.current_block = h;
                                        }
                                        continue;
                                    }
                                    Err(_) => {}
                                }
                            }
                            result.success = false;
                            result.output = format!("Sandbox call failed: {}", e);
                            context.last_error = Some(e);
                            context.last_vm_gas_used = None;
                            break;
                        }
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SandboxCallHighGas {
                description,
                contract_key,
                function,
                params,
                gas_max,
            } => {
                let mut result = StepResult::new(idx, "SandboxCallHighGas", description);

                let addr = match context.contracts.get(contract_key) {
                    Some(a) => a,
                    None => {
                        result.success = false;
                        result.output = format!("Contract {} not found in context", contract_key);
                        context.last_error = Some(result.output.clone());
                        result.execution_time_ms = start.elapsed().as_millis() as u64;
                        return result;
                    }
                };

                let mut height = context.current_block;
                let mut retries = 0u8;
                loop {
                    match self.sandbox_call_high_gas(addr, function, params, height, *gas_max) {
                        Ok(callres) => {
                            result.success = true;
                            result.output = callres.output.clone();
                            apply_vm_gas_to_step(&mut result, callres.gas_used);
                            context.last_return = Some(callres.output);
                            context.last_vm_gas_used = callres.gas_used.map(vm_gas_total_u64);
                            break;
                        }
                        Err(e) => {
                            if e.contains("NotFindContract(102)") && retries < 3 {
                                retries += 1;
                                match self.mint_block_once() {
                                    Ok(Some(h)) => {
                                        height = h;
                                        context.current_block = h;
                                        continue;
                                    }
                                    Ok(None) => {
                                        if let Ok(h) = self.query_latest_height() {
                                            height = h;
                                            context.current_block = h;
                                        }
                                        continue;
                                    }
                                    Err(_) => {}
                                }
                            }
                            result.success = false;
                            result.output = format!("Sandbox call failed: {}", e);
                            context.last_error = Some(e);
                            context.last_vm_gas_used = None;
                            break;
                        }
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::QueryContractLogs {
                description,
                height,
                height_delta,
                index,
                address,
                topic0,
                topic1,
                topic2,
                topic3,
            } => {
                let mut result = StepResult::new(idx, "QueryContractLogs", description);

                let base_height = height.unwrap_or(context.current_block);
                let query_height = apply_height_delta(base_height, *height_delta);
                let resolved_addr = address
                    .as_ref()
                    .map(|a| self.resolve_contract_address(a, context));

                match self.query_contract_logs(
                    query_height,
                    *index,
                    resolved_addr.as_deref(),
                    topic0.as_deref(),
                    topic1.as_deref(),
                    topic2.as_deref(),
                    topic3.as_deref(),
                ) {
                    Ok(output) => {
                        result.success = true;
                        result.output = output.clone();
                        result.block_height = Some(query_height);
                        context.last_return = Some(output);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Contract log query failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::DeleteContractLogs {
                description,
                height,
                height_delta,
            } => {
                let mut result = StepResult::new(idx, "DeleteContractLogs", description);

                let base_height = height.unwrap_or(context.current_block);
                let target_height = apply_height_delta(base_height, *height_delta);

                match self.delete_contract_logs(target_height) {
                    Ok(output) => {
                        result.success = true;
                        result.output = output.clone();
                        result.block_height = Some(target_height);
                        context.last_return = Some(output);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Contract log deletion failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::SnapshotBalances {
                description,
                snapshot,
                balances,
            } => {
                let mut result = StepResult::new(idx, "SnapshotBalances", description);
                let mut values = HashMap::new();
                let mut failure = None;
                for target in balances {
                    let address = self.resolve_contract_address(&target.address, context);
                    let key = format!("{} / {}", address, target.asset);
                    match self.query_balance_value(&address, &target.asset) {
                        Ok(value) => {
                            values.insert(key, value);
                        }
                        Err(err) => {
                            failure = Some(format!("snapshot '{}' {}: {}", snapshot, key, err));
                            break;
                        }
                    }
                }
                if let Some(err) = failure {
                    result.success = false;
                    result.output = format!("Balance snapshot failed: {}", err);
                    context.last_error = Some(err);
                } else {
                    let count = values.len();
                    context.balance_snapshots.insert(snapshot.clone(), values);
                    result.success = true;
                    result.output = format!("Recorded {} balances as '{}'", count, snapshot);
                }
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::VerifyBalancesUnchanged {
                description,
                snapshot,
            } => {
                let mut result = StepResult::new(idx, "VerifyBalancesUnchanged", description);
                let Some(values) = context.balance_snapshots.get(snapshot) else {
                    let err = format!("Balance snapshot '{}' not found", snapshot);
                    result.success = false;
                    result.output = err.clone();
                    context.last_error = Some(err);
                    result.execution_time_ms = start.elapsed().as_millis() as u64;
                    return result;
                };
                let mut changed = Vec::new();
                for (key, expected) in values {
                    let Some((address, asset)) = key.split_once(" / ") else {
                        changed.push(format!("invalid snapshot key '{}'", key));
                        continue;
                    };
                    match self.query_balance_value(address, asset) {
                        Ok(actual) if actual == *expected => {}
                        Ok(actual) => changed.push(format!(
                            "{} changed: expected {}, actual {}",
                            key, expected, actual
                        )),
                        Err(err) => changed.push(format!("{} query failed: {}", key, err)),
                    }
                }
                if changed.is_empty() {
                    result.success = true;
                    result.output = format!(
                        "All {} balances match snapshot '{}'",
                        values.len(),
                        snapshot
                    );
                } else {
                    let err = changed.join("; ");
                    result.success = false;
                    result.output = format!("Rollback verification failed: {}", err);
                    context.last_error = Some(err);
                }
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::Verify {
                description,
                assertion,
            } => {
                let mut result = StepResult::new(idx, "Verify", description);

                match self.verify_assertion(assertion, context) {
                    Ok(msg) => {
                        result.success = true;
                        result.output = msg;
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Verification failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::Wait { ms } => {
                let mut result = StepResult::new(idx, "Wait", &format!("Wait {}ms", ms));
                std::thread::sleep(std::time::Duration::from_millis(*ms));
                result.success = true;
                result.output = format!("Waited {}ms", ms);
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::TransferHACD {
                description,
                password,
                fee,
                contract_address,
                diamond_name,
                amount,
            } => {
                let mut result = StepResult::new(idx, "TransferHACD", description);

                let resolved_addr = self.resolve_contract_address(contract_address, context);

                match self.transfer_hacd(password, fee, &resolved_addr, diamond_name, *amount) {
                    Ok(submitted) => {
                        result.success = true;
                        result.output = "HACD transfer succeeded".to_string();
                        result.tx_json = Some(submitted.tx_json);
                        context.last_tx_hex = Some(submitted.tx_hex);
                        record_submitted_tx(context, submitted.tx_id);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("HACD transfer failed: {}", e);
                        context.last_error = Some(e);
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::RunComplexNestedScenario {
                description,
                contract_key,
                scenario,
                fee,
                gas_max,
            } => {
                let mut result = StepResult::new(idx, "RunComplexNestedScenario", description);

                match self.run_complex_nested_scenario(
                    contract_key,
                    scenario,
                    fee,
                    *gas_max,
                    context,
                ) {
                    Ok((tx_json, height, mint_resp, vm_gas_used)) => {
                        result.success = true;
                        result.output = format!(
                            "Complex scenario executed at block {}: {}",
                            height, mint_resp
                        );
                        result.tx_json = Some(tx_json);
                        result.block_height = Some(height);
                        apply_vm_gas_to_step(&mut result, vm_gas_used);
                        context.current_block = height;
                        context.last_vm_gas_used = vm_gas_used.map(vm_gas_total_u64);
                    }
                    Err(e) => {
                        result.success = false;
                        result.output = format!("Complex scenario failed: {}", e);
                        context.last_error = Some(e);
                        context.last_vm_gas_used = None;
                    }
                }

                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }

            TestStep::StoreLastVmGas {
                description,
                variable,
            } => {
                let mut result = StepResult::new(idx, "StoreLastVmGas", description);
                if let Some(g) = context.last_vm_gas_used {
                    context.set_variable(variable, &g.to_string());
                    result.success = true;
                    result.output = format!("Stored vm_gas_used={} as variable {}", g, variable);
                } else {
                    result.success = false;
                    result.output = "No vm_gas_used available from previous step".to_string();
                    context.last_error = Some(result.output.clone());
                }
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                result
            }
        }
    }

    pub(super) fn execute_update_contract_step(
        &self,
        idx: usize,
        step_name: &str,
        description: &str,
        password: &str,
        contract_key: &str,
        new_contract_name: &str,
        gas_max: Option<u8>,
        context: &mut TestContext,
        contracts: &HashMap<String, ContractSource>,
        start: Instant,
        update_context_revision_on_submit: bool,
    ) -> StepResult {
        let mut result = StepResult::new(idx, step_name, description);

        let contract_address = match context.get_contract(contract_key) {
            Some(a) => a.clone(),
            None => {
                result.success = false;
                let msg = format!(
                    "{step_name}: no deployed address recorded for contract '{}'",
                    contract_key
                );
                result.output = msg.clone();
                context.last_error = Some(msg);
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                return result;
            }
        };
        let current_revision = *context.contract_revisions.get(contract_key).unwrap_or(&0);
        let new_revision = current_revision.saturating_add(1);

        let new_contract = match contracts.get(new_contract_name) {
            Some(c) => c.clone(),
            None => {
                result.success = false;
                let msg = format!(
                    "{step_name}: new contract source '{}' not found",
                    new_contract_name
                );
                result.output = msg.clone();
                context.last_error = Some(msg);
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                return result;
            }
        };

        let mut contract_to_deploy = new_contract;
        match resolve_contract_placeholders(&contract_to_deploy.fitsh_code, &context.contracts) {
            Ok(code) => {
                contract_to_deploy.fitsh_code = code;
                result.fitsh_code = Some(contract_to_deploy.fitsh_code.clone());
            }
            Err(e) => {
                result.success = false;
                result.output = format!("{step_name} placeholder resolution failed: {}", e);
                context.last_error = Some(e);
                result.execution_time_ms = start.elapsed().as_millis() as u64;
                return result;
            }
        }

        let gas = gas_max.unwrap_or(DEFAULT_GAS_MAX);
        match self.update_contract(
            password,
            &contract_to_deploy,
            &contract_address,
            new_revision,
            gas,
        ) {
            Ok(update_result) => {
                result.success = true;
                result.output = format!("Contract updated at address: {}", contract_address);
                result.tx_json = Some(update_result.tx_json);
                context.last_tx_hex = Some(update_result.tx_hex);
                record_submitted_tx(context, update_result.tx_id);
                result.contract_hex = Some(update_result.contract_hex);
                result.contract_size = Some(update_result.contract_size);
                if update_context_revision_on_submit {
                    context
                        .contract_revisions
                        .insert(contract_key.to_string(), new_revision);
                }
            }
            Err(e) => {
                result.success = false;
                result.output = format!("{step_name} failed: {}", e);
                context.last_error = Some(e);
            }
        }

        result.execution_time_ms = start.elapsed().as_millis() as u64;
        result
    }
}
