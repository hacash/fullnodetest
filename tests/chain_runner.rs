//! Catch false positives in the simulation harness with deliberately bad cases.
use fullnodetest::{Simulation, testing::*};

fn node() -> Simulation {
    with_history(0)
}

fn with_history(window: u64) -> Simulation {
    let cfg = server::http::ServerConfig {
        listen_port: 0,
        enable: true,
        debug_routes: true,
        ..Default::default()
    };
    let author = field::Address::from_readable(
        "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
        mainnet::params::address_policy().context(),
    )
    .unwrap();
    Simulation::open_with_history(cfg, author, window).unwrap()
}

fn call(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: body.into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 128,
        lib_bindings: vec![],
        fit_body: body.into(),
    }
}
fn check(assertion: Assertion) -> TestStep {
    TestStep::Verify {
        description: "check".into(),
        assertion,
    }
}
fn run(node: &Simulation, expected: ExpectedOutcome, steps: Vec<TestStep>) -> TestResult {
    TestRunner::new(&node.api_base).run_single(&SimpleTestCase {
        metadata: TestMetadata::new(
            "RUNNER",
            "runner",
            "regression",
            TestCategory::EdgeCase,
            expected,
            TestPriority::P0,
        ),
        contracts: vec![],
        steps,
    })
}
#[test]
fn final_submission_is_confirmed_before_returning() {
    let sim = node();
    let result = run(
        &sim,
        ExpectedOutcome::Success,
        vec![call("return 0"), check(Assertion::TxSuccess)],
    );
    assert!(result.success, "{:?}", result.error_message);
    assert_eq!(result.tx_ids.len(), 1);
    assert_eq!(result.block_heights.len(), 1);
}
#[test]
fn one_expected_failure_cannot_mask_later_failed_assertions() {
    let sim = node();
    let rejection = || {
        check(Assertion::TxFailure {
            error_contains: Some("7772".into()),
        })
    };
    for tail in [
        vec![check(Assertion::BalanceEquals {
            address: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
            asset: "hac".into(),
            expected: "impossible".into(),
        })],
        vec![TestStep::Wait { ms: 0 }, rejection()],
        vec![call("throw 7773"), rejection()],
    ] {
        let mut steps = vec![call("throw 7772"), rejection()];
        steps.extend(tail);
        let result = run(&sim, ExpectedOutcome::Failure, steps);
        assert!(result.steps[1].success, "{:?}", result.error_message);
        assert!(!result.steps.last().unwrap().success);
        assert!(!result.success && result.error_message.is_some());
    }
}

#[test]
fn incorrect_price_in_a_shared_assertion_fails_the_case() {
    if keep_sandbox() {
        return;
    }
    let registry = fullnodetest::tests::create_registry();
    let original = registry.get("PF.2").unwrap();
    let sim = node();
    let mut runner = TestRunner::new(&sim.api_base);
    let control = runner.run_single(original);
    assert!(control.success, "{:?}", control.error_message);

    // Keep the last price correct. A wrong second assertion alone must
    // prevent this transaction from being accepted and the case from passing.
    let mut wrong = SimpleTestCase {
        metadata: original.metadata(),
        contracts: original.contracts(),
        steps: original.steps(),
    };
    let body = wrong
        .steps
        .iter_mut()
        .find_map(|step| match step {
            TestStep::CallContractFitsh { fit_body, .. }
                if fit_body.contains("get_last() == 150")
                    && fit_body.contains("get_cumulative() == 100") =>
            {
                Some(fit_body)
            }
            _ => None,
        })
        .expect("expected both price checks in a single MainCall");
    *body = body.replace("get_cumulative() == 100", "get_cumulative() == 101");
    let rejected = runner.run_single(&wrong);
    assert!(!rejected.success);
    assert!(
        rejected
            .error_message
            .as_deref()
            .is_some_and(|message| message.contains("Submission failed")
                && message.contains("ThrowAbort(652)")),
        "{:?}",
        rejected.error_message
    );
}

#[test]
fn exclusion_requires_complete_blocks_and_rejects_a_mined_id() {
    for prune in [false, true] {
        let sim = with_history(2);
        let mut steps = vec![
            call("return 0"),
            TestStep::MintBlock {
                description: "Commit transaction".into(),
            },
        ];
        if prune {
            steps.push(TestStep::EnsureHeightAdvance {
                description: "Expire the transaction block".into(),
                blocks: 4,
                password: "123457".into(),
                fee: "2:244".into(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
            });
        }
        steps.push(check(Assertion::SubmittedTxNotMined { offset_from_end: 0 }));
        let result = run(&sim, ExpectedOutcome::Success, steps);
        assert!(!result.success);
        let error = result.error_message.unwrap();
        let expected = if prune {
            "block transaction IDs query failed"
        } else {
            "unexpectedly mined"
        };
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn competing_spends_are_checked_after_older_history_expires() {
    let sim = with_history(8);
    let mut runner = TestRunner::new(&sim.api_base);
    runner.set_legacy_height_transfers(false);
    fullnodetest::mining::advance_height(&sim.api_base, 0, 32).unwrap();
    let registry = fullnodetest::tests::create_registry();
    for id in [
        "V4.TEX.ORDER.1",
        "V5.TEX.ORDER.CONFLICT.1",
        "V5.TEX.ESCROW.RELEASE_REFUND.1",
    ] {
        let result = runner.run_single(registry.get(id).unwrap());
        assert!(result.success, "{id}: {:?}", result.error_message);
        assert!(
            result
                .steps
                .iter()
                .any(|s| s.output.contains("absent from blocks")),
            "{id}"
        );
    }
}
