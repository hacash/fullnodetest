//! Exercise real loopback blocks, including the first reward, the batch
//! boundary and the opt-in signed-transfer implementation.
use fullnodetest::{Simulation, mining, testing::*};
use reqwest::blocking::Client;
use serde_json::{Value, json};

fn address(password: &str) -> field::Address {
    field::Address::from(
        *sys::Account::create_by_password(password)
            .unwrap()
            .address(),
    )
}

struct Chain {
    sim: Simulation,
    client: Client,
}

impl Chain {
    fn new() -> Self {
        let cfg = server::http::ServerConfig {
            listen_port: 0,
            enable: true,
            debug_routes: true,
            ..Default::default()
        };
        Self {
            sim: Simulation::open(cfg, address("height miner")).unwrap(),
            client: Client::builder().no_proxy().build().unwrap(),
        }
    }

    fn request(&self, route: &str, post: bool) -> Value {
        let url = format!("{}{route}", self.sim.api_base);
        let req = if post {
            self.client.post(url)
        } else {
            self.client.get(url)
        };
        let body = req.send().unwrap().text().unwrap();
        serde_json::from_str(&body).unwrap_or_else(|_| panic!("{body}"))
    }

    fn get(&self, route: &str) -> Value {
        let v = self.request(route, false);
        assert_eq!(v["ret"], 0, "{v}");
        v
    }

    fn balance(&self, who: &str) -> String {
        let route = format!("balance?unit=zhu&address={}", address(who).to_readable());
        self.get(&route)["list"][0]["hacash"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

fn run(runner: &mut TestRunner, steps: Vec<TestStep>) -> TestResult {
    run_case(runner, steps, ExpectedOutcome::Success)
}

fn run_case(
    runner: &mut TestRunner,
    steps: Vec<TestStep>,
    expected: ExpectedOutcome,
) -> TestResult {
    runner.run_single(&SimpleTestCase {
        metadata: TestMetadata::new(
            "HEIGHT",
            "height",
            "padding",
            TestCategory::EdgeCase,
            expected,
            TestPriority::P0,
        ),
        contracts: vec![],
        steps,
    })
}

fn minimum(min_height: u64) -> TestStep {
    TestStep::EnsureMinHeight {
        description: "minimum".into(),
        min_height,
        password: "123457".into(),
        fee: "1:248".into(),
        to: address("height recipient").to_readable(),
    }
}

fn advance(blocks: u64) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: "relative".into(),
        blocks,
        password: "123457".into(),
        fee: "1:248".into(),
        to: address("height recipient").to_readable(),
    }
}

#[test]
fn reward_only_blocks_are_contiguous_and_both_goals_allow_noops() {
    let chain = Chain::new();
    let mut runner = TestRunner::new(&chain.sim.api_base);
    runner.set_legacy_height_transfers(false);
    let before = chain.balance("123457");
    let count = mining::MAX_ADVANCE_BLOCKS + 1;
    let result = run(
        &mut runner,
        vec![minimum(count), minimum(5), advance(0), advance(2)],
    );
    assert!(result.success, "{:?}", result.error_message);
    assert_eq!(
        result
            .steps
            .iter()
            .map(|s| s.block_height.unwrap())
            .collect::<Vec<_>>(),
        [count, count, count, count + 2]
    );
    assert_eq!(chain.balance("123457"), before);
    assert_eq!(chain.balance("height recipient"), "0");
    assert_eq!(
        chain.balance("height miner"),
        ((count + 2) * 100_000_000).to_string()
    );
    let mut prev = chain.get("block?height=0")["hash"].clone();
    for h in 1..=count + 2 {
        let block = chain.get(&format!("block?height={h}&include=tx_ids&unit=mei"));
        assert_eq!(block["height"], h);
        assert_eq!(block["prev_hash"], prev);
        assert_eq!(block["tx_count"], 0);
        assert_eq!(block["tx_ids"], json!([]));
        assert_eq!(block["reward"], "1");
        assert_eq!(block["miner"], address("height miner").to_readable());
        prev = block["hash"].clone();
    }
}

#[test]
fn malformed_oversized_and_stale_requests_do_not_move_the_tip() {
    let chain = Chain::new();
    let base = &chain.sim.api_base;
    assert_eq!(mining::advance_height(base, 0, 1).unwrap(), 1);
    for invalid in [
        "count=1",
        "start=1",
        "start=1&count=x",
        "start=1&count=0",
        "start=1&count=129",
        "start=0&count=1",
        "start=18446744073709551615&count=1",
    ] {
        let v = chain.request(&format!("test/advance?{invalid}"), true);
        assert_eq!(v["ret"], 1, "{invalid}: {v}");
        assert!(v["err"].is_string(), "{v}");
    }
    let mut runner = TestRunner::new(base);
    for goal in [advance(u64::MAX), minimum(u64::MAX)] {
        let result = run(&mut runner, vec![goal]);
        assert!(!result.success);
        assert!(result.steps[0].output.contains("height overflow"));
    }
    // Infrastructure failure is never a matching negative transaction.
    let result = run_case(
        &mut runner,
        vec![
            advance(u64::MAX),
            TestStep::Verify {
                description: "cannot mask a broken height advance".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("height overflow".into()),
                },
            },
        ],
        ExpectedOutcome::Failure,
    );
    assert!(!result.success);
    assert_eq!(result.steps.len(), 1);
    assert_eq!(chain.get("latest")["height"], 1);
}

