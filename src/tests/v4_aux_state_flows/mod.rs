use crate::testing::*;

const MAIN_PWD: &str = "123457";
const USER_PWD: &str = "123456";
const MAIN_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const USER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const FEE: &str = "1:248";
const USER_FEE: &str = "2200:241";
const GAS: u8 = 255;
const LONG_LOCKUP: u64 = 2000;

pub fn register(registry: &mut TestRegistry) {
    register_staking(registry);
    register_multisig(registry);
    register_escrow(registry);
    register_privacy(registry);
}

fn register_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    category: TestCategory,
    expected: ExpectedOutcome,
    priority: TestPriority,
    contracts: Vec<ContractSource>,
    steps: Vec<TestStep>,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(id, name, description, category, expected, priority)
            .with_tags(TestTags::new().security().edge()),
        contracts,
        steps,
    }));
}

fn deploy_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {contract_name}"),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {contract_name} deploy"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {contract_name} deploy"),
        },
    ]
}

fn mint_success(label: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {label}"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {label}"),
        },
        TestStep::Verify {
            description: format!("Verify {label} succeeded"),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn advance(blocks: u64, description: &str) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: description.to_string(),
        blocks,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: USER_ADDR.to_string(),
    }
}

fn call_as(
    password: &str,
    fee: &str,
    contract_key: &str,
    lib_name: &str,
    body: impl Into<String>,
    description: &str,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: fee.to_string(),
        gas_max: GAS,
        lib_bindings: vec![(lib_name.to_string(), contract_key.to_string())],
        fit_body: body.into(),
    }
}

fn call(
    contract_key: &str,
    lib_name: &str,
    body: impl Into<String>,
    description: &str,
) -> TestStep {
    call_as(MAIN_PWD, FEE, contract_key, lib_name, body, description)
}

fn call_user(
    contract_key: &str,
    lib_name: &str,
    body: impl Into<String>,
    description: &str,
) -> TestStep {
    call_as(
        USER_PWD,
        USER_FEE,
        contract_key,
        lib_name,
        body,
        description,
    )
}

fn sandbox(contract_key: &str, function: &str, params: &str, expected: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("Query {contract_key}.{function}"),
            contract_key: contract_key.to_string(),
            function: function.to_string(),
            params: params.to_string(),
        },
        TestStep::Verify {
            description: format!("Verify {function} == {expected}"),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn staking_contracts() -> Vec<ContractSource> {
    vec![make_contract_source("Staking", &staking_contract())]
}

fn multisig_contracts() -> Vec<ContractSource> {
    vec![make_contract_source(
        "MultiSigWallet",
        &multisig_wallet_contract(),
    )]
}

fn escrow_contracts() -> Vec<ContractSource> {
    vec![make_contract_source("Escrow", &escrow_contract())]
}

fn stake_diamond(diamond: &str, description: &str) -> TestStep {
    call(
        "Staking",
        "Stk",
        format!(
            r#"
var pool = address_ptr(1)
Stk.prepare_stake({LONG_LOCKUP} as u64)
transfer_hacd_single_to("{diamond}", pool)
return 0
"#
        ),
        description,
    )
}

fn add_stake_diamond(diamond: &str, description: &str) -> TestStep {
    call(
        "Staking",
        "Stk",
        format!(
            r#"
var pool = address_ptr(1)
Stk.prepare_add_stake()
transfer_hacd_single_to("{diamond}", pool)
return 0
"#
        ),
        description,
    )
}

fn fund_staking_rewards(zhu: u64, description: &str) -> TestStep {
    call(
        "Staking",
        "Stk",
        format!(
            r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({zhu} as u64))
return 0
"#
        ),
        description,
    )
}

fn hacd_list_literal(names: &[&str]) -> String {
    assert!(names.len() <= 200, "HACD action list exceeds max 200 names");
    let mut bytes = Vec::with_capacity(1 + names.len() * 6);
    bytes.push(names.len() as u8);
    for name in names {
        assert_eq!(name.len(), 6, "HACD diamond names must be 6 bytes");
        bytes.extend_from_slice(name.as_bytes());
    }
    format!("0x{}", hex::encode(bytes))
}

