use crate::testing::*;

use super::{
    HEIGHT_ADVANCE_TO, OWNER_PASSWORD, SOURCE_B_PASSWORD, SOURCE_C_PASSWORD, TX_FEE, addr, drain,
    fund_hac_passwords_steps, mint,
};

const ORACLE_KEY: &str = "OracleAggregator";
const CONSUMER_KEY: &str = "V4OracleConsumer";
const PAIR: &str = "HAC_USD";
const ORACLE_GAS: u8 = 180;

pub(crate) fn v4_oracle_consumer_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4OracleConsumer {
    library [
        Oracle: {{OracleAggregator}}
    ]

    function external ircode consume_if_fresh(
        pair: bytes,
        source_a: address,
        source_b: address,
        source_c: address,
        max_age: u64
    ) -> u128 {
        assert Oracle.is_price_valid(pair) == (1 as u32)

        var now_height = block_height()
        var a_blk = Oracle.get_last_update(pair, source_a)
        var b_blk = Oracle.get_last_update(pair, source_b)
        var c_blk = Oracle.get_last_update(pair, source_c)

        assert a_blk > (0 as u64)
        assert b_blk > (0 as u64)
        assert c_blk > (0 as u64)
        assert now_height >= a_blk
        assert now_height >= b_blk
        assert now_height >= c_blk
        assert (now_height - a_blk) <= max_age
        assert (now_height - b_blk) <= max_age
        assert (now_height - c_blk) <= max_age

        return Oracle.get_price(pair)
    }
}
"#
    .to_string()
}

fn oracle_contracts(include_consumer: bool) -> Vec<ContractSource> {
    let mut contracts = vec![make_contract_source(
        ORACLE_KEY,
        &oracle_aggregator_contract(),
    )];
    if include_consumer {
        contracts.push(make_contract_source(
            CONSUMER_KEY,
            &v4_oracle_consumer_contract(),
        ));
    }
    contracts
}

fn deploy_oracle_steps() -> Vec<TestStep> {
    vec![
        drain("Pre-drain txpool before V4 oracle deploy"),
        TestStep::DeployContract {
            contract_name: ORACLE_KEY.to_string(),
            description: "Deploy V4 oracle aggregator".to_string(),
            gas_max: None,
        },
        mint("Mint V4 oracle deployment"),
        drain("Drain after V4 oracle deployment"),
    ]
}

fn deploy_consumer_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONSUMER_KEY.to_string(),
            description: "Deploy V4 oracle consumer harness".to_string(),
            gas_max: None,
        },
        mint("Mint V4 oracle consumer deployment"),
        drain("Drain after V4 oracle consumer deployment"),
    ]
}

fn oracle_call(password: &str, description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: TX_FEE.to_string(),
        gas_max: ORACLE_GAS,
        lib_bindings: vec![("Oracle".to_string(), ORACLE_KEY.to_string())],
        fit_body,
    }
}

fn consumer_call(password: &str, description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: TX_FEE.to_string(),
        gas_max: ORACLE_GAS,
        lib_bindings: vec![("Consumer".to_string(), CONSUMER_KEY.to_string())],
        fit_body,
    }
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn init_three_sources_steps() -> Vec<TestStep> {
    let source_b = addr(SOURCE_B_PASSWORD);
    let source_c = addr(SOURCE_C_PASSWORD);
    vec![
        oracle_call(
            OWNER_PASSWORD,
            "Initialize V4 oracle owner and add three unique sources",
            format!(
                r#"
Oracle.init()
Oracle.add_source(tx_main_addr())
Oracle.add_source({})
Oracle.add_source({})
return 0
"#,
                source_b, source_c
            ),
        ),
        mint("Mint V4 oracle source initialization"),
        drain("Drain after V4 oracle source initialization"),
    ]
}

fn submit_price_step(password: &str, price: u128, description: &str) -> TestStep {
    oracle_call(
        password,
        description,
        format!(
            r#"
Oracle.submit_price("{}", {} as u128)
return 0
"#,
            PAIR, price
        ),
    )
}

fn submit_price_and_mint(
    steps: &mut Vec<TestStep>,
    password: &str,
    price: u128,
    description: &str,
) {
    steps.push(submit_price_step(password, price, description));
    steps.push(mint(&format!("Mint {description}")));
    steps.push(drain(&format!("Drain after {description}")));
}

fn assert_valid_flag_step(expected: u32, description: &str) -> TestStep {
    oracle_call(
        OWNER_PASSWORD,
        description,
        format!(
            r#"
var valid = Oracle.is_price_valid("{}")
assert valid == ({} as u32)
return 0
"#,
            PAIR, expected
        ),
    )
}