#[test]
fn pending_payment_is_only_packed_by_an_explicit_mine() {
    for legacy in [false, true] {
        let chain = Chain::new();
        let base = &chain.sim.api_base;
        let mut runner = TestRunner::new(base);
        runner.set_legacy_height_transfers(legacy);
        let payment = TestStep::SubmitTransaction {
            description: "pending payment".into(),
            password: "123457".into(),
            fee: "1:248".into(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                json!({"to":address("height recipient").to_readable(),"zhu":7}),
            )],
        };
        let result = run(&mut runner, vec![payment, advance(3)]);
        assert!(!result.success);
        assert!(
            result.steps[1].output.contains("empty txpool"),
            "{:?}",
            result.error_message
        );
        let wrong_id = chain.request("test/mine?start=0&only_tx=wrong", true);
        assert_eq!(wrong_id["ret"], 1, "{wrong_id}");
        assert_eq!(mining::pool_pending_count(base).unwrap(), 1);
        assert_eq!(chain.get("latest")["height"], 0);
        assert_eq!(chain.balance("height recipient"), "0");
        let block = mining::mine_block(base).unwrap();
        assert_eq!(block.height, 1);
        assert_eq!(block.packed_txs, 1);
        assert_eq!(
            chain.get("block?height=1&include=tx_ids")["tx_ids"],
            json!(result.tx_ids)
        );
        assert_eq!(chain.balance("height recipient"), "7");
    }
}

#[test]
fn legacy_mode_moves_one_signed_transfer_per_block_then_switches_back() {
    let chain = Chain::new();
    let mut runner = TestRunner::new(&chain.sim.api_base);
    runner.set_legacy_height_transfers(true);
    let result = run(&mut runner, vec![minimum(2), advance(1)]);
    assert!(result.success, "{:?}", result.error_message);
    assert_eq!(chain.balance("height recipient"), "6");
    for h in 1..=3 {
        let block = chain.get(&format!("block?height={h}&include=tx_ids"));
        assert_eq!(block["tx_ids"].as_array().unwrap().len(), 1);
    }
    runner.set_legacy_height_transfers(false);
    let result = run(&mut runner, vec![advance(1)]);
    assert!(result.success, "{:?}", result.error_message);
    assert_eq!(chain.get("block?height=4")["tx_count"], 0);
    assert_eq!(chain.balance("height recipient"), "6");
}

#[test]
fn competing_batches_cannot_extend_the_same_parent_twice() {
    let chain = Chain::new();
    let base = &chain.sim.api_base;
    let results = std::thread::scope(|s| {
        let first = s.spawn(|| mining::advance_height(base, 0, 4));
        let second = mining::advance_height(base, 0, 4);
        [first.join().unwrap(), second]
    });
    assert_eq!(
        results.iter().filter(|r| **r == Ok(4)).count(),
        1,
        "{results:?}"
    );
    let err = results.iter().find_map(|r| r.as_ref().err()).unwrap();
    assert!(err.contains("height changed"), "{err}");
    assert_eq!(chain.get("latest")["height"], 4);
    assert_eq!(chain.balance("height miner"), "400000000");
}

#[test]
fn new_runner_obeys_the_process_height_mode() {
    let chain = Chain::new();
    let mut runner = TestRunner::new(&chain.sim.api_base);
    let result = run(&mut runner, vec![advance(1)]);
    assert!(result.success, "{:?}", result.error_message);
    let legacy = std::env::var("FULLNODETEST_LEGACY_HEIGHT").as_deref() == Ok("1");
    assert_eq!(chain.get("block?height=1")["tx_count"], u64::from(legacy));
    assert_eq!(
        chain.balance("height recipient"),
        if legacy { "1" } else { "0" }
    );
}