fn unstake_diamonds(diamonds: &[&str], description: &str) -> TestStep {
    let hacd_list = hacd_list_literal(diamonds);
    call(
        "Staking",
        "Stk",
        format!(
            r#"
var pool = address_ptr(1)
Stk.unstake()
transfer_hacd_from(pool, {hacd_list})
return 0
"#
        ),
        description,
    )
}

fn register_staking(registry: &mut TestRegistry) {
    register_case(
        registry,
        "V4.STAKE.REWARD.1",
        "Staking reward accrual after initialized reward checkpoint",
        "Fund rewards, initialize the staking reward checkpoint through add-stake, advance blocks, verify pending rewards, then claim.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let names = diamonds::take(2);
            let mut steps = deploy_steps("Staking");
            steps.push(fund_staking_rewards(1_000_000, "fund staking reward pool"));
            steps.extend(mint_success("reward funding"));
            steps.extend(sandbox("Staking", "get_reward_pool", "", "1000000"));
            steps.push(stake_diamond(names[0], "stake initial HACD"));
            steps.extend(mint_success("initial stake"));
            steps.extend(sandbox(
                "Staking",
                "get_stake",
                &format!("{MAIN_ADDR}:address"),
                "1",
            ));
            steps.push(advance(2, "Advance before add-stake reward checkpoint"));
            steps.push(add_stake_diamond(
                names[1],
                "add stake to initialize checkpoint",
            ));
            steps.extend(mint_success("checkpoint add-stake"));
            steps.push(advance(2, "Advance after reward checkpoint"));
            steps.extend(sandbox(
                "Staking",
                "get_pending_reward",
                &format!("{MAIN_ADDR}:address"),
                // Contract accrual spans three reward blocks across the two
                // advances (checkpoint gap 1 + post-checkpoint 2).
                "30000",
            ));
            steps.push(call(
                "Staking",
                "Stk",
                r#"
var pool = address_ptr(1)
Stk.claim_rewards()
transfer_hac_from(pool, zhu_to_hac(30000 as u64))
return 0
"#,
                "claim rewards after accrual",
            ));
            steps.extend(mint_success("reward claim"));
            // The claim lands at block B; the read-back happens one block
            // later, and the contract accrues that block onto the emptied
            // reward slot (10000 zhu), so pending is not 0 here.
            steps.extend(sandbox(
                "Staking",
                "get_pending_reward",
                &format!("{MAIN_ADDR}:address"),
                "10000",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.REWARD.2",
        "Staking reward rate immutability probe",
        "Exercise stake/add/claim flow and verify the exposed reward_per_block remains immutable because no rate update hook exists.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let names = diamonds::take(2);
            let mut steps = deploy_steps("Staking");
            steps.extend(sandbox("Staking", "get_reward_per_block", "", "10000"));
            steps.push(fund_staking_rewards(
                500_000,
                "fund immutable-rate reward pool",
            ));
            steps.extend(mint_success("immutable-rate funding"));
            steps.push(stake_diamond(names[0], "stake before rate probe"));
            steps.extend(mint_success("immutable-rate stake"));
            steps.push(advance(1, "Advance before immutable-rate add"));
            steps.push(add_stake_diamond(names[1], "add stake before rate probe"));
            steps.extend(mint_success("immutable-rate add-stake"));
            steps.extend(sandbox("Staking", "get_reward_per_block", "", "10000"));
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.COMPOUND.1",
        "Staking manual add-stake preserves accrued reward",
        "Use repeated add-stake as the available compound-adjacent path and verify stake increases while accrued reward remains claimable.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let names = diamonds::take(3);
            let mut steps = deploy_steps("Staking");
            steps.push(fund_staking_rewards(
                1_000_000,
                "fund manual compound reward pool",
            ));
            steps.extend(mint_success("manual compound funding"));
            steps.push(stake_diamond(names[0], "stake base HACD"));
            steps.extend(mint_success("base stake"));
            steps.push(advance(1, "Advance before first add-stake checkpoint"));
            steps.push(add_stake_diamond(names[1], "first add-stake checkpoint"));
            steps.extend(mint_success("first add-stake"));
            steps.push(advance(2, "Advance before second add-stake"));
            steps.push(add_stake_diamond(
                names[2],
                "second add-stake accrues rewards",
            ));
            steps.extend(mint_success("second add-stake"));
            steps.extend(sandbox(
                "Staking",
                "get_stake",
                &format!("{MAIN_ADDR}:address"),
                "3",
            ));
            // Contract accrual covers three reward blocks (gap 1 after the
            // first checkpoint + 2 before the second add-stake), so pending
            // is 40000, not 30000.
            steps.extend(sandbox(
                "Staking",
                "get_pending_reward",
                &format!("{MAIN_ADDR}:address"),
                "40000",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.UNSTAKE.1",
        "Staking early unstake clears user and aggregate state",
        "Stake a HACD and unstake before lockup expiry through the PermitHACD path, then verify accounting is cleared.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let diamond = diamonds::next();
            let mut steps = deploy_steps("Staking");
            steps.push(stake_diamond(diamond, "stake before early unstake"));
            steps.extend(mint_success("early-unstake stake"));
            steps.push(unstake_diamonds(&[diamond], "early unstake one HACD"));
            steps.extend(mint_success("early unstake"));
            steps.extend(sandbox("Staking", "get_total_staked", "", "0"));
            steps.extend(sandbox(
                "Staking",
                "get_stake",
                &format!("{MAIN_ADDR}:address"),
                "0",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.SLASH.1",
        "Staking slash hook absence probe",
        "Attempt to call a slash entrypoint after staking; current contract has no slash API, so this is a terminal expected-failure capability probe.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Failure,
        TestPriority::P0,
        staking_contracts(),
        {
            let diamond = diamonds::next();
            let mut steps = deploy_steps("Staking");
            steps.push(stake_diamond(diamond, "stake before slash probe"));
            steps.extend(mint_success("slash-probe stake"));
            steps.push(call(
                "Staking",
                "Stk",
                format!(
                    r#"
Stk.slash({MAIN_ADDR}, 1 as u64)
return 0
"#
                ),
                "call missing slash entrypoint",
            ));
            steps.push(TestStep::Verify {
                description: "Verify rejection: slash entrypoint does not exist".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallNotExist(451)".to_string()),
                },
            });
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.SAMEBLOCK.1",
        "Staking same-transaction stake and unstake",
        "Stake and immediately unstake in one ContractMainCall to verify callback memory and aggregate state are not left dirty.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let diamond = diamonds::next();
            let mut steps = deploy_steps("Staking");
            let hacd_list = hacd_list_literal(&[diamond]);
            steps.push(call(
                "Staking",
                "Stk",
                format!(
                    r#"
var pool = address_ptr(1)
Stk.prepare_stake({LONG_LOCKUP} as u64)
transfer_hacd_single_to("{diamond}", pool)
Stk.unstake()
transfer_hacd_from(pool, {hacd_list})
return 0
"#
                ),
                "same-transaction stake then unstake",
            ));
            steps.extend(mint_success("same-block stake-unstake"));
            steps.extend(sandbox("Staking", "get_total_staked", "", "0"));
            steps
        },
    );

    register_case(
        registry,
        "V4.STAKE.DUST.1",
        "Staking dust-sized early unstake",
        "Stake one HACD and early-unstake it; integer penalty rounds to zero, so reward pool must not receive dust.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Success,
        TestPriority::P0,
        staking_contracts(),
        {
            let diamond = diamonds::next();
            let mut steps = deploy_steps("Staking");
            steps.push(stake_diamond(diamond, "stake dust-sized position"));
            steps.extend(mint_success("dust stake"));
            steps.push(unstake_diamonds(&[diamond], "unstake dust-sized position"));
            steps.extend(mint_success("dust unstake"));
            steps.extend(sandbox("Staking", "get_reward_pool", "", "0"));
            steps.extend(sandbox("Staking", "get_total_staked", "", "0"));
            steps
        },
    );
}

fn init_msig(required: u64, description: &str) -> TestStep {
    call(
        "MultiSigWallet",
        "Ms",
        format!(
            r#"
var owner1 = {MAIN_ADDR}
var owner2 = {USER_ADDR}
var owners = [owner1, owner2]
Ms.init(owners, {required} as u64)
return 0
"#
        ),
        description,
    )
}

fn submit_msig_tx(
    password: &str,
    fee: &str,
    zhu: u64,
    data_hex: &str,
    description: &str,
) -> TestStep {
    call_as(
        password,
        fee,
        "MultiSigWallet",
        "Ms",
        format!(
            r#"
Ms.submit_tx({USER_ADDR}, {zhu} as u64, {data_hex})
return 0
"#
        ),
        description,
    )
}

fn register_multisig(registry: &mut TestRegistry) {
    register_case(
        registry,
        "V4.MSIG.THRESH.1",
        "Multisig threshold blocks under-confirmed execution",
        "Initialize 2-of-2 multisig, submit a tx with only the proposer confirmation, and verify execute_tx is rejected.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P0,
        multisig_contracts(),
        {
            let mut steps = deploy_steps("MultiSigWallet");
            steps.push(init_msig(2, "init 2-of-2 multisig"));
            steps.extend(mint_success("multisig init"));
            steps.push(submit_msig_tx(
                MAIN_PWD,
                FEE,
                0,
                "0x746872657368",
                "submit under-confirmed tx",
            ));
            steps.extend(mint_success("under-confirmed submit"));
            steps.extend(sandbox("MultiSigWallet", "get_tx_count", "", "1"));
            steps.extend(sandbox(
                "MultiSigWallet",
                "is_confirmed",
                &format!("0:u64,{MAIN_ADDR}:address"),
                "1",
            ));
            steps.push(expect_step_failure(
                "execute below required threshold",
                call(
                    "MultiSigWallet",
                    "Ms",
                    "Ms.execute_tx(0 as u64)\nreturn 0",
                    "execute below required threshold",
                ),
            ));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "0"));
            steps.extend(sandbox("MultiSigWallet", "is_executed", "0:u64", "0"));
            steps
        },
    );

    register_case(
        registry,
        "V4.MSIG.DUP.1",
        "Multisig duplicate confirmation is rejected",
        "Submit a tx and have the submitting owner confirm it again; duplicate confirmation must fail.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P0,
        multisig_contracts(),
        {
            let mut steps = deploy_steps("MultiSigWallet");
            steps.push(init_msig(2, "init multisig for duplicate confirm"));
            steps.extend(mint_success("duplicate init"));
            steps.push(submit_msig_tx(
                MAIN_PWD,
                FEE,
                0,
                "0x647570",
                "submit duplicate-confirm tx",
            ));
            steps.extend(mint_success("duplicate submit"));
            steps.push(expect_step_failure(
                "duplicate confirm by proposer",
                call(
                    "MultiSigWallet",
                    "Ms",
                    "Ms.confirm_tx(0 as u64)\nreturn 0",
                    "duplicate confirm by proposer",
                ),
            ));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "0"));
            steps.extend(sandbox(
                "MultiSigWallet",
                "is_confirmed",
                &format!("0:u64,{MAIN_ADDR}:address"),
                "1",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.MSIG.REVOKE.1",
        "Multisig revoke and reconfirm flow",
        "Confirm a pending tx with the second owner, revoke that confirmation, then reconfirm and verify confirmation state.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P0,
        multisig_contracts(),
        {
            let mut steps = deploy_steps("MultiSigWallet");
            steps.push(init_msig(2, "init multisig for revoke"));
            steps.extend(mint_success("revoke init"));
            steps.push(submit_msig_tx(
                MAIN_PWD,
                FEE,
                0,
                "0x7265766f6b65",
                "submit revoke tx",
            ));
            steps.extend(mint_success("revoke submit"));
            steps.push(call_user(
                "MultiSigWallet",
                "Ms",
                "Ms.confirm_tx(0 as u64)\nreturn 0",
                "second owner confirms",
            ));
            steps.extend(mint_success("second owner confirm"));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "1"));
            steps.push(call_user(
                "MultiSigWallet",
                "Ms",
                "Ms.revoke_tx(0 as u64)\nreturn 0",
                "second owner revokes",
            ));
            steps.extend(mint_success("second owner revoke"));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "0"));
            steps.extend(sandbox(
                "MultiSigWallet",
                "is_confirmed",
                &format!("0:u64,{USER_ADDR}:address"),
                "0",
            ));
            steps.push(call_user(
                "MultiSigWallet",
                "Ms",
                "Ms.confirm_tx(0 as u64)\nreturn 0",
                "second owner reconfirms",
            ));
            steps.extend(mint_success("second owner reconfirm"));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "1"));
            steps
        },
    );

    register_case(
        registry,
        "V4.MSIG.ORDER.1",
        "Multisig pending transaction order isolation",
        "Submit two pending txs, confirm the second first, and verify tx ids and confirmation state remain isolated.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P1,
        multisig_contracts(),
        {
            let mut steps = deploy_steps("MultiSigWallet");
            steps.push(init_msig(2, "init multisig for ordering"));
            steps.extend(mint_success("ordering init"));
            steps.push(submit_msig_tx(
                MAIN_PWD,
                FEE,
                10,
                "0x6f7264657230",
                "submit tx 0",
            ));
            steps.extend(mint_success("submit tx 0"));
            steps.push(submit_msig_tx(
                MAIN_PWD,
                FEE,
                20,
                "0x6f7264657231",
                "submit tx 1",
            ));
            steps.extend(mint_success("submit tx 1"));
            steps.extend(sandbox("MultiSigWallet", "get_tx_count", "", "2"));
            steps.extend(sandbox("MultiSigWallet", "get_pending_zhu", "0:u64", "10"));
            steps.extend(sandbox("MultiSigWallet", "get_pending_zhu", "1:u64", "20"));
            steps.push(call_user(
                "MultiSigWallet",
                "Ms",
                "Ms.confirm_tx(1 as u64)\nreturn 0",
                "confirm second tx before first",
            ));
            steps.extend(mint_success("confirm second tx"));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "0:u64", "0"));
            steps.extend(sandbox("MultiSigWallet", "get_confirm_count", "1:u64", "1"));
            steps.extend(sandbox("MultiSigWallet", "is_executed", "0:u64", "0"));
            steps.extend(sandbox("MultiSigWallet", "is_executed", "1:u64", "0"));
            steps
        },
    );
}

