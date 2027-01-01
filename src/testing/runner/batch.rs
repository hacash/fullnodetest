//! Independent opcode probes can share a block. Only the mint and block-ID
//! lookup are shared. Each case keeps its own names, steps, receipts and errors.
use super::*;

// Parse the whole case before touching the pool. Every round begins with one
// transaction per live case and ends with its mint and original assertions.
// Unknown steps (including other assertions) form a hard serial boundary.
fn candidate(test: &dyn TestCase) -> Option<SimpleTestCase> {
    let metadata = test.metadata();
    if metadata.category != TestCategory::Opcode || !metadata.id.starts_with("1.") {
        return None;
    }
    let case = SimpleTestCase {
        metadata,
        steps: test.steps(),
        contracts: test.contracts(),
    };
    eligible(&case).then_some(case)
}

fn eligible(case: &SimpleTestCase) -> bool {
    use TestStep::*;
    let mut names = HashSet::new();
    for source in &case.contracts {
        // Do not move linked programs or chain-dependent operations into a
        // shared block even if their outer steps look like a value probe.
        if [
            "library",
            "inherit",
            "{{",
            "construct",
            "block",
            "height",
            "timestamp",
            "balance",
            "transfer",
        ]
        .iter()
        .any(|token| source.fitsh_code.contains(token))
        {
            return false;
        }
        if source.nonce != 0
            || !source.link_addrs.is_empty()
            || !source.construct_argv.is_empty()
            || !source.rv64im_bindings.is_empty()
            || !names.insert(&source.name)
        {
            return false;
        }
    }
    let mut steps = case.steps.as_slice();
    let mut deployed = HashSet::new();
    while let [
        DeployContract { contract_name, .. },
        MintBlock { .. },
        rest @ ..,
    ] = steps
    {
        if !names.contains(contract_name) || !deployed.insert(contract_name) {
            return false;
        }
        steps = rest;
        if let [MintBlockDrain { .. }, rest @ ..] = steps {
            steps = rest;
        }
        if let [
            Verify {
                assertion: Assertion::TxSuccess,
                ..
            },
            rest @ ..,
        ] = steps
        {
            steps = rest;
        }
    }
    if names.is_empty() || deployed != names || steps.is_empty() {
        return false;
    }
    while let [
        CallContractFitsh {
            password,
            lib_bindings,
            fit_body,
            ..
        },
        rest @ ..,
    ] = steps
    {
        if password != MAIN_ACCOUNT_PASSWORD
            || !matches!(lib_bindings.as_slice(), [(alias, key)] if alias == "Probe" && names.contains(key))
        {
            return false;
        }
        let Some(probe) = fit_body.strip_suffix("\nreturn 0") else {
            return false;
        };
        if probe.contains(['\n', ';', '{', '}'])
            || probe.matches('(').count() != 1
            || probe.matches(')').count() != 1
        {
            return false;
        }
        steps = match (case.metadata.expected, rest) {
            (
                ExpectedOutcome::Success,
                [
                    MintBlock { .. },
                    Verify {
                        assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
                        ..
                    },
                    tail @ ..,
                ],
            ) if probe.starts_with("assert Probe.") && probe.contains(") == ") => tail,
            (
                ExpectedOutcome::Failure,
                [
                    Verify {
                        assertion:
                            Assertion::TxFailure {
                                error_contains: Some(label),
                            },
                        ..
                    },
                    tail @ ..,
                ],
            ) if !label.trim().is_empty()
                && probe.starts_with("Probe.")
                && probe.ends_with(')') =>
            {
                tail
            }
            _ => return false,
        };
    }
    steps.is_empty()
}

struct Job {
    steps: Vec<TestStep>,
    contracts: HashMap<String, ContractSource>,
    context: TestContext,
    result: TestResult,
    start: Instant,
}

impl Job {
    fn next(&self) -> Option<&TestStep> {
        if self.result.error_message.is_some() {
            return None;
        }
        self.steps.get(self.result.steps.len())
    }

    fn fail(&mut self, error: String) {
        self.result.actual_outcome = ActualOutcome::Failure {
            error_code: None,
            error_message: error.clone(),
        };
        self.result.error_message = Some(error);
    }

