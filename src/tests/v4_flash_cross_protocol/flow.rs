use crate::testing::diamonds;
use crate::testing::*;

const GAS_AMM: u8 = 160;
const GAS_LEND: u8 = 160;
const GAS_FLASH: u8 = 255;
const FEE: &str = "1:248";

const DEADLINE: u64 = 999_999;
const AMM_SAT: u64 = 1_000;
const AMM_ZHU: u64 = 100_000_000;

const FLASH_LP_ZHU: u64 = 1_000_000_000;
const FLASH_BORROW_ZHU: u64 = 100_000_000;
const FLASH_FEE_ZHU: u64 = 90_000;
const FLASH_REPAY_ZHU: u64 = FLASH_BORROW_ZHU + FLASH_FEE_ZHU;
const FLASH_POST_SETTLE_TOTAL_ZHU: u64 = FLASH_LP_ZHU - FLASH_BORROW_ZHU + FLASH_FEE_ZHU;

const FLASH_BORROW_SMALL_ZHU: u64 = 50_000_000;
const FLASH_FEE_SMALL_ZHU: u64 = 45_000;
const FLASH_REPAY_SMALL_ZHU: u64 = FLASH_BORROW_SMALL_ZHU + FLASH_FEE_SMALL_ZHU;

const LEND_LP_ZHU: u64 = 1_000_000_000;
const LEND_BORROW_ZHU: u64 = 100_000_000;
const LEND_OVER_LIMIT_BORROW_ZHU: u64 = 700_000_000;
const OVER_REPAY_EXTRA_ZHU: u64 = 100_000;

fn lending_pool_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn reenter_borrower_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract FlashReenterBorrower {
    library [
        Pool: {{FlashLoanPool}}
    ]

    abstract PayableHAC(from_addr: address, amount: bytes) {
        var v = storage_load("entered")
        if v is nil {
            storage_new("entered", 1 as u64, 100)
        } else {
            storage_edit("entered", ((v as u64) + 1) as bytes)
        }
        Pool:flash_loan(1 as u64)
        return 0
    }

    abstract PermitHAC(to_addr: address, amount: bytes) {
        return 0
    }

    function external ircode entered() -> u64 {
        var v = storage_load("entered")
        if v is nil {
            return 0
        }
        return v as u64
    }
}
"#
    .to_string()
}

fn metadata(id: &str, name: &str, description: &str) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security())
}

fn deploy_step(contract_name: &str) -> TestStep {
    TestStep::DeployContract {
        contract_name: contract_name.to_string(),
        description: format!("Deploy {}", contract_name),
        gas_max: None,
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

fn verify_tx_failure(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxFailure {
            error_contains: None,
        },
    }
}

fn verify_eq(description: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn verify_contains(description: &str, substring: impl ToString) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnContains {
            substring: substring.to_string(),
        },
    }
}

fn sandbox(contract_key: &str, function: &str, params: &str, description: &str) -> TestStep {
    TestStep::SandboxCall {
        description: description.to_string(),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn call_fitsh(
    description: &str,
    gas_max: u8,
    lib_bindings: Vec<(&str, &str)>,
    fit_body: String,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: "123457".to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: lib_bindings
            .into_iter()
            .map(|(lib, key)| (lib.to_string(), key.to_string()))
            .collect(),
        fit_body,
    }
}

fn expect_step_failure(
    description: &str,
    step: TestStep,
    error_contains: Option<&str>,
) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(|s| s.to_string()),
        step: Box::new(step),
    }
}

fn deploy_flash_pool_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        deploy_step(contract_name),
        mint(&format!("Mint {} deploy", contract_name)),
        drain(&format!("Drain after {} deploy", contract_name)),
    ]
}

fn deploy_amm_steps() -> Vec<TestStep> {
    vec![
        deploy_step("HacSatAMM"),
        mint("Mint AMM deploy"),
        drain("Drain after AMM deploy"),
    ]
}