fn create_escrow(zhu: u64, timeout: u64, description: &str) -> TestStep {
    call(
        "Escrow",
        "Esc",
        format!(
            r#"
var pool = address_ptr(1)
Esc.create({USER_ADDR}, {timeout} as u64, {zhu} as u64)
transfer_hac_to(pool, zhu_to_hac({zhu} as u64))
return 0
"#
        ),
        description,
    )
}

fn refund_escrow(zhu: u64, description: &str) -> TestStep {
    call(
        "Escrow",
        "Esc",
        format!(
            r#"
var pool = address_ptr(1)
Esc.refund(0 as u64)
transfer_hac_from(pool, zhu_to_hac({zhu} as u64))
return 0
"#
        ),
        description,
    )
}

fn release_escrow(zhu: u64, description: &str) -> TestStep {
    call(
        "Escrow",
        "Esc",
        format!(
            r#"
var pool = address_ptr(1)
Esc.release(0 as u64)
transfer_hac_from_to(pool, {USER_ADDR}, zhu_to_hac({zhu} as u64))
return 0
"#
        ),
        description,
    )
}

fn register_escrow(registry: &mut TestRegistry) {
    register_case(
        registry,
        "V4.ESCROW.TIMEOUT.1",
        "Escrow timeout refund",
        "Create a short-timeout escrow, advance past expiry, refund through PermitHAC, and verify refunded status.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        escrow_contracts(),
        {
            let mut steps = deploy_steps("Escrow");
            steps.push(create_escrow(100_000, 2, "create short-timeout escrow"));
            steps.extend(mint_success("escrow create"));
            steps.extend(sandbox("Escrow", "get_escrow_count", "", "1"));
            steps.extend(sandbox("Escrow", "get_escrow_status", "0:u64", "1"));
            steps.push(advance(3, "Advance past escrow timeout"));
            steps.push(refund_escrow(100_000, "refund expired escrow"));
            steps.extend(mint_success("escrow refund"));
            steps.extend(sandbox("Escrow", "get_escrow_status", "0:u64", "4"));
            steps
        },
    );

    register_case(
        registry,
        "V4.ESCROW.RACE.1",
        "Escrow release then refund race",
        "Complete an escrow release and then attempt a refund on the completed escrow; refund must be rejected.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Success,
        TestPriority::P0,
        escrow_contracts(),
        {
            let mut steps = deploy_steps("Escrow");
            steps.push(create_escrow(120_000, 10, "create race escrow"));
            steps.extend(mint_success("race escrow create"));
            steps.push(call_user(
                "Escrow",
                "Esc",
                "Esc.confirm_shipment(0 as u64)\nreturn 0",
                "seller confirms shipment",
            ));
            steps.extend(mint_success("shipment confirm"));
            steps.push(release_escrow(120_000, "buyer releases escrow"));
            steps.extend(mint_success("escrow release"));
            steps.extend(sandbox("Escrow", "get_escrow_status", "0:u64", "3"));
            steps.push(expect_step_failure(
                "refund completed escrow must fail",
                refund_escrow(120_000, "refund completed escrow must fail"),
            ));
            steps.extend(sandbox("Escrow", "get_escrow_status", "0:u64", "3"));
            steps
        },
    );
}

