use crate::testing::diamonds;
use crate::testing::*;
use serde_json::json;

const MAIN_PWD: &str = "123457";
const USER_PWD: &str = "123456";
const MAIN_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const USER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const ADVANCE_TO: &str = USER_ADDR;
const FEE: &str = "1:248";
const INSC_FEE: &str = "13:244";
const GAS: u8 = 255;
const MIN_INSC_HEIGHT: u64 = 200;
const FRAC_PER_HACD: u64 = 10_000;

pub fn register(registry: &mut TestRegistry) {
    register_market_flow(registry);
    register_identity_explicit_names(registry);
    register_identity_rejects_bad_names(registry);
    register_non_owner_inscription_edit_fails(registry);
    register_inscription_edit_boundaries(registry);
    register_fractionalized_direct_transfer_fails(registry);
    register_full_redeem(registry);
    register_short_redeem_fails(registry);
    register_rent_expiry_redeem_fails(registry);
    register_repeat_fractionalize_fails(registry);
}

fn metadata(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Contract,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
}

fn frac_contracts() -> Vec<ContractSource> {
    vec![make_contract_source("HacdFrac", &hacd_frac_contract())]
}

fn parser_contracts() -> Vec<ContractSource> {
    vec![
        make_contract_source(
            "HacdProtocolParserOptimized",
            &hacd_protocol_parser_optimized_contract(),
        ),
        make_contract_source("V4HacdIdentityHarness", &identity_harness_contract()),
    ]
}

fn all_contracts() -> Vec<ContractSource> {
    let mut contracts = parser_contracts();
    contracts.extend(frac_contracts());
    contracts
}

fn identity_harness_contract() -> String {
    r#"pragma fitsh 1.0.0

contract V4HacdIdentityHarness {
    library [
        Parser: {{HacdProtocolParserOptimized}}
    ]

    function external reject_bad_identity_shapes() -> u64 {
        var bad_short = Parser:parse_diamond_protocol("WTYUI", 0 as u64)
        assert bad_short["errno"] == 1010u64

        var bad_lower = Parser:parse_diamond_protocol("wivwak", 0 as u64)
        assert bad_lower["errno"] == 1010u64

        var bad_char = Parser:parse_diamond_protocol("WIVWAQ", 0 as u64)
        assert bad_char["errno"] == 1010u64
        return 0
    }

    function external parse_valid_inscription(diamond: bytes, index: u64, expected: bytes) -> u64 {
        var count = hacd_insc_num(diamond)
        assert index < (count as u64)
        var doc = Parser:parse_diamond_protocol(diamond, index)
        assert doc["errno"] == 0u64
        assert doc["identifier"] == expected
        return 0
    }

    function external check_inscription_text(diamond: bytes, index: u64, expected: bytes) -> u64 {
        var count = hacd_insc_num(diamond)
        assert index < (count as u64)
        var text = hacd_insc_get(diamond, index as u8)
        assert text == expected
        return 0
    }
}
"#
    .to_string()
}

fn deploy_contract(name: &str, description: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: name.to_string(),
            description: format!("Deploy {description}"),
            gas_max: Some(GAS),
        },
        TestStep::MintBlock {
            description: format!("Mint {description} deployment"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description} deployment"),
        },
    ]
}

fn deploy_frac() -> Vec<TestStep> {
    deploy_contract("HacdFrac", "HacdFrac")
}

fn deploy_parser_stack() -> Vec<TestStep> {
    let mut steps = deploy_contract("HacdProtocolParserOptimized", "HACD parser");
    steps.extend(deploy_contract(
        "V4HacdIdentityHarness",
        "HACD identity harness",
    ));
    steps
}

fn deploy_all() -> Vec<TestStep> {
    let mut steps = deploy_parser_stack();
    steps.extend(deploy_frac());
    steps
}