    fn record(&mut self, step: StepResult) {
        if let Some(height) = step.block_height {
            self.context.current_block = height;
            self.result.block_heights.push(height);
        }
        self.result.steps.push(step);
        self.result.execution_time_ms = self.start.elapsed().as_millis() as u64;
    }

    fn execute(&mut self, runner: &TestRunner) -> StepResult {
        let index = self.result.steps.len();
        runner.execute_step(
            index,
            &self.steps[index],
            &mut self.context,
            &self.contracts,
        )
    }

    // Only a refusal from the submission endpoint may satisfy a negative probe.
    // Always run the actual TxFailure assertion on the fresh diagnostic.
    fn submit(&mut self, runner: &TestRunner) -> bool {
        let negative = matches!(self.next(), Some(TestStep::CallContractFitsh { .. }))
            && self.result.metadata.expected == ExpectedOutcome::Failure;
        let before = self.context.submitted_tx_ids.len();
        let step = self.execute(runner);
        let accepted = step.success;
        if !negative && !accepted {
            self.fail(step.output.clone());
        }
        self.record(step);
        if negative {
            let error = self.context.last_error.clone().unwrap_or_default();
            let check = self.execute(runner);
            let submission_error = error
                .strip_prefix(&self.result.steps.last().unwrap().description)
                .is_some_and(|detail| detail.starts_with(": Submission failed: "));
            if !check.success {
                self.fail(check.output.clone());
            } else if accepted || before != self.context.submitted_tx_ids.len() || !submission_error
            {
                self.fail(format!(
                    "Expected a rejection by the submission endpoint, got {error}"
                ));
            } else {
                self.result.actual_outcome = ActualOutcome::Failure {
                    error_code: None,
                    error_message: error,
                };
            }
            self.record(check);
            return false;
        }
        if accepted && self.context.submitted_tx_ids.len() != before + 1 {
            self.fail("Expected exactly one submitted transaction ID".into());
        }
        self.result.error_message.is_none()
    }

    fn confirm(
        &mut self,
        runner: &TestRunner,
        mint: &StepResult,
        block: &Result<HashSet<String>, String>,
    ) {
        let Some(TestStep::MintBlock { description }) = self.next() else {
            self.fail("Missing mint for submitted transaction".into());
            return;
        };
        let mut step = mint.clone();
        step.step_index = self.result.steps.len();
        step.description = description.clone();
        let id = self
            .context
            .submitted_tx_ids
            .last()
            .expect("checked by submit");
        match block {
            Ok(ids) if ids.contains(id) => (),
            Ok(_) => {
                step.success = false;
                step.output = format!("{} without submitted transaction {id}", step.output);
            }
            Err(error) => {
                step.success = false;
                step.output = format!("Cannot confirm {id}: {error}");
            }
        }
        if !step.success {
            self.fail(step.output.clone());
        }
        self.record(step);
        while matches!(
            self.next(),
            Some(TestStep::Verify { .. } | TestStep::MintBlockDrain { .. })
        ) {
            let check = self.execute(runner);
            if !check.success {
                self.fail(check.output.clone());
            }
            self.record(check);
        }
    }

    fn finish(mut self) -> TestResult {
        self.result.tx_ids = self.context.submitted_tx_ids;
        self.result.contract_addresses = self.context.contracts;
        if self.result.error_message.is_none() {
            self.result.success = self.steps.len() == self.result.steps.len();
            if self.result.metadata.expected == ExpectedOutcome::Success {
                self.result.actual_outcome = ActualOutcome::Success {
                    return_value: self.context.last_return,
                };
            }
        }
        self.result
    }
}