fn deploy_lending_steps() -> Vec<TestStep> {
    vec![
        deploy_step("LendingPool"),
        mint("Mint lending deploy"),
        drain("Drain after lending deploy"),
    ]
}

fn fund_flash_pool_step(contract_key: &str, amount_zhu: u64) -> TestStep {
    call_fitsh(
        &format!("Fund {} with HAC liquidity", contract_key),
        GAS_FLASH,
        vec![("Pool", contract_key)],
        format!(
            r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
            amount_zhu
        ),
    )
}

fn fund_amm_step() -> TestStep {
    call_fitsh(
        "Fund AMM with 1000 SAT + 1 HAC",
        GAS_AMM,
        vec![("HacSwap", "HacSatAMM")],
        format!(
            r#"
var sat = {} as u64
var max_zhu = {} as u128
var zhu = HacSwap.prepare(sat, max_zhu, {} as u64)
var amm = address_ptr(1)
transfer_hac_to(amm, zhu_to_hac(zhu))
transfer_sat_to(amm, sat)
return 0
"#,
            AMM_SAT, AMM_ZHU, DEADLINE
        ),
    )
}

fn fund_lending_step() -> TestStep {
    call_fitsh(
        "Fund LendingPool with HAC liquidity",
        GAS_LEND,
        vec![("LendingPool", "LendingPool")],
        format!(
            r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
            LEND_LP_ZHU
        ),
    )
}

fn transfer_hacd_to_lending_step() -> TestStep {
    TestStep::TransferHACD {
        description: "Deposit HACD collateral into LendingPool".to_string(),
        password: "123457".to_string(),
        fee: FEE.to_string(),
        contract_address: "{{LendingPool}}".to_string(),
        diamond_name: diamonds::next().to_string(),
        amount: 1,
    }
}