fn call_fitsh_as(
    password: &str,
    description: &str,
    bindings: Vec<(&str, &str)>,
    fit_body: String,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: bindings
            .into_iter()
            .map(|(lib, contract)| (lib.to_string(), contract.to_string()))
            .collect(),
        fit_body,
    }
}

fn call_frac_as(password: &str, description: &str, fit_body: String) -> TestStep {
    call_fitsh_as(password, description, vec![("Frac", "HacdFrac")], fit_body)
}

fn simulate_fitsh_as(
    password: &str,
    description: &str,
    bindings: Vec<(&str, &str)>,
    fit_body: String,
) -> TestStep {
    TestStep::SimulateContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: bindings
            .into_iter()
            .map(|(lib, contract)| (lib.to_string(), contract.to_string()))
            .collect(),
        fit_body,
    }
}

fn simulate_frac_as(password: &str, description: &str, fit_body: String) -> TestStep {
    simulate_fitsh_as(password, description, vec![("Frac", "HacdFrac")], fit_body)
}

fn harness_call_body(call_expr: String) -> String {
    format!(
        r#"
Harness.{call_expr}
return 0
"#
    )
}

fn harness_assert_steps(description: &str, call_expr: String) -> Vec<TestStep> {
    let mut steps = vec![call_fitsh_as(
        MAIN_PWD,
        description,
        vec![("Harness", "V4HacdIdentityHarness")],
        harness_call_body(call_expr),
    )];
    steps.extend(mint_ok(description));
    steps
}

fn mint_ok(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {description}"),
        },
        TestStep::Verify {
            description: format!("Verify {description} succeeded"),
            assertion: Assertion::TxSuccess,
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description}"),
        },
    ]
}

fn transfer_diamond_to_frac(diamond: &str, description: &str) -> TestStep {
    TestStep::TransferHACD {
        description: description.to_string(),
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        contract_address: "{{HacdFrac}}".to_string(),
        diamond_name: diamond.to_string(),
        amount: 1,
    }
}

fn submit_action(password: &str, description: &str, action: ActionData) -> TestStep {
    submit_action_with_fee(password, FEE, description, action)
}

fn submit_inscription_action(password: &str, description: &str, action: ActionData) -> TestStep {
    submit_action_with_fee(password, INSC_FEE, description, action)
}

fn submit_action_with_fee(
    password: &str,
    fee: &str,
    description: &str,
    action: ActionData,
) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: password.to_string(),
        fee: fee.to_string(),
        gas_max: GAS,
        actions: vec![action],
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

fn act_dia_single_to(to: &str, diamond: &str) -> ActionData {
    ActionData::new(
        5,
        "DiaSingleTrs",
        json!({
            "to": to,
            "diamond": diamond,
        }),
    )
}

fn act_dia_to(to: &str, diamonds: &str) -> ActionData {
    ActionData::new(
        7,
        "DiaToTrs",
        json!({
            "to": to,
            "diamonds": diamonds,
        }),
    )
}

fn act_insc_push(diamonds: &str, content: &str) -> ActionData {
    ActionData::new(
        32,
        "DiaInscPush",
        json!({
            "diamonds": diamonds,
            "protocol_cost": "0",
            "engraved_type": 1,
            "engraved_content": content,
        }),
    )
}

fn act_insc_edit_with_cost(
    diamond: &str,
    index: u8,
    content: &str,
    protocol_cost: &str,
) -> ActionData {
    ActionData::new(
        34,
        "DiaInscEdit",
        json!({
            "diamond": diamond,
            "index": index,
            "protocol_cost": protocol_cost,
            "engraved_type": 1,
            "engraved_content": content,
        }),
    )
}

fn ensure_inscription_height(diamond: &str) -> TestStep {
    TestStep::EnsureMinHeight {
        description: format!(
            "Ensure chain height >= {MIN_INSC_HEIGHT} before inscribing {diamond}"
        ),
        min_height: MIN_INSC_HEIGHT,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: ADVANCE_TO.to_string(),
    }
}