impl TestRunner {
    fn run_batch(&self, cases: Vec<SimpleTestCase>) -> Vec<TestResult> {
        let start = Instant::now();
        if let Err(error) = self
            .ensure_chain_initialized()
            .and_then(|_| self.drain_txpool_before_test())
        {
            return cases
                .into_iter()
                .map(|case| {
                    self.setup_failure_result(
                        TestResult::new(case.metadata),
                        start,
                        "Initialize grouped tests",
                        error.clone(),
                    )
                })
                .collect();
        }
        let mut jobs: Vec<_> = cases
            .into_iter()
            .map(|case| {
                let mut context = TestContext::new();
                let contracts = self.plan_contracts(&case.contracts, &mut context);
                Job {
                    steps: case.steps,
                    contracts,
                    context,
                    result: TestResult::new(case.metadata),
                    start,
                }
            })
            .collect();
        while jobs.iter().any(|job| job.next().is_some()) {
            let mut pending = Vec::new();
            for job in &mut jobs {
                if job.next().is_some() && job.submit(self) {
                    pending.push(job);
                }
            }
            let Some(first) = pending.first_mut() else {
                continue;
            };
            let mint = first.execute(self);
            let block = match mint.block_height {
                Some(height) if mint.success => self
                    .query_debug_block_tx_ids(height)
                    .map(|ids| ids.into_iter().collect()),
                _ => Err(mint.output.clone()),
            };
            for job in pending {
                job.confirm(self, &mint, &block);
            }
        }
        jobs.into_iter().map(Job::finish).collect()
    }

    /// Run maximal contiguous groups. A fail-fast campaign must never submit
    /// transactions for later tests before observing the current result.
    pub fn run_grouped(&mut self, tests: &[&dyn TestCase], width: usize) -> Vec<TestResult> {
        if width < 2 || self.stop_on_failure {
            return self.run_tests(tests.to_vec());
        }
        self.results.clear();
        let mut group = Vec::new();
        for &test in tests {
            if let Some(case) = candidate(test) {
                group.push(case);
                if group.len() == width {
                    self.flush_group(&mut group);
                }
            } else {
                self.flush_group(&mut group);
                let result = self.run_single(test);
                self.results.push(result);
            }
        }
        self.flush_group(&mut group);
        self.results.clone()
    }

