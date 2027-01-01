use crate::testing::*;

pub const TEMPLATE_IDS: [&str; 6] = [
    "V4.ASSERT.BALANCE.CONSERVATION.1",
    "V4.ASSERT.SHARE.ACCOUNTING.1",
    "V4.ASSERT.DEBT.COLLATERAL.1",
    "V4.ASSERT.ORACLE.1",
    "V4.ASSERT.ROLLBACK.1",
    "V4.ASSERT.SAMEBLOCK.ORDERING.1",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryExpectation {
    pub label: String,
    pub contract_key: String,
    pub function: String,
    pub params: String,
    pub expected: String,
}

impl QueryExpectation {
    pub fn new(
        label: impl Into<String>,
        contract_key: impl Into<String>,
        function: impl Into<String>,
        params: impl Into<String>,
        expected: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            contract_key: contract_key.into(),
            function: function.into(),
            params: params.into(),
            expected: expected.into(),
        }
    }
}

pub fn sandbox_equals_steps(query: &QueryExpectation) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!(
                "Query {}.{} for {}",
                query.contract_key, query.function, query.label
            ),
            contract_key: query.contract_key.clone(),
            function: query.function.clone(),
            params: query.params.clone(),
        },
        TestStep::Verify {
            description: format!("Verify {} == {}", query.label, query.expected),
            assertion: Assertion::ReturnEquals {
                expected: query.expected.clone(),
            },
        },
    ]
}

pub fn recent_txs_mined_step(
    count: usize,
    same_block: bool,
    description: impl Into<String>,
) -> TestStep {
    TestStep::Verify {
        description: description.into(),
        assertion: Assertion::RecentTxsMined { count, same_block },
    }
}

pub fn recent_txs_in_block_order_step(count: usize, description: impl Into<String>) -> TestStep {
    TestStep::Verify {
        description: description.into(),
        assertion: Assertion::RecentTxsInBlockOrder {
            count,
            block_height: None,
        },
    }
}

const ASSERT_PROBE: &str = "V4AssertProbe";
const ASSERT_PWD: &str = "123457";
const ASSERT_FEE: &str = "1:248";
const ASSERT_GAS: u8 = 128;

pub(super) fn assertion_probe_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4AssertProbe {
    const PRECISION = 10000

    abstract PayableHAC(from_addr: address, hacash: bytes) {
        var mode = memory_get("accept_hac")
        assert mode is not nil
        memory_put("accept_hac", nil)
        var zhu = hac_to_zhu(hacash) as u128
        self.save_u128("received_hac", self.load_u128("received_hac") + zhu)
        return 0
    }

    function external prepare_accept_hac() -> u32 {
        memory_put("accept_hac", 1)
        return 0
    }

    function external seed_shares() -> u32 {
        self.save_u128("alice_shares", 300000000 as u128)
        self.save_u128("bob_shares", 190000000 as u128)
        self.save_u128("fee_shares", 10000000 as u128)
        self.save_u128("total_shares", 500000000 as u128)
        self.save_u128("total_assets", 505000000 as u128)
        return 0
    }

    function external seed_debt() -> u32 {
        self.save_u128("principal", 700000 as u128)
        self.save_u128("interest", 3000 as u128)
        self.save_u128("collateral", 1500000 as u128)
        self.save_u128("health", 12000 as u128)
        self.save_u128("bad_debt", 0 as u128)
        return 0
    }

    function external seed_oracle() -> u32 {
        self.save_u128("price_a", 999000 as u128)
        self.save_u128("price_b", 1000000 as u128)
        self.save_u128("price_c", 1001000 as u128)
        self.save_u128("round", 42 as u128)
        self.save_u128("quorum", 3 as u128)
        return 0
    }

    function external write_then_fail() -> u32 {
        self.save_u128("rollback_marker", 777 as u128)
        throw 7701
    }

    function external append_a() -> u32 {
        return self.append_order(1 as u128)
    }

    function external append_b() -> u32 {
        return self.append_order(2 as u128)
    }

    function append_order(v: u128) -> u32 {
        var seq = self.load_u128("order_sequence")
        self.save_u128("order_sequence", seq * (10 as u128) + v)
        return 0
    }

    function external ircode get_received_hac() -> u128 {
        return self.load_u128("received_hac")
    }

    function external ircode get_total_shares() -> u128 {
        return self.load_u128("total_shares")
    }

    function external ircode get_total_assets() -> u128 {
        return self.load_u128("total_assets")
    }

    function external ircode get_share_price() -> u128 {
        return self.load_u128("total_assets") * (PRECISION as u128) / self.load_u128("total_shares")
    }

    function external ircode check_share_accounting() -> u64 {
        var total = self.load_u128("total_shares")
        var users = self.load_u128("alice_shares") + self.load_u128("bob_shares") + self.load_u128("fee_shares")
        if total != users { return 10 }
        if self.get_share_price() != (10100 as u128) { return 11 }
        return 1
    }

    function external ircode get_principal() -> u128 {
        return self.load_u128("principal")
    }

    function external ircode get_interest() -> u128 {
        return self.load_u128("interest")
    }

    function external ircode get_debt() -> u128 {
        return self.load_u128("principal") + self.load_u128("interest")
    }

    function external ircode get_collateral() -> u128 {
        return self.load_u128("collateral")
    }

    function external ircode get_health_factor() -> u128 {
        return self.load_u128("health")
    }

    function external ircode get_bad_debt() -> u128 {
        return self.load_u128("bad_debt")
    }

    function external ircode check_debt_collateral() -> u64 {
        if self.get_debt() != (703000 as u128) { return 20 }
        if self.get_collateral() != (1500000 as u128) { return 21 }
        if self.get_health_factor() <= (10000 as u128) { return 22 }
        if self.get_bad_debt() != (0 as u128) { return 23 }
        return 1
    }

    function external ircode get_price() -> u128 {
        return self.load_u128("price_b")
    }

    function external ircode get_round() -> u128 {
        return self.load_u128("round")
    }

    function external ircode get_quorum_count() -> u128 {
        return self.load_u128("quorum")
    }

    function external ircode check_oracle() -> u64 {
        if self.load_u128("price_a") >= self.load_u128("price_b") { return 30 }
        if self.load_u128("price_b") >= self.load_u128("price_c") { return 31 }
        if self.get_price() != (1000000 as u128) { return 32 }
        if self.get_quorum_count() != (3 as u128) { return 33 }
        return 1
    }

    function external ircode get_rollback_marker() -> u128 {
        return self.load_u128("rollback_marker")
    }

    function external ircode get_sequence() -> u128 {
        return self.load_u128("order_sequence")
    }

    function load_u128(key: bytes) -> u128 {
        var val = storage_load(key)
        if val is nil {
            return 0
        }
        return val as u128
    }

    function save_u128(key: bytes, value: u128) -> u32 {
        if value > 0 {
            var old = storage_load(key)
            if old is nil {
                storage_new(key, value as bytes, 100)
            } else {
                storage_edit(key, value as bytes)
            }
        } else {
            var old2 = storage_load(key)
            if old2 is not nil {
                storage_del(key)
            }
        }
        return 0
    }
}
"#
    .to_string()
}

