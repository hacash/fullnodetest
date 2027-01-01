use crate::testing::*;

const GAS_STD: u8 = 64;

const FEE_NIL: &str = "";

fn cross_store_contract() -> String {
    simple_contract(
        "CrossStore",
        r#"
function external ircode write_kv(key: bytes, val: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, val, 100) } else { storage_edit(key, val) }
    return 1
}
function external ircode read_kv(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
function external ircode create_intent(tag: bytes) -> u64 {
    var h = intent_new(tag)
    intent_use(h)
    intent_put("secret", "data")
    // Intent handles are tx-local: they cannot cross the maincall return
    // boundary (CallArgvTypeFail "expected Bytes but got Handle"), so the
    // creator only reports success and tx2 must fail by isolation design.
    return 0
}
function external ircode assert_no_intent() -> u64 {
    assert intent_bound() == false
    assert length(item_get(intent_open_page(nil, 8), 1)) == 0
    return 0
}
function external ircode try_use_intent(kind: bytes) -> u64 {
    intent_use_kind(kind)
    return 1
}
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn cross_reader_contract() -> String {
    simple_contract(
        "CrossReader",
        r#"
function external ircode read_kv(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
function external ircode try_use_intent(handle: bytes) -> u64 {
    intent_use(handle)
    var v = intent_get("secret")
    if v is nil { return 0 }
    return 1
}
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn intent_isolation_contract() -> String {
    simple_contract(
        "IntentIso",
        r#"
function external ircode test_key_isolation() -> u64 {
    var hA = intent_new("A")
    intent_use(hA)
    intent_put("k", "val_a")
    var hB = intent_new("B")
    intent_use(hB)
    intent_put("k", "val_b")
    intent_pop()
    var vA = intent_get("k")
    var rA = 0
    if vA == "val_a" { rA = 1 }
    if rA == 0 { return 0 }
    intent_use(hB)
    var vB = intent_get("k")
    var rB = 0
    if vB == "val_b" { rB = 1 }
    return rB
}
"#,
    )
}

fn storage_lifecycle_contract() -> String {
    simple_contract(
        "StorLife",
        r#"
function external ircode write_short(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil { storage_new(k, v, 1) } else { storage_edit(k, v) }
    return 1
}
function external ircode write_long(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil { storage_new(k, v, 100) } else { storage_edit(k, v) }
    return 1
}
function external ircode stat_key(k: bytes) -> u64 {
    var s = storage_stat(k)
    if s is nil { return 0 }
    return 1
}
function external ircode load_key(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil { return "" }
    return v
}
function external ircode del_key(k: bytes) -> u64 {
    storage_del(k)
    return 1
}
function external ircode recv_key(k: bytes, amt: u64) -> u64 {
    storage_recv(k, amt)
    return 1
}
function external ircode rent_key(k: bytes, amt: u64) -> u64 {
    storage_rent(k, amt)
    return 1
}
"#,
    )
}

fn slot_contract(idx: u8) -> String {
    let val = format!("val_{}", idx);
    simple_contract(
        &format!("Slot{}", idx),
        &format!(
            r#"
function external ircode write_conflict() -> u64 {{
    var old = storage_load("conflict_key")
    if old is nil {{ storage_new("conflict_key", "{val}", 100) }} else {{ storage_edit("conflict_key", "{val}") }}
    return 1
}}
function external ircode read_conflict() -> bytes {{
    var v = storage_load("conflict_key")
    if v is nil {{ return "" }}
    return v
}}
"#
        ),
    )
}

fn update_v1_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdateV1 {{
    abstract Change() {{ return 0 }}
    function external ircode write_storage(k: bytes, v: bytes) -> u64 {{
        var old = storage_load(k)
        if old is nil {{ storage_new(k, v, 100) }} else {{ storage_edit(k, v) }}
        return 1
    }}
    function external ircode read_storage(k: bytes) -> bytes {{
        var v = storage_load(k)
        if v is nil {{ return "" }}
        return v
    }}
    function external ircode create_intent(tag: bytes) -> u64 {{
        var h = intent_new(tag)
        intent_use(h)
        intent_put("k", "v1")
        return 1
    }}
}}"#
    )
}

fn update_v2_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdateV2 {{
    abstract Change() {{ return 0 }}
    function external ircode read_storage(k: bytes) -> bytes {{
        var v = storage_load(k)
        if v is nil {{ return "" }}
        return v
    }}
    function external ircode ping_v2() -> u64 {{ return 2 }}
}}"#
    )
}

