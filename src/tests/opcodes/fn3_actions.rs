use crate::testing::*;

fn stx(
    rg: &mut TestRegistry,
    id: &str,
    name: &str,
    desc: &str,
    pri: TestPriority,
    kind: u16,
    aname: &str,
    payload: serde_json::Value,
) {
    stx_pw(rg, id, name, desc, pri, kind, aname, payload, "123457");
}

fn stx_pw(
    rg: &mut TestRegistry,
    id: &str,
    name: &str,
    desc: &str,
    pri: TestPriority,
    kind: u16,
    aname: &str,
    payload: serde_json::Value,
    password: &str,
) {
    rg.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            desc,
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            pri,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: format!("send {}", aname),
                password: password.to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(kind, aname, payload)],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}

fn stx_multisig(
    rg: &mut TestRegistry,
    id: &str,
    name: &str,
    desc: &str,
    pri: TestPriority,
    kind: u16,
    aname: &str,
    payload: serde_json::Value,
    password: &str,
    extra_signers: Vec<String>,
) {
    rg.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            desc,
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            pri,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransactionMultiSig {
                description: format!("send {}", aname),
                password: password.to_string(),
                extra_signers,
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(kind, aname, payload)],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}

fn stxf(
    rg: &mut TestRegistry,
    id: &str,
    name: &str,
    desc: &str,
    pri: TestPriority,
    kind: u16,
    aname: &str,
    payload: serde_json::Value,
    expected: &str,
) {
    rg.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            desc,
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            pri,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: format!("send {}", aname),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(kind, aname, payload)],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(expected.into()),
                },
            },
        ],
    }));
}

pub fn register(r: &mut TestRegistry) {
    stx(
        r,
        "FN.ACT.1",
        "transfer_hac_to",
        "Send HAC to miner",
        TestPriority::P1,
        1,
        "HacToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","zhu":"100:248"}),
    );
    stx(
        r,
        "FN.ACT.2",
        "transfer_hac_from",
        "Pull HAC from genesis",
        TestPriority::P1,
        13,
        "HacFromTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","zhu":"50:248"}),
    );
    stx(
        r,
        "FN.ACT.3",
        "transfer_hac_from_to",
        "Move HAC between addrs",
        TestPriority::P2,
        14,
        "HacFromToTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","zhu":"30:248"}),
    );
    stx(
        r,
        "FN.ACT.4",
        "transfer_sat_to",
        "Send SAT to miner",
        TestPriority::P1,
        10,
        "SatToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","amount":50000u64}),
    );
    stx_multisig(
        r,
        "FN.ACT.5",
        "transfer_sat_from",
        "Pull SAT from genesis",
        TestPriority::P1,
        11,
        "SatFromTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","amount":30000u64}),
        "123456",
        vec!["123457".to_string()],
    );
    stx(
        r,
        "FN.ACT.6",
        "transfer_sat_from_to",
        "Move SAT between addrs",
        TestPriority::P2,
        12,
        "SatFromToTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","amount":20000u64}),
    );
    stx(
        r,
        "FN.ACT.7",
        "transfer_hacd_single_to",
        "Send single diamond",
        TestPriority::P2,
        5,
        "DiaSingleTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","number":201u64}),
    );
    stx(
        r,
        "FN.ACT.8",
        "transfer_hacd_to",
        "Send multiple diamonds",
        TestPriority::P2,
        7,
        "DiaToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","numbers":[202u64,203u64]}),
    );
    stx_multisig(
        r,
        "FN.ACT.9",
        "transfer_hacd_from",
        "Pull diamonds from genesis",
        TestPriority::P2,
        8,
        "DiaFromTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","numbers":[204u64]}),
        "123456",
        vec!["123457".to_string()],
    );
    stx(
        r,
        "FN.ACT.10",
        "transfer_hacd_from_to",
        "Move diamonds between addrs",
        TestPriority::P2,
        6,
        "DiaFromToTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","numbers":[205u64]}),
    );
    stx(
        r,
        "FN.ACT.11",
        "transfer_asset_to",
        "Send custom asset",
        TestPriority::P2,
        17,
        "AssetToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","asset":[1001u64,5u64]}),
    );
    stx_multisig(
        r,
        "FN.ACT.12",
        "transfer_asset_from",
        "Pull asset from genesis",
        TestPriority::P2,
        18,
        "AssetFromTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","asset":[1002u64,3u64]}),
        "123456",
        vec!["123457".to_string()],
    );
    stx(
        r,
        "FN.ACT.13",
        "transfer_asset_from_to",
        "Move asset between addrs",
        TestPriority::P2,
        19,
        "AssetFromToTrs",
        serde_json::json!({"from":"18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K","to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","asset":[1003u64,7u64]}),
    );
    stxf(
        r,
        "FN.ACT.14",
        "hacd_insc_edit",
        "Editing an uninscribed genesis diamond fails",
        TestPriority::P2,
        34,
        "DiaInscEdit",
        serde_json::json!({"diamond":"MMKEKZ","index":0,"engraved_type":1,"engraved_content":"Hello","protocol_cost":"1:246"}),
        "no inscriptions in diamond MMKEKZ",
    );

    stxf(
        r,
        "FN.ACT.FAIL.1",
        "transfer_hac_to insufficient",
        "Insufficient balance",
        TestPriority::P1,
        1,
        "HacToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","zhu":"999999999:248"}),
        "is insufficient, at least 999999999:248",
    );
    stxf(
        r,
        "FN.ACT.FAIL.2",
        "transfer_hacd_to invalid diamond",
        "Invalid diamond",
        TestPriority::P2,
        7,
        "DiaToTrs",
        serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","diamonds":"AAAAAA"}),
        "diamond status AAAAAA not found",
    );
}