fn advance_blocks(blocks: u64, description: &str) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: description.to_string(),
        blocks,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: ADVANCE_TO.to_string(),
    }
}

fn fund_user_step() -> TestStep {
    call_fitsh_as(
        MAIN_PWD,
        "Fund secondary HACD fraction buyer for fees",
        vec![],
        format!(
            r#"
transfer_hac_to({USER_ADDR}, zhu_to_hac(100000000 as u64))
return 0
"#
        ),
    )
}

fn confirm_deposit_body() -> String {
    r#"
Frac.deposit()
return 0
"#
    .to_string()
}

fn transfer_fracs_body(to_addr: &str, amount: u64) -> String {
    format!(
        r#"
Frac.transfer({to_addr}, {amount} as u64)
return 0
"#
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

fn redeem_by_name_body(diamond: &str) -> String {
    let hacd_list = hacd_list_literal(&[diamond]);
    format!(
        r#"
var pool = address_ptr(1)
var name = "{diamond}" as bytes
Frac.withdraw_by_name(name)
transfer_hacd_from(pool, {hacd_list})
return 0
"#
    )
}

fn redeem_by_names_body(diamonds: &[&str]) -> String {
    let count = diamonds.len();
    let hacd_list = hacd_list_literal(diamonds);
    format!(
        r#"
var pool = address_ptr(1)
var n = {count} as u64
Frac.withdraw_hacd(n)
transfer_hacd_from(pool, {hacd_list})
return 0
"#
    )
}

fn assert_frac_balance_body(expected: u64) -> String {
    format!(
        r#"
var bal = Frac.balance()
assert bal == ({expected} as u64)
return 0
"#
    )
}

fn assert_total_body(expected: u64) -> String {
    format!(
        r#"
var total = Frac.total()
assert total == ({expected} as u64)
return 0
"#
    )
}

fn assert_frac_state(
    password: &str,
    description: &str,
    expected_balance: u64,
    expected_total: u64,
) -> Vec<TestStep> {
    if !keep_sandbox() {
        // Both observations must see the same signer and rent height.
        let body = format!(
            r#"
assert Frac.balance() == ({expected_balance} as u64)
assert Frac.total() == ({expected_total} as u64)
return 0
"#
        );
        return super::chain_queries::signed_check(call_frac_as(password, description, body));
    }
    vec![
        simulate_frac_as(
            password,
            &format!("{description}: balance"),
            assert_frac_balance_body(expected_balance),
        ),
        simulate_frac_as(
            password,
            &format!("{description}: total"),
            assert_total_body(expected_total),
        ),
    ]
}

fn parse_valid_inscription_call(diamond: &str, index: u64, expected_identifier: &str) -> String {
    format!(
        "parse_valid_inscription(0x{}, {} as u64, 0x{})",
        hex::encode(diamond.as_bytes()),
        index,
        hex::encode(expected_identifier.as_bytes())
    )
}

fn long_content(len: usize) -> String {
    "x".repeat(len)
}

fn push_inscription_steps(diamond: &str, content: &str, label: &str) -> Vec<TestStep> {
    vec![
        submit_inscription_action(
            MAIN_PWD,
            &format!("Push HACD inscription {label} on {diamond}"),
            act_insc_push(diamond, content),
        ),
        TestStep::MintBlock {
            description: format!("Mint HACD inscription push {label}"),
        },
        TestStep::Verify {
            description: format!("Verify HACD inscription push {label} succeeded"),
            assertion: Assertion::TxSuccess,
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after HACD inscription push {label}"),
        },
    ]
}

fn edit_inscription_steps(diamond: &str, index: u8, content: &str, label: &str) -> Vec<TestStep> {
    vec![
        submit_inscription_action(
            MAIN_PWD,
            &format!("Edit HACD inscription index {index} {label} on {diamond}"),
            act_insc_edit_with_cost(diamond, index, content, "1:246"),
        ),
        TestStep::MintBlock {
            description: format!("Mint HACD inscription edit {label}"),
        },
        TestStep::Verify {
            description: format!("Verify HACD inscription edit {label} succeeded"),
            assertion: Assertion::TxSuccess,
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after HACD inscription edit {label}"),
        },
    ]
}

fn deposit_one_steps(diamond: &str) -> Vec<TestStep> {
    let mut steps = deploy_frac();
    steps.push(transfer_diamond_to_frac(
        diamond,
        &format!("Transfer explicit HACD {diamond} to HacdFrac"),
    ));
    steps.extend(mint_ok(&format!(
        "explicit HACD {diamond} transfer to HacdFrac"
    )));
    steps.push(call_frac_as(
        MAIN_PWD,
        &format!("Confirm fractional deposit for {diamond}"),
        confirm_deposit_body(),
    ));
    steps.extend(mint_ok(&format!("fractional deposit for {diamond}")));
    steps.extend(assert_frac_state(
        MAIN_PWD,
        &format!("State after fractionalizing {diamond}"),
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));
    steps
}

fn register_market_flow(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deploy_all();
    steps.push(fund_user_step());
    steps.extend(mint_ok("secondary fraction buyer funding"));

    let protocol = "{p:hnft,t:DISK,m:21k,b:120,n:12345,i:v4market,op:mint}";
    steps.push(ensure_inscription_height(diamond));
    steps.extend(push_inscription_steps(diamond, protocol, "market metadata"));
    steps.extend(harness_assert_steps(
        "Parse explicit market diamond inscription",
        parse_valid_inscription_call(diamond, 0, "v4market"),
    ));

    steps.push(transfer_diamond_to_frac(
        diamond,
        &format!("Seller fractionalizes explicit HACD {diamond}"),
    ));
    steps.extend(mint_ok(&format!(
        "seller HACD {diamond} transfer to HacdFrac"
    )));
    steps.push(call_frac_as(
        MAIN_PWD,
        "Seller confirms fractional deposit",
        confirm_deposit_body(),
    ));
    steps.extend(mint_ok("seller fractional deposit"));
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "Seller state after fractionalization",
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));

    steps.push(call_frac_as(
        MAIN_PWD,
        "Seller transfers all fractions to buyer",
        transfer_fracs_body(USER_ADDR, FRAC_PER_HACD),
    ));
    steps.extend(mint_ok("seller-to-buyer fraction transfer"));
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "Seller state after fraction sale",
        0,
        FRAC_PER_HACD,
    ));
    steps.extend(assert_frac_state(
        USER_PWD,
        "Buyer state after fraction purchase",
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));

    steps.push(call_frac_as(
        USER_PWD,
        "Buyer redeems exact full fraction supply for original diamond",
        redeem_by_name_body(diamond),
    ));
    steps.extend(mint_ok("buyer exact full redemption"));
    steps.extend(assert_frac_state(
        USER_PWD,
        "Buyer state after redemption",
        0,
        0,
    ));

    steps.push(submit_action(
        USER_PWD,
        "Buyer transfers redeemed explicit diamond back to seller",
        act_dia_single_to(MAIN_ADDR, diamond),
    ));
    steps.extend(mint_ok("redeemed diamond ownership proof transfer"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.HACD.FRAC.MARKET",
            "V4 HACD fractional market flow",
            "Seller inscribes an explicit diamond, fractionalizes it, transfers all fractions to a buyer, and buyer redeems the exact original diamond.",
            ExpectedOutcome::Success,
        ),
        contracts: all_contracts(),
        steps,
    }));
}