    fn flush_group(&mut self, group: &mut Vec<SimpleTestCase>) {
        match group.as_slice() {
            [] => (),
            [one] => {
                let result = self.run_single(one);
                self.results.push(result);
                group.clear();
            }
            _ => {
                let results = self.run_batch(std::mem::take(group));
                self.results.extend(results);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(registry: &TestRegistry, id: &str) -> SimpleTestCase {
        let test = registry.get(id).unwrap();
        SimpleTestCase {
            metadata: test.metadata(),
            steps: test.steps(),
            contracts: test.contracts(),
        }
    }

    #[test]
    fn checks_entire_shape_before_grouping() {
        let mut registry = TestRegistry::new();
        crate::tests::opcodes::register(&mut registry);
        let grouped = registry
            .all_tests()
            .into_iter()
            .filter_map(candidate)
            .count();
        if crate::testing::keep_sandbox() {
            assert_eq!(grouped, 0);
            return;
        }
        // 418 migrated probes plus the already signed addition probe.
        assert_eq!(grouped, 419);
        for id in ["1.11.2", "1.11.3", "1.4.9"] {
            assert!(eligible(&sample(&registry, id)), "{id}");
        }
        let mut linked = sample(&registry, "1.11.3");
        linked.contracts[0].nonce = 42;
        assert!(!eligible(&linked));
        linked.contracts[0].nonce = 0;
        linked.contracts[0].fitsh_code.push_str(" block_height()");
        assert!(!eligible(&linked));

        let mut extra = sample(&registry, "1.11.3");
        extra.steps.push(TestStep::Verify {
            description: "other".into(),
            assertion: Assertion::TxSuccess,
        });
        assert!(!eligible(&extra));
        extra.steps.pop();
        for step in &mut extra.steps {
            if let TestStep::CallContractFitsh { lib_bindings, .. } = step {
                lib_bindings[0].1 = "other".into();
            }
        }
        assert!(!eligible(&extra));

        let mut weak = sample(&registry, "1.11.2");
        if let TestStep::Verify { assertion, .. } = weak.steps.last_mut().unwrap() {
            *assertion = Assertion::TxFailure {
                error_contains: None,
            };
        }
        assert!(!eligible(&weak));
    }

    #[test]
    fn missing_id_fails_only_the_owner_even_after_a_successful_mint() {
        let runner = TestRunner::new("http://127.0.0.1:0/");
        let mut registry = TestRegistry::new();
        crate::tests::opcodes::register(&mut registry);
        let mut mint = StepResult::new(5, "MintBlock", "leader");
        mint.success = true;
        mint.block_height = Some(42);
        for id in ["mined", "missing"] {
            let mut context = TestContext::new();
            context.submitted_tx_ids.push(id.into());
            let mut job = Job {
                steps: vec![TestStep::MintBlock {
                    description: id.into(),
                }],
                contracts: HashMap::new(),
                context,
                result: TestResult::new(registry.get("1.11.3").unwrap().metadata()),
                start: Instant::now(),
            };
            job.confirm(&runner, &mint, &Ok(HashSet::from(["mined".into()])));
            let result = job.finish();
            assert_eq!(result.success, id == "mined");
            assert_eq!(result.block_heights, [42]);
            assert_eq!(result.tx_ids, [id]);
            assert_eq!(result.steps[0].step_index, 0);
            assert_eq!(result.steps[0].description, id);
        }
    }

    #[test]
    fn shared_blocks_keep_cases_and_rejections_separate() {
        if crate::testing::keep_sandbox() {
            return; // The API fixtures have no eligible groups.
        }
        let cfg = server::http::ServerConfig {
            listen_port: 0,
            enable: true,
            debug_routes: true,
            ..Default::default()
        };
        let author = Address::from(*Account::create_by_password("123456").unwrap().address());
        let node = crate::Simulation::open(cfg, author).unwrap();
        crate::deploy::start_deploy(&node.api_base).join().unwrap();
        let mut runner = TestRunner::new(&node.api_base);
        assert!(runner.query_debug_block_tx_ids(1).is_ok());
        let mut registry = TestRegistry::new();
        crate::tests::opcodes::register(&mut registry);
        let positive = sample(&registry, "1.11.3");
        let negative = sample(&registry, "1.11.2");
        let multi = sample(&registry, "1.4.9");
        let mut wrong = sample(&registry, "1.11.2");
        wrong.metadata.id = "1.wrong".into();
        if let TestStep::Verify { assertion, .. } = wrong.steps.last_mut().unwrap() {
            *assertion = Assertion::TxFailure {
                error_contains: Some("nonmatching diagnostic".into()),
            };
        }
        let mut boundary = sample(&registry, "1.11.3");
        boundary.steps.clear();
        let cases: [&dyn TestCase; 6] =
            [&positive, &negative, &multi, &wrong, &boundary, &positive];
        let results = runner.run_grouped(&cases, 16);
        assert_eq!(results.len(), cases.len());
        for (i, result) in results.iter().enumerate() {
            assert_eq!(result.metadata.id, cases[i].metadata().id);
            assert_eq!(
                result.success,
                !matches!(i, 3 | 4),
                "{:?}",
                result.error_message
            );
            assert_eq!(result.steps.len(), cases[i].steps().len());
        }
        let height = results[0].block_heights[0];
        assert!(results[..4].iter().all(|r| r.block_heights[0] == height));
        assert_eq!(results[0].tx_ids.len(), 2);
        assert_eq!(results[1].tx_ids.len(), 1);
        assert_eq!(results[2].tx_ids.len(), 4);
        assert!(
            results[3]
                .error_message
                .as_ref()
                .unwrap()
                .contains("mismatch")
        );
        assert!(results[5].block_heights[0] > *results[2].block_heights.last().unwrap());
        assert_ne!(results[0].contract_addresses, results[5].contract_addresses);
        assert_ne!(results[1].contract_addresses, results[3].contract_addresses);
        let serial = runner.run_grouped(&[&positive, &negative], 1);
        assert!(serial.iter().all(|r| r.success));
        assert!(serial[0].block_heights[1] < serial[1].block_heights[0]);
        let mut fail_fast = runner.with_stop_on_failure(true);
        let stopped = fail_fast.run_grouped(&[&wrong, &positive], 16);
        assert_eq!(stopped.len(), 1);
        assert!(!stopped[0].success);
    }
}