fn register_privacy(registry: &mut TestRegistry) {
    register_case(
        registry,
        "V4.PRIV.NULLIFIER.1",
        "Privacy nullifier double-spend rejection",
        "Consume one nullifier, verify it is spent, then attempt to consume it again.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P0,
        vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");
            steps.push(call(
                "PrivacyNullifierRegistry",
                "P",
                "P.consume(0x6e756c6c2d76342d61, 0x6374782d61)\nreturn 0",
                "consume nullifier once",
            ));
            steps.extend(mint_success("nullifier consume"));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x6e756c6c2d76342d61:bytes",
                "1",
            ));
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "1"));
            steps.push(expect_step_failure(
                "duplicate nullifier consume must fail",
                call(
                    "PrivacyNullifierRegistry",
                    "P",
                    "P.consume(0x6e756c6c2d76342d61, 0x6374782d647570)\nreturn 0",
                    "duplicate nullifier consume must fail",
                ),
            ));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x6e756c6c2d76342d61:bytes",
                "1",
            ));
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "1"));
            steps
        },
    );

    register_case(
        registry,
        "V4.PRIV.ROOT.1",
        "Privacy Merkle root deactivate and prune",
        "Submit two roots, deactivate one by submitter, expire the other, prune it, and verify known/active state.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P0,
        vec![make_contract_source(
            "PrivacyMerkleRegistry",
            &privacy_merkle_registry_contract(),
        )],
        {
            let root_a = "0x726f6f742d76342d61";
            let root_b = "0x726f6f742d76342d62";
            let mut steps = deploy_steps("PrivacyMerkleRegistry");
            steps.push(call(
                "PrivacyMerkleRegistry",
                "P",
                format!(
                    r#"
var h = block_height()
P.submit_root({root_a}, h + 2 as u64)
P.submit_root({root_b}, h + 1000 as u64)
return 0
"#
                ),
                "submit active and short-lived roots",
            ));
            steps.extend(mint_success("root submit"));
            steps.extend(sandbox("PrivacyMerkleRegistry", "get_root_count", "", "2"));
            steps.extend(sandbox(
                "PrivacyMerkleRegistry",
                "is_active_root",
                &format!("{root_a}:bytes"),
                "1",
            ));
            steps.push(call(
                "PrivacyMerkleRegistry",
                "P",
                format!("P.deactivate_root({root_b})\nreturn 0"),
                "deactivate second root",
            ));
            steps.extend(mint_success("root deactivate"));
            steps.extend(sandbox(
                "PrivacyMerkleRegistry",
                "is_active_root",
                &format!("{root_b}:bytes"),
                "0",
            ));
            steps.push(advance(3, "Advance past short root validity"));
            steps.push(call(
                "PrivacyMerkleRegistry",
                "P",
                format!("P.prune_expired({root_a})\nreturn 0"),
                "prune expired root",
            ));
            steps.extend(mint_success("root prune"));
            steps.extend(sandbox(
                "PrivacyMerkleRegistry",
                "is_known_root",
                &format!("{root_a}:bytes"),
                "1",
            ));
            steps.extend(sandbox(
                "PrivacyMerkleRegistry",
                "is_active_root",
                &format!("{root_a}:bytes"),
                "0",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.PRIV.BATCH.1",
        "Privacy batch nullifier consume",
        "Consume three distinct nullifiers in one transaction and verify each spent bit plus aggregate count.",
        TestCategory::Contract,
        ExpectedOutcome::Success,
        TestPriority::P1,
        vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");
            steps.push(call(
                "PrivacyNullifierRegistry",
                "P",
                r#"
P.consume(0x62617463682d31, 0x6374782d31)
P.consume(0x62617463682d32, 0x6374782d32)
P.consume(0x62617463682d33, 0x6374782d33)
return 0
"#,
                "consume nullifier batch",
            ));
            steps.extend(mint_success("batch nullifier consume"));
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "3"));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x62617463682d31:bytes",
                "1",
            ));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x62617463682d32:bytes",
                "1",
            ));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x62617463682d33:bytes",
                "1",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.PRIV.SIZE.1",
        "Privacy commit input size guard",
        "Create a valid commit, then attempt an empty-slot commit that must fail size validation.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Success,
        TestPriority::P0,
        vec![make_contract_source(
            "PrivacyCommitReveal",
            &privacy_commit_reveal_contract(),
        )],
        {
            let mut steps = deploy_steps("PrivacyCommitReveal");
            steps.push(call(
                "PrivacyCommitReveal",
                "P",
                r#"
var h = block_height()
P.commit(0x73697a652d6f6b, sha3(0x736563726574 ++ 0x73616c74 ++ 0x706179), h, h + 100 as u64)
return 0
"#,
                "valid commit before size failure",
            ));
            steps.extend(mint_success("valid size commit"));
            steps.extend(sandbox(
                "PrivacyCommitReveal",
                "get_status",
                "0x73697a652d6f6b:bytes",
                "1",
            ));
            steps.push(expect_step_failure(
                "empty slot commit must fail",
                call(
                    "PrivacyCommitReveal",
                    "P",
                    r#"
var h = block_height()
P.commit("", sha3(0x626164), h, h + 10 as u64)
return 0
"#,
                    "empty slot commit must fail",
                ),
            ));
            steps.extend(sandbox(
                "PrivacyCommitReveal",
                "get_status",
                "0x73697a652d6f6b:bytes",
                "1",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.PRIV.LINK.1",
        "Privacy reveal owner link guard",
        "Commit with the main account and attempt to reveal the same commitment from another account.",
        TestCategory::Permission,
        ExpectedOutcome::Success,
        TestPriority::P0,
        vec![make_contract_source(
            "PrivacyCommitReveal",
            &privacy_commit_reveal_contract(),
        )],
        {
            let mut steps = deploy_steps("PrivacyCommitReveal");
            steps.push(call(
                "PrivacyCommitReveal",
                "P",
                r#"
var h = block_height()
P.commit(0x6c696e6b2d736c6f74, sha3(0x736563726574 ++ 0x73616c74 ++ 0x706179), h, h + 100 as u64)
return 0
"#,
                "commit owner-bound slot",
            ));
            steps.extend(mint_success("owner-bound commit"));
            steps.push(expect_step_failure(
                "non-owner reveal must fail",
                call_user(
                    "PrivacyCommitReveal",
                    "P",
                    r#"
P.reveal(0x6c696e6b2d736c6f74, 0x736563726574, 0x73616c74, 0x706179, sha3(0x736563726574 ++ 0x73616c74 ++ 0x706179))
return 0
"#,
                    "non-owner reveal must fail",
                ),
            ));
            steps.extend(sandbox(
                "PrivacyCommitReveal",
                "get_status",
                "0x6c696e6b2d736c6f74:bytes",
                "1",
            ));
            steps
        },
    );

    register_case(
        registry,
        "V4.PRIV.ROLLBACK.1",
        "Privacy nullifier same-tx rollback probe",
        "Consume a new nullifier and then duplicate it in the same transaction; the failed transaction must leave no spent-nullifier residue.",
        TestCategory::EdgeCase,
        ExpectedOutcome::Success,
        TestPriority::P0,
        vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "0"));
            steps.push(expect_step_failure(
                "same-tx duplicate nullifier must fail atomically",
                call(
                    "PrivacyNullifierRegistry",
                    "P",
                    r#"
P.consume(0x726f6c6c6261636b2d31, 0x6374782d31)
P.consume(0x726f6c6c6261636b2d31, 0x6374782d647570)
return 0
"#,
                    "same-tx duplicate nullifier must fail atomically",
                ),
            ));
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "0"));
            steps.extend(sandbox(
                "PrivacyNullifierRegistry",
                "is_spent",
                "0x726f6c6c6261636b2d31:bytes",
                "0",
            ));
            steps
        },
    );
}