fn register_identity_explicit_names(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let steps = {
        let mut steps = vec![submit_action(
            MAIN_PWD,
            &format!("Transfer explicit diamond {diamond} to secondary owner"),
            act_dia_single_to(USER_ADDR, diamond),
        )];
        steps.extend(mint_ok(&format!(
            "explicit diamond {diamond} transfer to secondary"
        )));
        steps.push(submit_action(
            USER_PWD,
            &format!("Secondary owner transfers exact explicit diamond {diamond} back"),
            act_dia_single_to(MAIN_ADDR, diamond),
        ));
        steps.extend(mint_ok(&format!(
            "explicit diamond {diamond} return transfer"
        )));
        steps
    };

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.IDENTITY.1",
            "Explicit HACD identity transfer",
            "Transfers by concrete diamond name in both directions, avoiding runner number-to-next-name mapping.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_identity_rejects_bad_names(registry: &mut TestRegistry) {
    let mut steps = deploy_parser_stack();
    steps.extend(harness_assert_steps(
        "Parser rejects wrong length, lowercase, and illegal-char diamond identities",
        "reject_bad_identity_shapes()".to_string(),
    ));
    steps.push(expect_step_failure(
        "Transfer nonexistent explicit diamond AAAAAA is rejected",
        submit_action(
            MAIN_PWD,
            "Transfer nonexistent explicit diamond AAAAAA must not fallback to runner allocator",
            act_dia_to(USER_ADDR, "AAAAAA"),
        ),
        Some("diamond status AAAAAA not found"),
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after nonexistent explicit diamond transfer rejection".to_string(),
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.IDENTITY.2",
            "Invalid HACD identity rejection",
            "Bad shape identities are rejected by parser harness; nonexistent explicit AAAAAA transfer must fail instead of falling back to runner mapping.",
            ExpectedOutcome::Success,
        ),
        contracts: parser_contracts(),
        steps,
    }));
}