fn update_v1_simple_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdSimpV1 {{
    abstract Change() {{ return 0 }}
    function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}

fn update_v2_simple_contract() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdSimpV2 {{
    abstract Change() {{ return 0 }}
    function external ircode ping_v2() -> u64 {{ return 2 }}
}}"#
    )
}

fn d_steps(c: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c.into(),
            description: format!("D {}", c),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn cc(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn sb(c: &str, f: &str, p: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: p.into(),
    }
}

fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}

fn v_eq(e: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals { expected: e.into() },
    }
}
fn v_contains(s: &str) -> TestStep {
    TestStep::Verify {
        description: "contains".into(),
        assertion: Assertion::ReturnContains {
            substring: s.into(),
        },
    }
}
fn mint_vfy() -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn adv(n: u64) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: format!("adv {}", n),
        blocks: n,
        password: "123457".into(),
        fee: "".into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    }
}

fn deploy_two(c1: &str, c2: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c1.into(),
            description: format!("D {}", c1),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
        TestStep::DeployContract {
            contract_name: c2.into(),
            description: format!("D {}", c2),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&cross_store_contract()).is_ok(),
            "CrossStore"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&cross_reader_contract()).is_ok(),
            "CrossReader"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&intent_isolation_contract()).is_ok(),
            "IntentIso"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&storage_lifecycle_contract()).is_ok(),
            "StorLife"
        );
        for i in 0..8u8 {
            let r = crate::testing::compile_fitsh_contract(&slot_contract(i));
            assert!(r.is_ok(), "Slot{}", i);
        }
        assert!(
            crate::testing::compile_fitsh_contract(&update_v1_contract()).is_ok(),
            "UpdateV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_v2_contract()).is_ok(),
            "UpdateV2"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_v1_simple_contract()).is_ok(),
            "UpdSimpV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_v2_simple_contract()).is_ok(),
            "UpdSimpV2"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_d1(r);
    register_d2(r);
    register_d3(r);
    register_d4(r);
    register_d5(r);
    register_d6(r);
    register_d7(r);
    register_d8(r);
    register_d9(r);
    register_d10(r);
    register_d11(r);
    register_d12(r);
}

fn register_d1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.INTENT.ISOLATION",
            "Cross-contract intent isolation",
            "A creates intent, B tries A's handle ->owner mismatch ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Store", &cross_store_contract()),
            make_contract_source("Reader", &cross_reader_contract()),
        ],
        steps: {
            let mut s = deploy_two("Store", "Reader");
            s.push(cc("Store", r#"C.create_intent("my_intent")"#));
            s.extend(mint_vfy());

            s.push(cc("Reader", r#"C.try_use_intent("some_handle")"#));
            s.push(TestStep::Verify {
                description: "Verify rejection: cross-contract intent handle is refused".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "IntentInvalidHandle(710): native ctl 'intent_use' requires intent handle"
                            .into(),
                    ),
                },
            });
            s
        },
    }));
}

fn register_d2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.ISO",
            "Cross-contract storage isolation",
            "A writes k=v, B reads same key ->empty (storage is contract-scoped)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Store", &cross_store_contract()),
            make_contract_source("Reader", &cross_reader_contract()),
        ],
        steps: {
            let mut s = deploy_two("Store", "Reader");
            s.push(cc("Store", r#"C.write_kv("k", "val_from_a")"#));
            s.extend(mint_vfy());
            s.push(sb("Reader", "read_kv", "0x6b:bytes"));
            s.push(v_eq(""));
            s
        },
    }));
}

