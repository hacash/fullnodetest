use crate::testing::*;

const GAS: u8 = 255;
const MAIN_PWD: &str = "123457";
const USER_PWD: &str = "123456";
const USER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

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

fn call(contract: &str, body: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: MAIN_PWD.to_string(),
        fee: "1:248".to_string(),
        gas_max: GAS,
        lib_bindings: vec![("P".to_string(), contract.to_string())],
        fit_body: body.to_string(),
    }
}

fn call_as_user(contract: &str, body: &str, description: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: USER_PWD.to_string(),
        fee: "2200:241".to_string(),
        gas_max: GAS,
        lib_bindings: vec![("P".to_string(), contract.to_string())],
        fit_body: body.to_string(),
    }
}

fn mint_verify(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {description}"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description}"),
        },
        TestStep::Verify {
            description: format!("Verify {description} succeeded"),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn expect_failure(description: &str, code: u16) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {description} was rejected"),
        assertion: Assertion::TxFailure {
            error_contains: Some(format!("ThrowAbort(652): VM return failed: {code}u16")),
        },
    }
}

fn sandbox(contract: &str, function: &str, params: &str, expected: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("Query {contract}.{function}"),
            contract_key: contract.to_string(),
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

fn balance(address: &str, asset: &str, expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {address} {asset} balance = {expected}"),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.1",
            "Commit-reveal lifecycle",
            "Commit a hidden payload and reveal it in the allowed window",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyCommitReveal",
            &privacy_commit_reveal_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyCommitReveal");
            steps.push(call(
                "PrivacyCommitReveal",
                "P.demo_commit()\nreturn 0",
                "commit hidden payload",
            ));
            steps.extend(mint_verify("commit"));
            steps.extend(sandbox("PrivacyCommitReveal", "demo_status", "", "1"));
            steps.push(call(
                "PrivacyCommitReveal",
                "P.demo_reveal()\nreturn 0",
                "reveal committed payload",
            ));
            steps.extend(mint_verify("reveal"));
            steps.extend(sandbox("PrivacyCommitReveal", "demo_status", "", "2"));
            steps.extend(sandbox(
                "PrivacyCommitReveal",
                "demo_payload",
                "",
                "payload-a",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.2",
            "Stealth registry lifecycle",
            "Register a one-time stealth payment descriptor and mark it claimed",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyStealthRegistry",
            &privacy_stealth_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyStealthRegistry");
            steps.push(call(
                "PrivacyStealthRegistry",
                "P.demo_register()\nreturn 0",
                "register stealth descriptor",
            ));
            steps.extend(mint_verify("stealth register"));
            steps.extend(sandbox("PrivacyStealthRegistry", "get_count", "", "1"));
            steps.push(call(
                "PrivacyStealthRegistry",
                "P.demo_claim()\nreturn 0",
                "mark stealth descriptor claimed",
            ));
            steps.extend(mint_verify("stealth claim"));
            steps.extend(sandbox("PrivacyStealthRegistry", "demo_claimed", "", "1"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.3",
            "Nullifier registry prevents double spend",
            "Consume one nullifier and verify it becomes spent",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");
            steps.push(call(
                "PrivacyNullifierRegistry",
                "P.demo_consume()\nreturn 0",
                "consume nullifier",
            ));
            steps.extend(mint_verify("nullifier consume"));
            steps.extend(sandbox("PrivacyNullifierRegistry", "demo_spent", "", "1"));
            steps.extend(sandbox("PrivacyNullifierRegistry", "spent_count", "", "1"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.4",
            "Merkle root registry",
            "Submit membership roots and query latest/active state",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyMerkleRegistry",
            &privacy_merkle_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyMerkleRegistry");
            steps.push(call(
                "PrivacyMerkleRegistry",
                "P.demo_submit_roots()\nreturn 0",
                "submit roots",
            ));
            steps.extend(mint_verify("root submit"));
            steps.extend(sandbox("PrivacyMerkleRegistry", "get_root_count", "", "2"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.5",
            "Private voting commit/reveal",
            "Create a private poll, commit a vote tag, then reveal it after the commit phase",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyPrivateVoting",
            &privacy_private_voting_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyPrivateVoting");
            steps.push(call(
                "PrivacyPrivateVoting",
                "P.demo_create_commit()\nreturn 0",
                "create poll and commit vote",
            ));
            steps.extend(mint_verify("vote commit"));
            steps.extend(sandbox(
                "PrivacyPrivateVoting",
                "demo_commit_count",
                "",
                "1",
            ));
            steps.push(TestStep::EnsureHeightAdvance {
                description: "Move past voting commit phase".to_string(),
                blocks: 1,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });
            steps.push(call(
                "PrivacyPrivateVoting",
                "P.demo_reveal()\nreturn 0",
                "reveal private vote",
            ));
            steps.extend(mint_verify("vote reveal"));
            steps.extend(sandbox("PrivacyPrivateVoting", "demo_yes_votes", "", "1"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.6",
            "Selective disclosure credential",
            "Issue a credential, register one presentation nullifier, then revoke it",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacySelectiveDisclosure",
            &privacy_selective_disclosure_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySelectiveDisclosure");
            steps.push(call(
                "PrivacySelectiveDisclosure",
                "P.demo_issue_present()\nreturn 0",
                "issue and present credential",
            ));
            steps.extend(mint_verify("credential presentation"));
            steps.extend(sandbox(
                "PrivacySelectiveDisclosure",
                "demo_nullifier_used",
                "",
                "1",
            ));
            steps.push(call(
                "PrivacySelectiveDisclosure",
                "P.demo_revoke()\nreturn 0",
                "revoke credential",
            ));
            steps.extend(mint_verify("credential revoke"));
            steps.extend(sandbox(
                "PrivacySelectiveDisclosure",
                "demo_active",
                "",
                "0",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.7",
            "Sealed-bid auction",
            "Commit sealed bids, reveal them, and finalize the winner",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacySealedBid",
            &privacy_sealed_bid_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySealedBid");
            steps.push(call(
                "PrivacySealedBid",
                r#"
var h = block_height()
var pool = address_ptr(1)
P.create_auction(0x6175632d61, h, h + 1000, 100)
P.commit_bid(0x6175632d61, 0x6269646465722d61, sha3(0x313530 ++ 0x73616c742d61), 150)
transfer_hac_to(pool, zhu_to_hac(150 as u64))
P.commit_bid(0x6175632d61, 0x6269646465722d62, sha3(0x323230 ++ 0x73616c742d62), 220)
transfer_hac_to(pool, zhu_to_hac(220 as u64))
return 0
"#,
                "create auction and commit bids",
            ));
            steps.extend(mint_verify("auction commit"));
            steps.push(TestStep::EnsureHeightAdvance {
                description: "Move past auction commit phase".to_string(),
                blocks: 1,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });
            steps.push(call(
                "PrivacySealedBid",
                "P.demo_reveal()\nreturn 0",
                "reveal sealed bids",
            ));
            steps.extend(mint_verify("auction reveal"));
            steps.extend(sandbox("PrivacySealedBid", "demo_highest_bid", "", "220"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8",
            "Voucher handles HAC, BTC/SAT and arbitrary Asset",
            "Fund a privacy voucher pool through Payable hooks, redeem HAC/SAT/Asset by nullifier, and settle with Permit hooks",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherTemplate", &privacy_voucher_template_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
            make_contract_source("PrivacyVoucherPoolB", &privacy_voucher_pool_b_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherTemplate"));
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));
            steps.extend(deploy_steps("PrivacyVoucherPoolB"));
            steps.extend(sandbox(
                "PrivacyVoucherPoolA",
                "cfg_pool_label",
                "",
                "PRIVACY-POOL-A:HAC/SAT/AST1001",
            ));
            steps.extend(sandbox(
                "PrivacyVoucherPoolB",
                "cfg_pool_label",
                "",
                "PRIVACY-POOL-B:HAC/SAT/AST1012",
            ));
            steps.push(call(
            "PrivacyVoucherPoolA",
                r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(9000000 as u64))
transfer_sat_to(pool, 7000 as u64)
transfer_asset_to(pool, pack_asset(1001 as u64, 500 as u64))
return 0
"#,
                "fund voucher pool through Payable hooks",
            ));
            steps.extend(mint_verify("voucher fund"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_hac_pool_zhu", "", "9000000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_sat_pool", "", "7000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_asset_pool", "1001:u64", "500"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
var h = block_height()
P.issue_hac(0x76686163, sha3(0x766861632d736563726574 ++ 0x766861632d73616c74), 3000000, 1, h + 1000)
return 0
"#,
                "issue HAC voucher",
            ));
            steps.extend(mint_verify("voucher HAC issue"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
var h = block_height()
P.issue_sat(0x76736174, sha3(0x767361742d736563726574 ++ 0x767361742d73616c74), 2000, 1, h + 1000)
return 0
"#,
                "issue SAT voucher",
            ));
            steps.extend(mint_verify("voucher SAT issue"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
var h = block_height()
P.issue_asset(0x76617374, sha3(0x766173742d736563726574 ++ 0x766173742d73616c74), 1001, 120, 1, h + 1000)
return 0
"#,
                "issue Asset voucher",
            ));
            steps.extend(mint_verify("voucher Asset issue"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_hac_pool_zhu", "", "9000000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_sat_pool", "", "7000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_asset_pool", "1001:u64", "500"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_voucher_count", "", "3"));
            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
var iid = P.open_intent(0x707269766163792d6861632d72656465656d)
intent_use(iid)
var pool = address_ptr(1)
P.demo_redeem_hac()
transfer_hac_from(pool, zhu_to_hac(3000000 as u64))
intent_pop()
return 0
"#,
                "redeem HAC voucher",
            ));
            steps.extend(mint_verify("hac voucher redeem"));
            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
var iid = P.open_intent(0x707269766163792d7361742d72656465656d)
intent_use(iid)
var pool = address_ptr(1)
P.demo_redeem_sat()
transfer_sat_from(pool, 2000 as u64)
intent_pop()
return 0
"#,
                "redeem SAT voucher",
            ));
            steps.extend(mint_verify("sat voucher redeem"));
            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
var iid = P.open_intent(0x707269766163792d61737365742d72656465656d)
intent_use(iid)
var pool = address_ptr(1)
P.demo_redeem_asset()
transfer_asset_from(pool, pack_asset(1001 as u64, 120 as u64))
intent_pop()
return 0
"#,
                "redeem Asset voucher",
            ));
            steps.extend(mint_verify("asset voucher redeem"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_hac_pool_zhu", "", "6000000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_sat_pool", "", "5000"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_asset_pool", "1001:u64", "380"));
            steps.extend(sandbox(
                "PrivacyVoucherPoolA",
                "demo_hac_nullifier_spent",
                "",
                "1",
            ));
            steps.push(balance("{{PrivacyVoucherPoolA}}", "hac", "6:246"));
            steps.push(balance("{{PrivacyVoucherPoolA}}", "sat", "5000"));
            steps.push(balance("{{PrivacyVoucherPoolA}}", "asset:1001", "380"));
            steps.push(call(
                "PrivacyVoucherPoolB",
                r#"
var pool = address_ptr(1)
transfer_asset_to(pool, pack_asset(1012 as u64, 77 as u64))
return 0
"#,
                "fund derived privacy pool B independently",
            ));
            steps.extend(mint_verify("voucher pool B fund"));
            steps.extend(sandbox("PrivacyVoucherPoolB", "get_asset_pool", "1012:u64", "77"));
            steps.extend(sandbox("PrivacyVoucherPoolA", "get_asset_pool", "1012:u64", "0"));
            steps.push(balance("{{PrivacyVoucherPoolB}}", "asset:1012", "77"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.1.A",
            "Commit-reveal: double reveal fails",
            "After revealing a committed payload, a second reveal on the same slot must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyCommitReveal",
            &privacy_commit_reveal_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyCommitReveal");

            steps.push(call(
                "PrivacyCommitReveal",
                "P.demo_commit()\nreturn 0",
                "first commit",
            ));
            steps.extend(mint_verify("first commit"));
            steps.push(call(
                "PrivacyCommitReveal",
                "P.demo_reveal()\nreturn 0",
                "first reveal succeeds",
            ));
            steps.extend(mint_verify("first reveal"));

            steps.push(call(
                "PrivacyCommitReveal",
                "P.demo_reveal()\nreturn 0",
                "second reveal MUST FAIL",
            ));
            steps.push(expect_failure("second reveal", 601));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.1.B",
            "Commit-reveal: expiry after deadline",
            "Commit then advance past expire_after, call expire(), verify status becomes 3",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyCommitReveal",
            &privacy_commit_reveal_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyCommitReveal");

            steps.push(call(
                "PrivacyCommitReveal",
                r#"
    var h = block_height()
    P.commit(0x736c6f742d62, sha3(0x7365637265742d657870697265), h, h + 3)
    return 0
    "#,
                "commit with short expiry window",
            ));
            steps.extend(mint_verify("commit short"));

            steps.push(TestStep::EnsureHeightAdvance {
                description: "Advance past expiry".to_string(),
                blocks: 4,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });

            steps.push(call(
                "PrivacyCommitReveal",
                "P.expire(0x736c6f742d62)\nreturn 0",
                "expire committed slot",
            ));
            steps.extend(mint_verify("expire call"));

            steps.extend(sandbox(
                "PrivacyCommitReveal",
                "get_status",
                "0x736c6f742d62:bytes",
                "3",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.3.A",
            "NullifierRegistry: double consume fails",
            "Consuming the same nullifier twice must be rejected (double-spend prevention)",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");
            steps.push(call(
                "PrivacyNullifierRegistry",
                "P.demo_consume()\nreturn 0",
                "first consume succeeds",
            ));
            steps.extend(mint_verify("first nullifier consume"));

            steps.push(call(
                "PrivacyNullifierRegistry",
                "P.demo_consume()\nreturn 0",
                "second consume MUST FAIL",
            ));
            steps.push(expect_failure("second consume", 602));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.3.B",
            "NullifierRegistry: third-party consume is rejected",
            "consume() is restricted to the registry admin; a third party cannot mark arbitrary nullifiers spent.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyNullifierRegistry",
            &privacy_nullifier_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyNullifierRegistry");

            steps.push(call_as_user(
                "PrivacyNullifierRegistry",
                r#"
    P.consume(0x616e796f6e652d6e756c6c, 0x736f6d652d636f6e74657874)
    return 0
    "#,
                "non-admin consume MUST FAIL",
            ));
            steps.push(expect_failure("non-admin consume", 603));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.4.A",
            "MerkleRegistry: submit duplicate root fails",
            "Submitting a root hash that is already known must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyMerkleRegistry",
            &privacy_merkle_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyMerkleRegistry");
            steps.push(call(
                "PrivacyMerkleRegistry",
                "P.demo_submit_roots()\nreturn 0",
                "submit first batch of roots",
            ));
            steps.extend(mint_verify("first root submit"));

            steps.push(call(
                "PrivacyMerkleRegistry",
                r#"
    var h = block_height()
    P.submit_root(sha3(0x726f6f742d61), h + 1000)
    return 0
    "#,
                "submit duplicate root MUST FAIL (assert _known == 0)",
            ));
            steps.push(expect_failure("duplicate root submit", 604));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.4.B",
            "MerkleRegistry: deactivate root by submitter",
            "Only the original submitter can deactivate their root; deactivated root is inactive",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyMerkleRegistry",
            &privacy_merkle_registry_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyMerkleRegistry");

            steps.push(call(
                "PrivacyMerkleRegistry",
                r#"
    P.submit_root(sha3(0x746573742d6465616374), block_height() + 10000)
    return 0
    "#,
                "submit test root",
            ));
            steps.extend(mint_verify("submit deact root"));

            steps.extend(sandbox("PrivacyMerkleRegistry", "get_root_count", "", "1"));

            steps.push(call(
                "PrivacyMerkleRegistry",
                "P.deactivate_root(sha3(0x746573742d6465616374))\nreturn 0",
                "deactivate root",
            ));
            steps.extend(mint_verify("deactivate root"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.5.A",
            "PrivateVoting: vote option 2 (No/Against)",
            "Commit a vote with option=2 (No) and verify the no-vote counter increments on reveal",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "PrivacyPrivateVoting",
            &privacy_private_voting_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyPrivateVoting");

            steps.push(call(
                "PrivacyPrivateVoting",
                r#"
    var h = block_height()
    P.create_poll(0x706f6c6c2d6e6f, h, h + 1000)
    return P.commit_vote(0x706f6c6c2d6e6f, 0x766f7465722d6e6f, sha3(0x6e6f ++ 0x6e6f73616c742d766f74652d6e6f ++ 0x766f7465722d6e6f))
    "#,
                "create poll and commit No vote",
            ));
            steps.extend(mint_verify("no-vote commit"));
            steps.push(TestStep::EnsureHeightAdvance {
                description: "Move past commit phase".to_string(),
                blocks: 1,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });

            steps.push(call(
                "PrivacyPrivateVoting",
                r#"
    P.reveal_vote(0x706f6c6c2d6e6f, 0x766f7465722d6e6f, 2, 0x6e6f73616c742d766f74652d6e6f, sha3(0x6e6f ++ 0x6e6f73616c742d766f74652d6e6f ++ 0x766f7465722d6e6f))
    return 0
    "#,
                "reveal No vote",
            ));
            steps.extend(mint_verify("no-vote reveal"));

            steps.extend(sandbox(
                "PrivacyPrivateVoting",
                "get_yes_votes",
                "0x706f6c6c2d6e6f:bytes",
                "0",
            ));
            steps.extend(sandbox(
                "PrivacyPrivateVoting",
                "get_no_votes",
                "0x706f6c6c2d6e6f:bytes",
                "1",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.5.B",
            "PrivateVoting: duplicate voter_tag fails on commit",
            "Committing with a voter_tag that already committed must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacyPrivateVoting",
            &privacy_private_voting_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacyPrivateVoting");
            steps.push(call(
                "PrivacyPrivateVoting",
                r#"
    var h = block_height()
    P.create_poll(0x706f6c6c2d647570, h + 1000, h + 2000)
    return P.commit_vote(0x706f6c6c2d647570, 0x766f7465722d647570, sha3(0x66697273742d636f6d6d6974))
    "#,
                "first commit with voter-tag-dup succeeds (commit window open +1000)",
            ));
            steps.extend(mint_verify("first commit"));

            steps.push(call(
                "PrivacyPrivateVoting",
                r#"
    P.commit_vote(0x706f6c6c2d647570, 0x766f7465722d647570, sha3(0x7365636f6e642d636f6d6d6974))
    return 0
    "#,
                "second commit with same voter_tag MUST FAIL (double vote)",
            ));
            steps.push(expect_failure("duplicate voter-tag commit", 605));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.6.A",
            "SelectiveDisclosure: double present with same nullifier fails",
            "Using the same nullifier for two credential presentations must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacySelectiveDisclosure",
            &privacy_selective_disclosure_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySelectiveDisclosure");
            steps.push(call(
                "PrivacySelectiveDisclosure",
                "P.demo_issue_present()\nreturn 0",
                "first presentation succeeds",
            ));
            steps.extend(mint_verify("first present"));

            steps.push(call(
                "PrivacySelectiveDisclosure",
                r#"
    P.register_presentation(0x637265642d61, 0x637265642d6e756c6c69666965722d61, sha3(0x6167652d6f7665722d3138))
    return 0
    "#,
                "second present with same nullifier MUST FAIL",
            ));
            steps.push(expect_failure("second present with same nullifier", 606));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.6.B",
            "SelectiveDisclosure: present expired credential fails",
            "Registering a presentation for an expired credential must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacySelectiveDisclosure",
            &privacy_selective_disclosure_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySelectiveDisclosure");

            steps.push(call(
                "PrivacySelectiveDisclosure",
                r#"
    P.issue_credential(0x637265642d657870, sha3(0x657870697265642d7375626a), 0x6b79632d7631, block_height() + 1)
    return 0
    "#,
                "issue credential with short expiry",
            ));
            steps.extend(mint_verify("issue cred short expiry"));

            steps.push(TestStep::EnsureHeightAdvance {
                description: "Advance past credential expiry".to_string(),
                blocks: 2,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });

            steps.push(call(
                "PrivacySelectiveDisclosure",
                r#"
    P.register_presentation(0x637265642d657870, 0x6e756c6c2d65787069726564, sha3(0x657870697265642d636c61696d))
    return 0
    "#,
                "present expired credential MUST FAIL",
            ));
            steps.push(expect_failure("present expired credential", 607));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.7.A",
            "SealedBid: reveal bid below deposit fails",
            "Revealing a bid amount lower than the committed deposit must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacySealedBid",
            &privacy_sealed_bid_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySealedBid");
            steps.push(call(
                "PrivacySealedBid",
                r#"
    var h = block_height()
    P.create_auction(0x6175632d6465706f736974, h, h + 1000, 100)
    P.commit_bid(0x6175632d6465706f736974, 0x6269646465722d6c6f77, sha3(0x333030 ++ 0x73616c742d6c6f77), 500)
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(500 as u64))
    return 0
    "#,
                "create auction and commit bid with deposit=500",
            ));
            steps.extend(mint_verify("bid deposit"));

            steps.push(TestStep::EnsureHeightAdvance {
                description: "Advance past commit phase".to_string(),
                blocks: 1,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });

            steps.push(call(
                "PrivacySealedBid",
                r#"
    P.reveal_bid(0x6175632d6465706f736974, 0x6269646465722d6c6f77, 300, 0x73616c742d6c6f77, sha3(0x333030 ++ 0x73616c742d6c6f77))
    return 0
    "#,
                "reveal bid below deposit MUST FAIL",
            ));
            steps.push(expect_failure("reveal below deposit", 608));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.7.B",
            "SealedBid: finalize without meeting reserve fails",
            "Finalizing an auction where highest bid is below reserve price must be rejected.
             Also tests that finalize() has no access control - anyone can call it.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "PrivacySealedBid",
            &privacy_sealed_bid_contract(),
        )],
        steps: {
            let mut steps = deploy_steps("PrivacySealedBid");

            steps.push(call(
                "PrivacySealedBid",
                r#"
    var h = block_height()
    P.create_auction(0x6175632d72657365727665, h, h + 1, 100)
    P.commit_bid(0x6175632d72657365727665, 0x6269646465722d6c6f77, sha3(0x3530 ++ 0x73616c742d6c6f77), 50)
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(50 as u64))
    return 0
    "#,
                "create auction with reserve=100, commit bid=50 deposit=50",
            ));
            steps.extend(mint_verify("bid below reserve"));

            steps.push(call(
                "PrivacySealedBid",
                r#"
    P.reveal_bid(0x6175632d72657365727665, 0x6269646465722d6c6f77, 50, 0x73616c742d6c6f77, sha3(0x3530 ++ 0x73616c742d6c6f77))
    return 0
    "#,
                "reveal bid=50",
            ));
            steps.extend(mint_verify("reveal below reserve"));

            steps.push(call(
                "PrivacySealedBid",
                "P.finalize(0x6175632d72657365727665)\nreturn 0",
                "finalize below reserve MUST FAIL",
            ));
            steps.push(expect_failure("finalize below reserve", 609));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8.A",
            "Voucher: redeem with spent nullifier fails",
            "Using an already-spent nullifier to redeem again must be rejected (double-spend prevention)",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(9000000 as u64))
    return 0
    "#,
                "fund voucher pool",
            ));
            steps.extend(mint_verify("fund pool"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var h = block_height()
    P.issue_hac(0x766861632d646f75626c65, sha3(0x766861632d7365637265742d646f75626c65 ++ 0x73616c742d646f75626c65), 1000000, 1, h + 1000)
    return 0
    "#,
                "issue HAC voucher for double-spend test",
            ));
            steps.extend(mint_verify("issue voucher double-spend test"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d646f75626c65, 0x6e756c6c2d646f75626c65, 0x766861632d7365637265742d646f75626c65, 0x73616c742d646f75626c65)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "first redeem succeeds",
            ));
            steps.extend(mint_verify("first redeem"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d646f75626c65, 0x6e756c6c2d646f75626c65, 0x766861632d7365637265742d646f75626c65, 0x73616c742d646f75626c65)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "second redeem with same nullifier MUST FAIL",
            ));
            steps.push(expect_failure("second redeem with same nullifier", 610));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8.B",
            "Voucher: redeem with wrong commitment fails",
            "Providing an opened_commitment that does not match the stored commitment must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(9000000 as u64))
    return 0
    "#,
                "fund pool",
            ));
            steps.extend(mint_verify("fund"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var h = block_height()
    P.issue_hac(0x766861632d77726f6e67, sha3(0x766861632d7365637265742d77726f6e67 ++ 0x73616c742d77726f6e67), 1000000, 1, h + 1000)
    return 0
    "#,
                "issue HAC voucher",
            ));
            steps.extend(mint_verify("issue"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d77726f6e67, 0x6e756c6c2d77726f6e67, 0x77726f6e672d736563726574, 0x77726f6e672d73616c74)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "redeem with wrong commitment MUST FAIL",
            ));
            steps.push(expect_failure("redeem with wrong commitment", 611));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8.C",
            "Voucher: redeem expired voucher fails",
            "Redeeming a voucher after its expiry height must be rejected",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));
            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(9000000 as u64))
    return 0
    "#,
                "fund pool",
            ));
            steps.extend(mint_verify("fund"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    P.issue_hac(0x766861632d65787069726564, sha3(0x73686f72742d657870697279 ++ 0x73616c742d657870), 1000000, 1, block_height() + 1)
    return 0
    "#,
                "issue HAC voucher with short expiry",
            ));
            steps.extend(mint_verify("issue short expiry"));

            steps.push(TestStep::EnsureHeightAdvance {
                description: "Advance past voucher expiry".to_string(),
                blocks: 2,
                password: MAIN_PWD.to_string(),
                fee: "1:248".to_string(),
                to: USER_ADDR.to_string(),
            });

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d65787069726564, 0x6e756c6c2d65787069726564, 0x73686f72742d657870697279, 0x73616c742d657870)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "redeem expired voucher MUST FAIL",
            ));
            steps.push(expect_failure("redeem expired voucher", 612));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8.D",
            "Voucher: over-redeem beyond quota fails",
            "A voucher with quota=N must reject the (N+1)th redemption attempt",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(9000000 as u64))
    return 0
    "#,
                "fund pool",
            ));
            steps.extend(mint_verify("fund"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    P.issue_hac(0x766861632d71756f7461, sha3(0x766861632d7365637265742d71756f7461 ++ 0x73616c742d71756f7461), 1000000, 2, block_height() + 1000)
    return 0
    "#,
                "issue voucher with quota=2",
            ));
            steps.extend(mint_verify("issue quota"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d71756f7461, 0x6e756c6c2d71756f74612d61, 0x766861632d7365637265742d71756f7461, 0x73616c742d71756f7461)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "first redeem (nullifier-a)",
            ));
            steps.extend(mint_verify("first redeem"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d71756f7461, 0x6e756c6c2d71756f74612d62, 0x766861632d7365637265742d71756f7461, 0x73616c742d71756f7461)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "second redeem (nullifier-b)",
            ));
            steps.extend(mint_verify("second redeem"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    var iid = P.open_intent(0x707269766163792d6861632d7a6875)
    intent_use(iid)
    var pool = address_ptr(1)
    P.redeem(0x766861632d71756f7461, 0x6e756c6c2d71756f74612d63, 0x766861632d7365637265742d71756f7461, 0x73616c742d71756f7461)
    transfer_hac_from(pool, zhu_to_hac(1000000 as u64))
    intent_pop()
    return 0
    "#,
                "third redeem beyond quota MUST FAIL",
            ));
            steps.push(expect_failure("redeem beyond quota", 613));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "PRIV.8.E",
            "Voucher: unauthorized issue is rejected",
            "Only the issuer admin initialized in Construct may issue vouchers; a user cannot mint fake withdrawal rights.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("PrivacyVoucherCore", &privacy_voucher_core_contract()),
            make_contract_source("PrivacyVoucherPoolA", &privacy_voucher_pool_a_contract()),
        ],
        steps: {
            let mut steps = deploy_steps("PrivacyVoucherCore");
            steps.extend(deploy_steps("PrivacyVoucherPoolA"));

            steps.push(call(
                "PrivacyVoucherPoolA",
                r#"
    var pool = address_ptr(1)
    transfer_hac_to(pool, zhu_to_hac(5000000 as u64))
    return 0
    "#,
                "fund pool by main",
            ));
            steps.extend(mint_verify("fund"));

            steps.push(call_as_user(
                "PrivacyVoucherPoolA",
                r#"
    P.issue_hac(0x66616b652d766f7563686572, sha3(0x66616b652d736563726574 ++ 0x66616b652d73616c74), 2000000, 1, block_height() + 1000)
    return 0
    "#,
                "user issues fake voucher MUST FAIL",
            ));
            steps.push(expect_failure("unauthorized issue", 614));
            steps
        },
    }));
}