fn mint_and_verify_success(description: &str) -> Vec<TestStep> {
    vec![
        mint(description),
        verify_tx_success(&format!("{} succeeded", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn flash_state_assertions(
    contract_key: &str,
    expected_total_hac: u64,
    expected_fees: u64,
) -> Vec<TestStep> {
    vec![
        sandbox(
            contract_key,
            "total_hac",
            "",
            &format!("Query {} total_hac", contract_key),
        ),
        verify_eq(
            &format!("{} total_hac matches", contract_key),
            expected_total_hac,
        ),
        sandbox(
            contract_key,
            "accumulated_fees",
            "",
            &format!("Query {} accumulated_fees", contract_key),
        ),
        verify_eq(
            &format!("{} accumulated_fees matches", contract_key),
            expected_fees,
        ),
    ]
}

fn rollback_assertions(contract_key: &str) -> Vec<TestStep> {
    flash_state_assertions(contract_key, FLASH_LP_ZHU, 0)
}

fn amm_initial_reserve_assertions() -> Vec<TestStep> {
    vec![
        sandbox(
            "HacSatAMM",
            "total",
            "",
            "Query AMM reserves after failed cross-protocol tx",
        ),
        verify_contains("AMM SAT reserve rolled back to initial value", AMM_SAT),
        verify_contains("AMM HAC reserve rolled back to initial value", AMM_ZHU),
    ]
}

fn register_cross_protocol(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_flash_pool_steps("FlashLoanPool"));
    steps.extend(deploy_amm_steps());
    steps.extend(deploy_lending_steps());

    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(fund_amm_step());
    steps.extend(mint_and_verify_success("Mint AMM funding"));
    steps.push(fund_lending_step());
    steps.extend(mint_and_verify_success("Mint lending funding"));
    steps.push(transfer_hacd_to_lending_step());
    steps.extend(mint_and_verify_success("Mint lending HACD collateral"));

    steps.push(call_fitsh(
        "Flash loan -> AMM buy/sell -> Lending borrow/repay -> flash repay",
        GAS_FLASH,
        vec![
            ("Flash", "FlashLoanPool"),
            ("HacSwap", "HacSatAMM"),
            ("LendingPool", "LendingPool"),
        ],
        format!(
            r#"
var amount = {} as u64
var flash_pool = address_ptr(1)
var amm = address_ptr(2)
var lending = address_ptr(3)
var _loan = Flash.flash_loan(amount)
transfer_hac_from(flash_pool, zhu_to_hac(amount))

var buy_sat = 100 as u64
var buy_zhu = HacSwap.buy(buy_sat, 100000000 as u64, {} as u64)
assert buy_zhu > 0
transfer_hac_to(amm, zhu_to_hac(buy_zhu))
transfer_sat_from(amm, buy_sat)

var sell_sat = 50 as u64
var sell_zhu = HacSwap.sell(sell_sat, 1000 as u64, {} as u64)
assert sell_zhu > 0
transfer_sat_to(amm, sell_sat)
transfer_hac_from(amm, zhu_to_hac(sell_zhu))

LendingPool.prepare_borrow({} as u64)
transfer_hac_from(lending, zhu_to_hac({} as u64))
LendingPool.prepare_repay({} as u64)
transfer_hac_to(lending, zhu_to_hac({} as u64))

transfer_hac_to(flash_pool, zhu_to_hac({} as u64))
Flash.settle_flash_loan()
return 0
"#,
            FLASH_BORROW_ZHU,
            DEADLINE,
            DEADLINE,
            LEND_BORROW_ZHU,
            LEND_BORROW_ZHU,
            LEND_BORROW_ZHU,
            LEND_BORROW_ZHU,
            FLASH_REPAY_ZHU
        ),
    ));
    steps.extend(mint_and_verify_success("Mint cross-protocol flash tx"));
    steps.extend(flash_state_assertions(
        "FlashLoanPool",
        FLASH_POST_SETTLE_TOTAL_ZHU,
        FLASH_FEE_ZHU,
    ));
    steps.push(sandbox(
        "HacSatAMM",
        "total",
        "",
        "Query AMM total after buy/sell path",
    ));
    steps.push(verify_contains(
        "AMM SAT reserve reflects buy then sell path",
        "950",
    ));
    steps.push(sandbox(
        "LendingPool",
        "get_total_borrowed",
        "",
        "Query lending borrowed after same-tx repay",
    ));
    steps.push(verify_eq("Lending borrowed rolled back to zero debt", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.CROSS.PROTOCOL",
            "FlashLoan cross-protocol flow",
            "FULLNODE_TX flash loan composes with AMM and LendingPool, then verifies protocol state.",
        ),
        contracts: vec![
            make_contract_source("FlashLoanPool", &flash_loan_pool_contract()),
            make_contract_source("HacSatAMM", &amm_contract()),
            make_contract_source("LendingPool", &lending_pool_contract()),
        ],
        steps,
    }));
}

fn register_cross_protocol_failure_rollback(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_flash_pool_steps("FlashLoanPool"));
    steps.extend(deploy_amm_steps());
    steps.extend(deploy_lending_steps());

    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(fund_amm_step());
    steps.extend(mint_and_verify_success("Mint AMM funding"));
    steps.push(fund_lending_step());
    steps.extend(mint_and_verify_success("Mint lending funding"));
    steps.push(transfer_hacd_to_lending_step());
    steps.extend(mint_and_verify_success("Mint lending HACD collateral"));

    steps.push(expect_step_failure(
        "Cross-protocol over-limit borrow is rejected before rollback checks",
        call_fitsh(
            "Flash loan and AMM swap then fail Lending borrow over collateral limit",
            GAS_FLASH,
            vec![
                ("Flash", "FlashLoanPool"),
                ("HacSwap", "HacSatAMM"),
                ("LendingPool", "LendingPool"),
            ],
            format!(
                r#"
var amount = {} as u64
var flash_pool = address_ptr(1)
var amm = address_ptr(2)
Flash.flash_loan(amount)
transfer_hac_from(flash_pool, zhu_to_hac(amount))

var buy_sat = 100 as u64
var buy_zhu = HacSwap.buy(buy_sat, 100000000 as u64, {} as u64)
assert buy_zhu > 0
transfer_hac_to(amm, zhu_to_hac(buy_zhu))
transfer_sat_from(amm, buy_sat)

LendingPool.prepare_borrow({} as u64)

transfer_hac_to(flash_pool, zhu_to_hac({} as u64))
Flash.settle_flash_loan()
return 0
"#,
                FLASH_BORROW_ZHU, DEADLINE, LEND_OVER_LIMIT_BORROW_ZHU, FLASH_REPAY_ZHU
            ),
        ),
        None,
    ));
    steps.push(verify_tx_failure(
        "Over-limit lending borrow fails the whole cross-protocol tx",
    ));
    steps.push(drain("Drain after cross-protocol admission failure"));
    steps.extend(rollback_assertions("FlashLoanPool"));
    steps.extend(amm_initial_reserve_assertions());
    steps.push(sandbox(
        "LendingPool",
        "get_total_borrowed",
        "",
        "Query lending borrowed after failed cross-protocol tx",
    ));
    steps.push(verify_eq("Lending borrowed remains zero after rollback", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FL.CROSS.2",
            "FlashLoan cross-protocol failure rollback",
            "FULLNODE_TX flash loan -> AMM swap -> over-limit Lending borrow must fail atomically with no Flash/AMM/Lending dirty state.",
        ),
        contracts: vec![
            make_contract_source("FlashLoanPool", &flash_loan_pool_contract()),
            make_contract_source("HacSatAMM", &amm_contract()),
            make_contract_source("LendingPool", &lending_pool_contract()),
        ],
        steps,
    }));
}