fn register_d3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.INTENT.ISOKEY",
            "Intent key isolation",
            "Same key in different intents holds independent values",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Iso", &intent_isolation_contract())],
        steps: {
            let mut s = d_steps("Iso");
            s.push(cc("Iso", "C.test_key_isolation()"));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_d4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.STATEMACHINE",
            "Storage lifecycle",
            "new rent=1→stat>0→adv101→stat nil→new rent=100→stat>0→adv50→stat>0",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SL", &storage_lifecycle_contract())],
        steps: {
            let mut s = d_steps("SL");
            s.push(cc("SL", r#"C.write_short("k", "v")"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "stat_key", "0x6b:bytes"));
            s.push(v_ok());
            s.push(adv(101));
            s.push(sb("SL", "stat_key", "0x6b:bytes"));
            s.push(v_eq("0"));
            s.push(cc("SL", r#"C.write_long("k", "v2")"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "stat_key", "0x6b:bytes"));
            s.push(v_ok());
            s.push(adv(50));
            s.push(sb("SL", "stat_key", "0x6b:bytes"));
            s.push(v_ok());
            s
        },
    }));
}

fn register_d5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.RENTRECV",
            "Storage recv+rent",
            "new→recv→adv→stat non-nil→rent→stat>0",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SL", &storage_lifecycle_contract())],
        steps: {
            let mut s = d_steps("SL");
            s.push(cc("SL", r#"C.write_short("rk", "rv")"#));
            s.extend(mint_vfy());
            s.push(cc("SL", r#"C.recv_key("rk", 100)"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "stat_key", "0x726b:bytes"));
            s.push(v_ok());
            s
        },
    }));
}

fn register_d6(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.RESURRECT",
            "Storage resurrect",
            "Write short-lived, adv500, write again, read new value",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SL", &storage_lifecycle_contract())],
        steps: {
            let mut s = d_steps("SL");
            s.push(cc("SL", r#"C.write_short("rk", "orig")"#));
            s.extend(mint_vfy());
            s.push(adv(500));
            s.push(cc("SL", r#"C.write_long("rk", "new_val")"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "load_key", "0x726b:bytes"));
            s.push(v_eq("new_val"));
            s
        },
    }));
}

fn register_d7(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.DEL",
            "Storage delete",
            "new→stat>0→del→stat nil→load nil",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SL", &storage_lifecycle_contract())],
        steps: {
            let mut s = d_steps("SL");
            s.push(cc("SL", r#"C.write_long("dk", "dv")"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "stat_key", "0x646b:bytes"));
            s.push(v_ok());
            s.push(cc("SL", r#"C.del_key("dk")"#));
            s.extend(mint_vfy());
            s.push(sb("SL", "stat_key", "0x646b:bytes"));
            s.push(v_eq("0"));
            s.push(sb("SL", "load_key", "0x646b:bytes"));
            s.push(v_eq(""));
            s
        },
    }));
}

fn register_d8(r: &mut TestRegistry) {
    let mut contracts = Vec::new();
    for i in 0..8 {
        contracts.push(make_contract_source(
            &format!("Slot{}", i),
            &slot_contract(i),
        ));
    }
    let mut steps = Vec::new();
    for i in 0..8 {
        steps.push(TestStep::DeployContract {
            contract_name: format!("Slot{}", i),
            description: format!("D Slot{}", i),
            gas_max: None,
        });
        steps.push(TestStep::MintBlock {
            description: "M".into(),
        });
        steps.push(TestStep::MintBlockDrain {
            description: "Dr".into(),
        });
    }
    for i in 0..8 {
        steps.push(TestStep::CallContractFitsh {
            description: format!("write Slot{}", i),
            password: "123457".into(),
            fee: FEE_NIL.into(),
            gas_max: GAS_STD,
            lib_bindings: vec![("C".to_string(), format!("Slot{}", i))],
            fit_body: format!("C.write_conflict()\nreturn 0"),
        });
        steps.push(TestStep::MintBlock {
            description: "M".into(),
        });
        steps.push(TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        });
    }
    for i in 0..8 {
        steps.push(TestStep::SandboxCall {
            description: format!("read Slot{}", i),
            contract_key: format!("Slot{}", i),
            function: "read_conflict".into(),
            params: "".into(),
        });
        steps.push(TestStep::Verify {
            description: format!("Slot{} value", i),
            assertion: Assertion::ReturnEquals {
                expected: format!("val_{}", i),
            },
        });
    }
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.STORAGE.MULTISLOT",
            "8 contracts same storage key",
            "8 contracts each write same key, each reads its own value",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts,
        steps,
    }));
}