fn register_non_owner_inscription_edit_fails(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let initial = "{p:hnft,t:DISK,i:owneronly,op:mint}";
    let edit = "{p:hnft,t:DISK,i:attackeredit,op:mint}";
    let mut steps = deploy_parser_stack();
    steps.push(ensure_inscription_height(diamond));
    steps.extend(push_inscription_steps(
        diamond,
        initial,
        "owner-only baseline",
    ));
    steps.extend(harness_assert_steps(
        "Verify owner baseline inscription before non-owner edit",
        parse_valid_inscription_call(diamond, 0, "owneronly"),
    ));
    steps.push(advance_blocks(
        200,
        "Advance beyond inscription cooldown before non-owner edit attempt",
    ));
    steps.push(expect_step_failure(
        "Non-owner HACD inscription edit is rejected",
        submit_inscription_action(
            USER_PWD,
            &format!("Non-owner attempts to edit HACD inscription on {diamond}"),
            act_insc_edit_with_cost(diamond, 0, edit, "1:246"),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after non-owner HACD inscription edit rejection".to_string(),
    });
    steps.extend(harness_assert_steps(
        "Verify original inscription text after non-owner edit rejection",
        parse_valid_inscription_call(diamond, 0, "owneronly"),
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.INSC.1",
            "Non-owner inscription edit fails",
            "Owner writes an inscription, then a different signer attempts DiaInscEdit and must fail.",
            ExpectedOutcome::Success,
        ),
        contracts: parser_contracts(),
        steps,
    }));
}