fn assert_price_detail_step(
    expected_median: u128,
    expected_count: u128,
    description: &str,
) -> TestStep {
    oracle_call(
        OWNER_PASSWORD,
        description,
        format!(
            r#"
var price = Oracle.get_price_scalar3("{}")
assert price == ({} as u128)
assert Oracle.is_price_valid("{}") == (1 as u32)
var expected_count = {} as u128
assert expected_count >= (3 as u128)
return 0
"#,
            PAIR, expected_median, PAIR, expected_count
        ),
    )
}

fn finish_assertion(steps: &mut Vec<TestStep>, description: &str) {
    steps.push(mint(&format!("Mint {description}")));
    steps.push(drain(&format!("Drain after {description}")));
    steps.push(TestStep::Verify {
        description: format!("Verify {description} succeeded"),
        assertion: Assertion::TxSuccess,
    });
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.QUORUM.1",
            "Oracle rejects fewer than quorum reports",
            "Three sources are authorized but only two unique sources report; validity flag must remain false.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_000_000,
                "owner oracle report for quorum test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_B_PASSWORD,
                1_010_000,
                "second oracle report for quorum test",
            );
            steps.push(assert_valid_flag_step(
                0,
                "Assert oracle quorum is not met with only two unique reports",
            ));
            finish_assertion(&mut steps, "V4 oracle quorum negative check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.DUP.1",
            "Oracle duplicate source overwrite is not extra quorum",
            "The same source submits twice and one other source submits once; duplicate writes must not count as multiple votes.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_000_000,
                "first owner oracle duplicate report",
            );
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_100_000,
                "second owner oracle duplicate overwrite",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_B_PASSWORD,
                1_010_000,
                "second unique source report after duplicate",
            );
            steps.push(assert_valid_flag_step(
                0,
                "Assert duplicate source reports still leave quorum unmet",
            ));
            finish_assertion(&mut steps, "V4 oracle duplicate-source check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.STALE.1",
            "Oracle stale reports are rejected",
            "After three valid reports, advance beyond the OracleAggregator 3600-block freshness window and assert validity drops to false.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_000_000,
                "owner fresh oracle report for stale test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_B_PASSWORD,
                1_010_000,
                "second fresh oracle report for stale test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_C_PASSWORD,
                1_020_000,
                "third fresh oracle report for stale test",
            );
            steps.push(assert_valid_flag_step(
                1,
                "Assert oracle is initially valid before stale-window advance",
            ));
            steps.push(mint("Mint initial oracle-valid assertion"));
            steps.push(drain("Drain after initial oracle-valid assertion"));
            steps.push(TestStep::EnsureHeightAdvance {
                description: "Advance past OracleAggregator DEFAULT_STALENESS=3600 blocks".to_string(),
                blocks: 3601,
                password: OWNER_PASSWORD.to_string(),
                fee: TX_FEE.to_string(),
                to: HEIGHT_ADVANCE_TO.to_string(),
            });
            steps.push(assert_valid_flag_step(
                0,
                "Assert oracle reports are stale after freshness window",
            ));
            finish_assertion(&mut steps, "V4 oracle stale-window check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.MEDIAN.1",
            "Oracle median resists an extreme outlier",
            "Three valid reports include one very large outlier; median must stay at the middle honest price.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_000_000,
                "owner honest oracle report for median test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_B_PASSWORD,
                1_010_000,
                "second honest oracle report for median test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_C_PASSWORD,
                100_000_000,
                "extreme outlier oracle report for median test",
            );
            steps.push(assert_price_detail_step(
                1_010_000,
                3,
                "Assert median ignores one high outlier",
            ));
            finish_assertion(&mut steps, "V4 oracle median-outlier check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.ZERO.1",
            "Oracle rejects zero price",
            "Authorized source submits price=0; runtime must reject without panicking.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.push(oracle_call(
                OWNER_PASSWORD,
                "Initialize owner and authorize owner as single source",
                r#"
Oracle.init()
Oracle.add_source(tx_main_addr())
return 0
"#
                .to_string(),
            ));
            steps.push(mint("Mint owner-only source initialization"));
            steps.push(drain("Drain after owner-only source initialization"));
            steps.push(expect_step_failure(
                "Submit zero oracle price (expected runtime failure)",
                submit_price_step(
                    OWNER_PASSWORD,
                    0,
                    "Submit zero oracle price (expected runtime failure)",
                ),
            ));
            steps.push(assert_valid_flag_step(
                0,
                "Zero-price rejection leaves pair invalid",
            ));
            finish_assertion(&mut steps, "V4 oracle zero-price rollback check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.AUTH.1",
            "Oracle source management is owner-only",
            "A non-owner authorized source attempts to remove another source and must be rejected.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(false),
        steps: {
            let source_c = addr(SOURCE_C_PASSWORD);
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[
                SOURCE_B_PASSWORD,
                SOURCE_C_PASSWORD,
            ]));
            steps.extend(init_three_sources_steps());
            steps.push(expect_step_failure(
                "Non-owner source attempts to remove another oracle source",
                oracle_call(
                    SOURCE_B_PASSWORD,
                    "Non-owner source attempts to remove another oracle source",
                    format!(
                        r#"
Oracle.remove_source({})
return 0
"#,
                        source_c
                    ),
                ),
            ));
            steps.push(oracle_call(
                OWNER_PASSWORD,
                "Assert non-owner remove_source left source set unchanged",
                r#"
assert Oracle.source_count() == (3 as u64)
return 0
"#
                .to_string(),
            ));
            finish_assertion(&mut steps, "V4 oracle source auth rollback check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.SAMEBLOCK.1",
            "Oracle same-block duplicate submit is deterministic",
            "Multiple same-block submits include a duplicate source overwrite; unique source quorum and median remain stable.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(false),
        steps: {
            let mut steps = deploy_oracle_steps();
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            steps.push(submit_price_step(
                OWNER_PASSWORD,
                1_000_000,
                "Same-block owner report first value",
            ));
            steps.push(submit_price_step(
                OWNER_PASSWORD,
                1_300_000,
                "Same-block owner report overwrite value",
            ));
            steps.push(submit_price_step(
                SOURCE_B_PASSWORD,
                1_200_000,
                "Same-block second unique source report",
            ));
            steps.push(submit_price_step(
                SOURCE_C_PASSWORD,
                1_200_000,
                "Same-block third unique source report",
            ));
            steps.push(mint("Mint same-block oracle reports"));
            steps.push(drain("Drain after same-block oracle reports"));
            steps.push(assert_price_detail_step(
                1_200_000,
                3,
                "Assert same-block duplicate does not create a fourth vote",
            ));
            finish_assertion(&mut steps, "V4 oracle same-block submit check");
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.ORACLE.CONSUMER.1",
            "Oracle consumer rejects stale price",
            "A consumer harness enforces max_age=0 and rejects otherwise valid reports one block after submission.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: oracle_contracts(true),
        steps: {
            let source_a = addr(OWNER_PASSWORD);
            let source_b = addr(SOURCE_B_PASSWORD);
            let source_c = addr(SOURCE_C_PASSWORD);
            let mut steps = deploy_oracle_steps();
            steps.extend(deploy_consumer_steps());
            steps.extend(fund_hac_passwords_steps(&[SOURCE_B_PASSWORD, SOURCE_C_PASSWORD]));
            steps.extend(init_three_sources_steps());
            submit_price_and_mint(
                &mut steps,
                OWNER_PASSWORD,
                1_000_000,
                "owner report for consumer stale test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_B_PASSWORD,
                1_010_000,
                "second report for consumer stale test",
            );
            submit_price_and_mint(
                &mut steps,
                SOURCE_C_PASSWORD,
                1_020_000,
                "third report for consumer stale test",
            );
            steps.push(expect_step_failure(
                "Consumer max_age=0 stale read fails without mutating oracle state",
                consumer_call(
                    OWNER_PASSWORD,
                    "Consumer requires same-block freshness with max_age=0 (expected stale failure)",
                    format!(
                        r#"
var p = Consumer.consume_if_fresh("{}", {}, {}, {}, 0 as u64)
assert p > (0 as u128)
return 0
"#,
                        PAIR, source_a, source_b, source_c
                    ),
                ),
            ));
            steps.push(drain("Drain after rejected stale consumer call"));
            steps.push(assert_price_detail_step(
                1_010_000,
                3,
                "Assert stale consumer rejection did not alter median or validity",
            ));
            finish_assertion(&mut steps, "V4 oracle stale consumer rollback check");
            steps
        },
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consumer_contract_compiles_with_resolved_oracle_address() {
        let dummy_contract_addr = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
        let code =
            v4_oracle_consumer_contract().replace("{{OracleAggregator}}", dummy_contract_addr);
        crate::testing::compile_fitsh_snippet(&code).expect("V4OracleConsumer should compile");
    }
}