fn assertion_contracts() -> Vec<ContractSource> {
    vec![make_contract_source(
        ASSERT_PROBE,
        &assertion_probe_contract(),
    )]
}

fn register_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    steps: Vec<TestStep>,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: assertion_contracts(),
        steps,
    }));
}

fn deploy_probe_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: ASSERT_PROBE.to_string(),
            description: "Deploy V4 assertion probe".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint assertion probe deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after assertion probe deployment".to_string(),
        },
    ]
}

fn call_probe(description: &str, fit_body: impl Into<String>) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: ASSERT_PWD.to_string(),
        fee: ASSERT_FEE.to_string(),
        gas_max: ASSERT_GAS,
        lib_bindings: vec![("P".to_string(), ASSERT_PROBE.to_string())],
        fit_body: fit_body.into(),
    }
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn drain(description: &str) -> TestStep {
    TestStep::MintBlockDrain {
        description: description.to_string(),
    }
}

fn verify_tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn sandbox_query(function: &str, params: &str, description: &str) -> TestStep {
    TestStep::SandboxCall {
        description: description.to_string(),
        contract_key: ASSERT_PROBE.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn verify_return(description: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn balance(address: &str, asset: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {} {} balance", address, asset),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn expect_step_failure(
    description: &str,
    step: TestStep,
    error_contains: Option<&str>,
) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(str::to_string),
        step: Box::new(step),
    }
}

pub fn register(registry: &mut TestRegistry) {
    register_balance_conservation_example(registry);
    register_share_accounting_example(registry);
    register_debt_collateral_example(registry);
    register_oracle_example(registry);
    register_rollback_example(registry);
    register_same_block_ordering_example(registry);
}

fn register_balance_conservation_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(call_probe(
        "Deposit HAC into probe and record received amount",
        r#"
var probe = address_ptr(1)
P.prepare_accept_hac()
transfer_hac_to(probe, zhu_to_hac(1000000 as u64))
return 0
"#,
    ));
    steps.push(mint("Mint balance conservation deposit"));
    steps.push(verify_tx_success("Balance conservation deposit succeeded"));
    steps.push(sandbox_query(
        "get_received_hac",
        "",
        "Query probe recorded HAC",
    ));
    steps.push(verify_return(
        "Probe recorded exactly 1,000,000 zhu",
        1_000_000,
    ));
    steps.push(balance("{{V4AssertProbe}}", "hac", "1:246"));

    register_case(
        registry,
        TEMPLATE_IDS[0],
        "Balance conservation assertions",
        "Deposits HAC into a probe and verifies contract balance plus internal received-HAC accounting.",
        steps,
    );
}