fn register_inscription_edit_boundaries(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let index0 = "{p:hnft,t:DISK,i:first,op:mint}";
    let index1 = "{p:hnft,t:DISK,i:second,op:mint}";
    let edited0 = "{p:hnft,t:DISK,i:firstedit,op:mint}";
    let edited1 = "{p:hnft,t:DISK,i:secondedit,op:mint}";
    let too_long = long_content(65);

    let mut steps = deploy_parser_stack();
    steps.push(ensure_inscription_height(diamond));
    steps.extend(push_inscription_steps(diamond, index0, "index-0"));
    steps.push(advance_blocks(
        200,
        "Advance beyond inscription push cooldown before index-1 push",
    ));
    steps.extend(push_inscription_steps(diamond, index1, "index-1"));
    steps.push(advance_blocks(
        200,
        "Advance beyond inscription push cooldown before index-0 edit",
    ));
    steps.extend(edit_inscription_steps(diamond, 0, edited0, "index-0"));
    steps.push(advance_blocks(
        200,
        "Advance beyond inscription edit cooldown before index-1 edit",
    ));
    steps.extend(edit_inscription_steps(diamond, 1, edited1, "index-1"));
    steps.extend(harness_assert_steps(
        "Parse edited inscription index 0",
        parse_valid_inscription_call(diamond, 0, "firstedit"),
    ));
    steps.extend(harness_assert_steps(
        "Parse edited inscription index 1",
        parse_valid_inscription_call(diamond, 1, "secondedit"),
    ));
    steps.push(advance_blocks(
        200,
        "Advance beyond edit cooldown before testing overlong content",
    ));
    steps.push(expect_step_failure(
        "Overlong HACD inscription edit is rejected",
        submit_inscription_action(
            MAIN_PWD,
            "Owner attempts overlong HACD inscription edit content",
            act_insc_edit_with_cost(diamond, 1, &too_long, "1:246"),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after overlong HACD inscription edit rejection".to_string(),
    });
    steps.extend(harness_assert_steps(
        "Verify inscription index 0 remains edited",
        parse_valid_inscription_call(diamond, 0, "firstedit"),
    ));
    steps.extend(harness_assert_steps(
        "Verify inscription index 1 remains edited after overlong rejection",
        parse_valid_inscription_call(diamond, 1, "secondedit"),
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.INSC.2",
            "Inscription edit index and length boundaries",
            "Pushes and edits two inscription indices successfully, then rejects content beyond BytesW1/fullnode limits.",
            ExpectedOutcome::Success,
        ),
        contracts: parser_contracts(),
        steps,
    }));
}

fn register_fractionalized_direct_transfer_fails(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deposit_one_steps(diamond);
    steps.push(expect_step_failure(
        "Locked diamond direct transfer is rejected",
        submit_action(
            MAIN_PWD,
            &format!("Original owner attempts direct transfer of locked diamond {diamond}"),
            act_dia_single_to(USER_ADDR, diamond),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after locked diamond direct transfer rejection".to_string(),
    });
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "State after locked diamond direct transfer rejection",
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));
    steps.push(TestStep::Verify {
        description: "HacdFrac still holds the locked diamond".to_string(),
        assertion: Assertion::BalanceEquals {
            address: "{{HacdFrac}}".to_string(),
            asset: "hacd".to_string(),
            expected: "1".to_string(),
        },
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.FRAC.1",
            "Locked diamond direct transfer fails",
            "After fractionalization, the original owner no longer owns the diamond and direct DiaSingleTrs must fail.",
            ExpectedOutcome::Success,
        ),
        contracts: frac_contracts(),
        steps,
    }));
}

fn register_full_redeem(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deposit_one_steps(diamond);
    steps.push(call_frac_as(
        MAIN_PWD,
        &format!("Redeem exact full fraction supply for {diamond}"),
        redeem_by_names_body(&[diamond]),
    ));
    steps.extend(mint_ok(&format!("exact full redemption for {diamond}")));
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "State after exact full redemption",
        0,
        0,
    ));
    steps.push(submit_action(
        MAIN_PWD,
        &format!("Transfer redeemed exact diamond {diamond} to secondary owner"),
        act_dia_single_to(USER_ADDR, diamond),
    ));
    steps.extend(mint_ok(&format!(
        "redeemed diamond {diamond} transfer proof"
    )));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.FRAC.2",
            "Exact full fraction redemption",
            "Redeeming exactly 10000 fractions returns the original named diamond and clears fraction accounting.",
            ExpectedOutcome::Success,
        ),
        contracts: frac_contracts(),
        steps,
    }));
}