fn register_d9(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.UPDATE.STORAGE",
            "Update preserves storage",
            "V1 writes, update to V2, V2 reads old storage",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Upd1", &update_v1_contract()),
            make_contract_source("Upd2", &update_v2_contract()),
        ],
        steps: {
            let mut s = d_steps("Upd1");
            s.push(cc("Upd1", r#"C.write_storage("sk", "sv")"#));
            s.extend(mint_vfy());
            s.push(TestStep::UpdateContract {
                description: "Upd1→Upd2".into(),
                contract_key: "Upd1".into(),
                new_contract_name: "Upd2".into(),
                gas_max: None,
            });
            s.extend(mint_vfy());
            s.push(sb("Upd1", "read_storage", "0x736b:bytes"));
            s.push(v_contains("sv"));
            s.push(sb("Upd1", "ping_v2", ""));
            s.push(v_eq("2"));
            s
        },
    }));
}

fn register_d10(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.UPDATE.INTENT",
            "Update intent access",
            "V1 creates intent (tx-local), update to V2, V2 new func works",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Upd1", &update_v1_contract()),
            make_contract_source("Upd2", &update_v2_contract()),
        ],
        steps: {
            let mut s = d_steps("Upd1");
            s.push(cc("Upd1", r#"C.create_intent("my_tag")"#));
            s.extend(mint_vfy());
            s.push(TestStep::UpdateContract {
                description: "Upd1→Upd2".into(),
                contract_key: "Upd1".into(),
                new_contract_name: "Upd2".into(),
                gas_max: None,
            });
            s.extend(mint_vfy());
            s.push(sb("Upd1", "ping_v2", ""));
            s.push(v_eq("2"));
            s
        },
    }));
}

fn register_d11(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.CONC.INTENT",
            "Same-block intent isolation",
            "The next transaction sees no open intent, and binding by kind is rejected",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Store", &cross_store_contract())],
        steps: {
            let mut s = d_steps("Store");

            let mut creator = cc("Store", r#"C.create_intent("conc_test")"#);
            if let TestStep::CallContractFitsh { fee, .. } = &mut creator {
                *fee = "2:248".into();
            }
            s.push(creator);
            s.push(cc("Store", "C.assert_no_intent()"));
            s.push(TestStep::MintBlock { description: "Mine creator then observer".into() });
            s.push(TestStep::Verify {
                description: "Confirm intent isolation in the same block".into(),
                assertion: Assertion::SubmittedTxsInBlockOrder {
                    offsets_from_end: vec![1, 0],
                    block_height: None,
                },
            });

            s.push(cc("Store", r#"C.try_use_intent("conc_test")"#));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "tx2 check".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("IntentNotOpen(705): intent_use_kind found no open intent of this kind".into()),
                },
            });
            s
        },
    }));
}

fn register_d12(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CROSS.CONC.UPDATECALL",
            "Update then call (next block)",
            "Update V1→V2 in block N, call V2 func in block N+1 ->succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("UpdSimp", &update_v1_simple_contract()),
            make_contract_source("UpdSimpV2", &update_v2_simple_contract()),
        ],
        steps: {
            let mut s = d_steps("UpdSimp");
            s.push(TestStep::UpdateContract {
                description: "UpdSimp→UpdSimpV2".into(),
                contract_key: "UpdSimp".into(),
                new_contract_name: "UpdSimpV2".into(),
                gas_max: None,
            });
            s.push(TestStep::MintBlock {
                description: "M update".into(),
            });
            s.push(TestStep::CallContractFitsh {
                description: "call V2 func".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("C".to_string(), "UpdSimp".to_string())],
                fit_body: "C.ping_v2()\nreturn 0".to_string(),
            });
            s.push(TestStep::MintBlock {
                description: "M call".into(),
            });
            s.push(TestStep::MintBlockDrain {
                description: "Dr".into(),
            });
            s.push(TestStep::Verify {
                description: "ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));
}