fn register_nested_same_pool(registry: &mut TestRegistry) {
    let mut steps = deploy_flash_pool_steps("FlashLoanPool");
    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(expect_step_failure(
        "Same-pool nested flash loan is rejected before settlement",
        call_fitsh(
            "Attempt nested flash loans from the same pool before first settlement",
            GAS_FLASH,
            vec![("Pool", "FlashLoanPool")],
            format!(
                r#"
var pool = address_ptr(1)
Pool.flash_loan({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
Pool.flash_loan({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                FLASH_BORROW_ZHU,
                FLASH_BORROW_ZHU,
                FLASH_BORROW_SMALL_ZHU,
                FLASH_BORROW_SMALL_ZHU,
                FLASH_REPAY_SMALL_ZHU,
                FLASH_REPAY_ZHU
            ),
        ),
        None,
    ));
    steps.extend(rollback_assertions("FlashLoanPool"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.NESTED_SAME_POOL",
            "Nested flash loan same pool",
            "FULLNODE_TX same-pool nested flash loan must fail and leave FlashLoanPool storage unchanged.",
        ),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps,
    }));
}

fn register_nested_other_pool(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_flash_pool_steps("FlashLoanPoolA"));
    steps.extend(deploy_flash_pool_steps("FlashLoanPoolB"));
    steps.push(fund_flash_pool_step("FlashLoanPoolA", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool A funding"));
    steps.push(fund_flash_pool_step("FlashLoanPoolB", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool B funding"));
    steps.push(call_fitsh(
        "Attempt nested flash loans across two pools before settling both",
        GAS_FLASH,
        vec![("PoolA", "FlashLoanPoolA"), ("PoolB", "FlashLoanPoolB")],
        format!(
            r#"
var pool_a = address_ptr(1)
var pool_b = address_ptr(2)
PoolA.flash_loan({} as u64)
transfer_hac_from(pool_a, zhu_to_hac({} as u64))
PoolB.flash_loan({} as u64)
transfer_hac_from(pool_b, zhu_to_hac({} as u64))
transfer_hac_to(pool_b, zhu_to_hac({} as u64))
PoolB.settle_flash_loan()
transfer_hac_to(pool_a, zhu_to_hac({} as u64))
PoolA.settle_flash_loan()
return 0
"#,
            FLASH_BORROW_ZHU,
            FLASH_BORROW_ZHU,
            FLASH_BORROW_SMALL_ZHU,
            FLASH_BORROW_SMALL_ZHU,
            FLASH_REPAY_SMALL_ZHU,
            FLASH_REPAY_ZHU
        ),
    ));
    steps.extend(mint_and_verify_success("Mint nested other-pool tx"));
    steps.extend(flash_state_assertions(
        "FlashLoanPoolA",
        FLASH_POST_SETTLE_TOTAL_ZHU,
        FLASH_FEE_ZHU,
    ));
    steps.extend(flash_state_assertions(
        "FlashLoanPoolB",
        FLASH_LP_ZHU - FLASH_BORROW_SMALL_ZHU + FLASH_FEE_SMALL_ZHU,
        FLASH_FEE_SMALL_ZHU,
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.NESTED_OTHER_POOL",
            "Nested flash loan other pool",
            "FULLNODE_TX cross-pool nested flash loan proves per-contract isolation and accounts each pool independently.",
        ),
        contracts: vec![
            make_contract_source("FlashLoanPoolA", &flash_loan_pool_contract()),
            make_contract_source("FlashLoanPoolB", &flash_loan_pool_contract()),
        ],
        steps,
    }));
}

fn register_partial_repay(registry: &mut TestRegistry) {
    let mut steps = deploy_flash_pool_steps("FlashLoanPool");
    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(expect_step_failure(
        "Principal-only repayment is rejected before rollback checks",
        call_fitsh(
            "Borrow and repay only principal, omitting the flash fee",
            GAS_FLASH,
            vec![("Pool", "FlashLoanPool")],
            format!(
                r#"
var pool = address_ptr(1)
Pool.flash_loan({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                FLASH_BORROW_ZHU, FLASH_BORROW_ZHU, FLASH_BORROW_ZHU
            ),
        ),
        None,
    ));
    steps.push(verify_tx_failure("Partial flash repayment is rejected"));
    steps.push(drain("Drain after partial-repay admission failure"));
    steps.extend(rollback_assertions("FlashLoanPool"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.PARTIAL_REPAY",
            "Flash loan partial repay",
            "FULLNODE_TX principal-only repayment must fail and pool accounting must roll back.",
        ),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps,
    }));
}

fn register_over_repay(registry: &mut TestRegistry) {
    let expected_if_extra_accounted = FLASH_POST_SETTLE_TOTAL_ZHU + OVER_REPAY_EXTRA_ZHU;
    let mut steps = deploy_flash_pool_steps("FlashLoanPool");
    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(call_fitsh(
        "Borrow and repay more than principal plus fee",
        GAS_FLASH,
        vec![("Pool", "FlashLoanPool")],
        format!(
            r#"
var pool = address_ptr(1)
Pool.flash_loan({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
            FLASH_BORROW_ZHU,
            FLASH_BORROW_ZHU,
            FLASH_REPAY_ZHU + OVER_REPAY_EXTRA_ZHU
        ),
    ));
    steps.extend(mint_and_verify_success("Mint over-repay tx"));
    steps.push(sandbox(
        "FlashLoanPool",
        "total_hac",
        "",
        "Query total_hac after over-repay",
    ));
    steps.push(verify_eq(
        "Over-repay extra must be either accounted or the tx should have rejected",
        expected_if_extra_accounted,
    ));
    steps.push(sandbox(
        "FlashLoanPool",
        "accumulated_fees",
        "",
        "Query accumulated_fees after over-repay",
    ));
    steps.push(verify_eq("Only protocol fee is fee income", FLASH_FEE_ZHU));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.OVER_REPAY",
            "Flash loan over repay",
            "FULLNODE_TX over-repayment is accepted only if the extra amount is reflected in accounting.",
        ),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps,
    }));
}

fn register_callback_reenter(registry: &mut TestRegistry) {
    let mut steps = deploy_flash_pool_steps("FlashLoanPool");
    steps.push(deploy_step("FlashReenterBorrower"));
    steps.push(mint("Mint reenter borrower deploy"));
    steps.push(drain("Drain after reenter borrower deploy"));
    steps.push(fund_flash_pool_step("FlashLoanPool", FLASH_LP_ZHU));
    steps.extend(mint_and_verify_success("Mint flash pool funding"));
    steps.push(expect_step_failure(
        "Callback reentry is rejected before rollback checks",
        call_fitsh(
            "Transfer flash-loaned HAC into borrower callback that reenters flash_loan",
            GAS_FLASH,
            vec![
                ("Pool", "FlashLoanPool"),
                ("Borrower", "FlashReenterBorrower"),
            ],
            format!(
                r#"
var pool = address_ptr(1)
var borrower = address_ptr(2)
Pool.flash_loan({} as u64)
transfer_hac_from_to(pool, borrower, zhu_to_hac({} as u64))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                FLASH_BORROW_ZHU, FLASH_BORROW_ZHU, FLASH_REPAY_ZHU
            ),
        ),
        None,
    ));
    steps.push(verify_tx_failure(
        "Callback reentry into FlashLoanPool is rejected",
    ));
    steps.push(drain("Drain after callback-reentry admission failure"));
    steps.extend(rollback_assertions("FlashLoanPool"));
    steps.push(sandbox(
        "FlashReenterBorrower",
        "entered",
        "",
        "Query borrower callback marker after failed reentry",
    ));
    steps.push(verify_eq("Borrower callback storage write rolled back", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.FLASH.CALLBACK_REENTER",
            "Flash loan callback reentry",
            "FULLNODE_TX transfer to borrower triggers PayableHAC callback that attempts to reenter flash_loan.",
        ),
        contracts: vec![
            make_contract_source("FlashLoanPool", &flash_loan_pool_contract()),
            make_contract_source("FlashReenterBorrower", &reenter_borrower_contract()),
        ],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_cross_protocol(registry);
    register_cross_protocol_failure_rollback(registry);
    register_nested_same_pool(registry);
    register_nested_other_pool(registry);
    register_partial_repay(registry);
    register_over_repay(registry);
    register_callback_reenter(registry);
}

#[cfg(test)]
mod compile_checks {
    use super::*;

    #[test]
    fn v4_flash_cross_protocol_contracts_compile() {
        crate::testing::compile_fitsh_snippet(&flash_loan_pool_contract())
            .expect("FlashLoanPool compiles");
        crate::testing::compile_fitsh_snippet(&amm_contract()).expect("HacSatAMM compiles");
        crate::testing::compile_fitsh_snippet(&lending_pool_contract())
            .expect("LendingPool compiles");
        let borrower = reenter_borrower_contract()
            .replace("{{FlashLoanPool}}", "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS");
        crate::testing::compile_fitsh_snippet(&borrower).expect("FlashReenterBorrower compiles");
    }

    #[test]
    fn v4_flash_cross_protocol_registers_expected_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        let expected_ids = [
            "V4.FLOW.FLASH.CROSS.PROTOCOL",
            "V4.FL.CROSS.2",
            "V4.FLOW.FLASH.NESTED_SAME_POOL",
            "V4.FLOW.FLASH.NESTED_OTHER_POOL",
            "V4.FLOW.FLASH.PARTIAL_REPAY",
            "V4.FLOW.FLASH.OVER_REPAY",
            "V4.FLOW.FLASH.CALLBACK_REENTER",
        ];

        assert_eq!(registry.count(), expected_ids.len());
        for id in expected_ids {
            assert!(registry.get(id).is_some(), "missing test id {id}");
        }
    }
}