fn register_short_redeem_fails(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deposit_one_steps(diamond);
    steps.push(call_frac_as(
        MAIN_PWD,
        "Move one fraction away so redeemer is short by one",
        transfer_fracs_body(USER_ADDR, 1),
    ));
    steps.extend(mint_ok("one-fraction transfer away from redeemer"));
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "State before short redemption attempt",
        FRAC_PER_HACD - 1,
        FRAC_PER_HACD,
    ));
    steps.push(expect_step_failure(
        "Short fraction redemption is rejected",
        call_frac_as(
            MAIN_PWD,
            &format!("Attempt redeeming {diamond} while short by one fraction"),
            redeem_by_name_body(diamond),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after short fraction redemption rejection".to_string(),
    });
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "Main state after short redemption rejection",
        FRAC_PER_HACD - 1,
        FRAC_PER_HACD,
    ));
    steps.extend(assert_frac_state(
        USER_PWD,
        "Buyer one-fraction state after short redemption rejection",
        1,
        FRAC_PER_HACD,
    ));
    steps.push(TestStep::Verify {
        description: "HacdFrac still holds diamond after short redemption rejection".to_string(),
        assertion: Assertion::BalanceEquals {
            address: "{{HacdFrac}}".to_string(),
            asset: "hacd".to_string(),
            expected: "1".to_string(),
        },
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.FRAC.3",
            "Short fraction redemption fails",
            "A redeemer with 9999 of 10000 fractions cannot withdraw the locked diamond.",
            ExpectedOutcome::Success,
        ),
        contracts: frac_contracts(),
        steps,
    }));
}

fn register_rent_expiry_redeem_fails(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deposit_one_steps(diamond);
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "State before fraction storage rent expiry",
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));
    steps.push(advance_blocks(
        125,
        "Advance beyond HacdFrac user balance storage rent window",
    ));
    steps.push(expect_step_failure(
        "Rent-expired fraction redemption is rejected",
        call_frac_as(
            MAIN_PWD,
            &format!("Attempt redeeming {diamond} after fraction storage rent expiry"),
            redeem_by_name_body(diamond),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after rent-expired fraction redemption rejection".to_string(),
    });
    steps.push(TestStep::Verify {
        description: "HacdFrac still holds locked diamond after rent-expired redeem rejection"
            .to_string(),
        assertion: Assertion::BalanceEquals {
            address: "{{HacdFrac}}".to_string(),
            asset: "hacd".to_string(),
            expected: "1".to_string(),
        },
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.FRAC.4",
            "Fraction storage rent expiry behavior",
            "After the fraction balance key rent window expires, redeeming should be explicitly rejected rather than silently minting value.",
            ExpectedOutcome::Success,
        ),
        contracts: frac_contracts(),
        steps,
    }));
}

fn register_repeat_fractionalize_fails(registry: &mut TestRegistry) {
    let diamond = diamonds::next();
    let mut steps = deposit_one_steps(diamond);
    steps.push(expect_step_failure(
        "Repeated fractionalization transfer is rejected",
        transfer_diamond_to_frac(
            diamond,
            &format!("Attempt to fractionalize already locked diamond {diamond} again"),
        ),
        None,
    ));
    steps.push(TestStep::MintBlockDrain {
        description: "Drain after repeated fractionalization rejection".to_string(),
    });
    steps.extend(assert_frac_state(
        MAIN_PWD,
        "State after repeated fractionalization rejection",
        FRAC_PER_HACD,
        FRAC_PER_HACD,
    ));
    steps.push(TestStep::Verify {
        description: "HacdFrac still holds one locked diamond after repeat rejection".to_string(),
        assertion: Assertion::BalanceEquals {
            address: "{{HacdFrac}}".to_string(),
            asset: "hacd".to_string(),
            expected: "1".to_string(),
        },
    });

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.HACD.FRAC.5",
            "Repeated fractionalization fails",
            "The same named HACD cannot be deposited into HacdFrac twice while already locked.",
            ExpectedOutcome::Success,
        ),
        contracts: frac_contracts(),
        steps,
    }));
}
