use crate::testing::*;
use field::Address;
use sys::Account;

const PASS: &str = "123457";

fn main_addr() -> String {
    let acc = Account::create_by_password(PASS).unwrap();
    Address::from(*acc.address()).to_readable()
}

fn second_signer() -> String {
    let acc = Account::create_by_password("grd_second_signer").unwrap();
    Address::from(*acc.address()).to_readable()
}

fn guard_tx(description: &str, actions: Vec<ActionData>) -> Vec<TestStep> {
    vec![
        TestStep::SubmitTransaction {
            description: description.to_string(),
            password: PASS.to_string(),
            fee: "1:248".to_string(),
            gas_max: 0,
            actions,
        },
        TestStep::MintBlock {
            description: "Mint the guard transaction".to_string(),
        },
    ]
}

fn tiny_transfer_action() -> ActionData {
    ActionData::new(
        1,
        "HacToTrs",
        serde_json::json!({ "to": main_addr(), "zhu": 1 }),
    )
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the guard outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

fn register_guard(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    actions: Vec<ActionData>,
    expected: Option<&str>,
) {
    let mut steps = guard_tx(description, actions);
    steps.push(verify(expected));
    let outcome = if expected.is_some() {
        ExpectedOutcome::Failure
    } else {
        ExpectedOutcome::Success
    };
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Permission,
            outcome,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_guard(
        registry,
        "GRD.1",
        "ChainAllow passes on the matching chain",
        "A chain list containing the active chain id (1) lets the transaction through",
        vec![
            ActionData::new(
                0x0411,
                "ChainAllow",
                serde_json::json!({ "chains": [0, 1, 2] }),
            ),
            tiny_transfer_action(),
        ],
        None,
    );
    register_guard(
        registry,
        "GRD.2",
        "ChainAllow rejects a foreign chain",
        "A chain list without the active chain id reverts with the exact mismatch diagnostic",
        vec![
            ActionData::new(
                0x0411,
                "ChainAllow",
                serde_json::json!({ "chains": [7, 9] }),
            ),
            tiny_transfer_action(),
        ],
        Some("transaction must belong to chains 7,9 but on chain 1"),
    );

    register_guard(
        registry,
        "GRD.3",
        "HeightScope passes inside the window",
        "A window starting at height 1 covers every testnet height",
        vec![
            ActionData::new(
                0x0412,
                "HeightScope",
                serde_json::json!({ "start": 1, "end": 0 }),
            ),
            tiny_transfer_action(),
        ],
        None,
    );
    register_guard(
        registry,
        "GRD.4",
        "HeightScope rejects an expired window",
        "A window that ended at height 1 rejects any later transaction",
        vec![
            ActionData::new(
                0x0412,
                "HeightScope",
                serde_json::json!({ "start": 1, "end": 1 }),
            ),
            tiny_transfer_action(),
        ],
        Some("transaction must be submitted in height between 1 and 1"),
    );
    register_guard(
        registry,
        "GRD.5",
        "HeightScope rejects an inverted window",
        "start greater than end (non-zero) fails structurally before the height check",
        vec![
            ActionData::new(
                0x0412,
                "HeightScope",
                serde_json::json!({ "start": 500, "end": 100 }),
            ),
            tiny_transfer_action(),
        ],
        Some("left height 500 cannot exceed right height 100"),
    );

    register_guard(
        registry,
        "GRD.6",
        "BalanceFloor passes above the floor",
        "The funded main account clears a 1-zhu HAC floor",
        vec![
            ActionData::new(
                0x0413,
                "BalanceFloor",
                serde_json::json!({ "addr": main_addr(), "hacash": "1:248" }),
            ),
            tiny_transfer_action(),
        ],
        None,
    );
    register_guard(
        registry,
        "GRD.7",
        "BalanceFloor rejects below the floor",
        "A floor beyond the account balance reverts with the exact shortfall diagnostic",
        vec![
            ActionData::new(
                0x0413,
                "BalanceFloor",
                serde_json::json!({ "addr": main_addr(), "hacash": "99999999:248" }),
            ),
            tiny_transfer_action(),
        ],
        Some("is lower than floor"),
    );
    register_guard(
        registry,
        "GRD.8",
        "BalanceFloor rejects an empty floor",
        "All-zero floors are structurally invalid rather than vacuously true",
        vec![
            ActionData::new(
                0x0413,
                "BalanceFloor",
                serde_json::json!({ "addr": main_addr() }),
            ),
            tiny_transfer_action(),
        ],
        Some("balance floor is empty"),
    );

    {
        let steps = vec![
            TestStep::CallContractFitshTxActions {
                description: "Require the second signer and sign with it".to_string(),
                password: PASS.to_string(),
                extra_signers: vec!["grd_second_signer".to_string()],
                fee: "".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: "return 0".to_string(),
                actions: vec![],
            },
            TestStep::MintBlock {
                description: "Mint the multi-signer guard transaction".to_string(),
            },
            verify(None),
        ];
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "GRD.9",
                "RequiredSigners passes with the extra signer present",
                "E disjoint from R0 and actually signed lets the guard pass",
                TestCategory::Permission,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: vec![],
            steps,
        }));
    }

    register_guard(
        registry,
        "GRD.9.1",
        "RequiredSigners overlapping R0 rejected (masked diagnostic)",
        "An entry equal to the tx main address breaks deterministic_signers; the mempool reports purity 0",
        vec![
            ActionData::new(
                0x0414,
                "RequiredSigners",
                serde_json::json!({ "signers": [main_addr()] }),
            ),
            tiny_transfer_action(),
        ],
        Some("is too low"),
    );

    register_guard(
        registry,
        "GRD.10",
        "all-GUARD transaction rejected",
        "A transaction whose only action is a guard fails the topology precheck",
        vec![ActionData::new(
            0x0411,
            "ChainAllow",
            serde_json::json!({ "chains": [1] }),
        )],
        Some("tx actions cannot be all GUARD"),
    );

    register_guard(
        registry,
        "GRD.11",
        "RequiredSigners without the matching signature rejected",
        "E must be signed: an unsigned extra signer breaks the deterministic set D",
        vec![
            ActionData::new(
                0x0414,
                "RequiredSigners",
                serde_json::json!({ "signers": [second_signer()] }),
            ),
            tiny_transfer_action(),
        ],
        Some("deterministic signer"),
    );
}