fn register_share_accounting_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(call_probe(
        "Seed share accounting state",
        "P.seed_shares()\nreturn 0",
    ));
    steps.push(mint("Mint share accounting seed"));
    steps.push(verify_tx_success("Share accounting seed succeeded"));
    steps.extend(sandbox_equals_steps(&QueryExpectation::new(
        "total shares",
        ASSERT_PROBE,
        "get_total_shares",
        "",
        "500000000",
    )));
    steps.extend(sandbox_equals_steps(&QueryExpectation::new(
        "total assets",
        ASSERT_PROBE,
        "get_total_assets",
        "",
        "505000000",
    )));
    steps.extend(sandbox_equals_steps(&QueryExpectation::new(
        "share price",
        ASSERT_PROBE,
        "get_share_price",
        "",
        "10100",
    )));
    steps.extend(sandbox_equals_steps(&QueryExpectation::new(
        "share invariant",
        ASSERT_PROBE,
        "check_share_accounting",
        "",
        "1",
    )));

    register_case(
        registry,
        TEMPLATE_IDS[1],
        "Share accounting assertions",
        "Seeds a vault-like share ledger and verifies total shares, total assets, share price, and fee/user share conservation.",
        steps,
    );
}

fn register_debt_collateral_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(call_probe(
        "Seed debt/collateral state",
        "P.seed_debt()\nreturn 0",
    ));
    steps.push(mint("Mint debt/collateral seed"));
    steps.push(verify_tx_success("Debt/collateral seed succeeded"));
    for query in [
        QueryExpectation::new("principal", ASSERT_PROBE, "get_principal", "", "700000"),
        QueryExpectation::new("interest", ASSERT_PROBE, "get_interest", "", "3000"),
        QueryExpectation::new("total debt", ASSERT_PROBE, "get_debt", "", "703000"),
        QueryExpectation::new("collateral", ASSERT_PROBE, "get_collateral", "", "1500000"),
        QueryExpectation::new(
            "health factor",
            ASSERT_PROBE,
            "get_health_factor",
            "",
            "12000",
        ),
        QueryExpectation::new("bad debt", ASSERT_PROBE, "get_bad_debt", "", "0"),
        QueryExpectation::new(
            "debt invariant",
            ASSERT_PROBE,
            "check_debt_collateral",
            "",
            "1",
        ),
    ] {
        steps.extend(sandbox_equals_steps(&query));
    }

    register_case(
        registry,
        TEMPLATE_IDS[2],
        "Debt and collateral assertions",
        "Seeds a lending-like position and verifies debt composition, collateral, health factor, and no-bad-debt invariants.",
        steps,
    );
}

fn register_oracle_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(call_probe(
        "Seed oracle quorum state",
        "P.seed_oracle()\nreturn 0",
    ));
    steps.push(mint("Mint oracle seed"));
    steps.push(verify_tx_success("Oracle seed succeeded"));
    for query in [
        QueryExpectation::new("current price", ASSERT_PROBE, "get_price", "", "1000000"),
        QueryExpectation::new("round", ASSERT_PROBE, "get_round", "", "42"),
        QueryExpectation::new("quorum", ASSERT_PROBE, "get_quorum_count", "", "3"),
        QueryExpectation::new("oracle invariant", ASSERT_PROBE, "check_oracle", "", "1"),
    ] {
        steps.extend(sandbox_equals_steps(&query));
    }

    register_case(
        registry,
        TEMPLATE_IDS[3],
        "Oracle assertions",
        "Seeds ordered oracle samples and verifies median price, round, quorum, and sample ordering invariants.",
        steps,
    );
}

fn register_rollback_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(expect_step_failure(
        "Write marker then throw; runner must preserve rollback semantics",
        call_probe(
            "Write rollback marker and fail",
            "P.write_then_fail()\nreturn 0",
        ),
        Some("7701"),
    ));
    steps.push(drain("Drain after rejected rollback probe"));
    steps.push(sandbox_query(
        "get_rollback_marker",
        "",
        "Query rollback marker after failed write",
    ));
    steps.push(verify_return("Rollback marker stayed absent", 0));

    register_case(
        registry,
        TEMPLATE_IDS[4],
        "Rollback assertions",
        "Executes a write-then-throw call and verifies storage remains unchanged after the expected failure.",
        steps,
    );
}

fn register_same_block_ordering_example(registry: &mut TestRegistry) {
    let mut steps = deploy_probe_steps();
    steps.push(call_probe(
        "Submit same-block append A",
        "P.append_a()\nreturn 0",
    ));
    steps.push(verify_tx_success("Append A submitted"));
    steps.push(call_probe(
        "Submit same-block append B",
        "P.append_b()\nreturn 0",
    ));
    steps.push(verify_tx_success("Append B submitted"));
    steps.push(mint("Mint same-block ordering batch"));
    steps.push(recent_txs_mined_step(
        2,
        true,
        "Verify same-block append calls have mined receipts",
    ));
    steps.push(recent_txs_in_block_order_step(
        2,
        "Verify same-block append calls follow block order",
    ));
    steps.push(drain("Drain after same-block ordering batch"));
    steps.push(sandbox_query(
        "get_sequence",
        "",
        "Query same-block sequence",
    ));
    steps.push(verify_return(
        "Same-block sequence follows submit order",
        12,
    ));

    register_case(
        registry,
        TEMPLATE_IDS[5],
        "Same-block ordering assertions",
        "Submits two state-changing calls before one mint and verifies the final sequence reflects deterministic block order.",
        steps,
    );
}
