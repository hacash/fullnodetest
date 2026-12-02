use crate::testing::*;

const GAS_STD: u8 = 64;
const FEE_NIL: &str = "";

fn srecv_test_contract() -> String {
    simple_contract(
        "SRecvTest",
        r#"
// Write with rent=3 (short-lived, 3 * storage_period blocks)
function external ircode write_kv(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil { storage_new(k, v, 3) } else { storage_edit(k, v) }
    return 1
}

// Write with rent=100 (long-lived)
function external ircode write_long(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil { storage_new(k, v, 100) } else { storage_edit(k, v) }
    return 1
}

// storage_recv -add recover credit
function external ircode recv(k: bytes, period: u64) -> u64 {
    storage_recv(k, period)
    return 1
}

// storage_rent -add live credit
function external ircode rent(k: bytes, period: u64) -> u64 {
    storage_rent(k, period)
    return 1
}

// storage_load -returns value or empty string
function external ircode load(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil { return "" }
    return v
}

// storage_stat -returns 1 if non-nil (key exists, live or recoverable), 0 if expired
function external ircode stat(k: bytes) -> u64 {
    var s = storage_stat(k)
    if s is nil { return 0 }
    return 1
}

// storage_del
function external ircode del(k: bytes) -> u64 {
    storage_del(k)
    return 1
}
"#,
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

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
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

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&srecv_test_contract()).is_ok(),
            "SRecvTest"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_test1(r);
    register_test2(r);
    register_test3(r);
    register_test4(r);
    register_test5(r);
}

fn register_test1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST1",
            "storage_recv basic call",
            "storage_recv(k,100) on existing key ->succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc("SR", r#"C.write_kv("tk", "tv")"#));
            s.extend(mint_vfy());
            s.push(cc("SR", r#"C.recv("tk", 50)"#));
            s.extend(mint_vfy());

            s.push(sb("SR", "load", "0x746b:bytes"));
            s.push(v_eq("tv"));
            s
        },
    }));
}

fn register_test2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST2",
            "storage_recv missing key",
            "storage_recv on non-existent key ->StorageKeyNotFind ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc("SR", r#"C.recv("nonexistent", 10)"#));
            s.push(expect_reject(
                "recv on missing key",
                "StorageKeyNotFind(102)",
            ));
            s
        },
    }));
}

fn register_test3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST3",
            "recoverable: stat non-nil",
            "Write rent=3, add recv, advance past live ->stat non-nil (recoverable state exists)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc("SR", r#"C.write_kv("rk", "rv")"#));
            s.extend(mint_vfy());
            s.push(cc("SR", r#"C.recv("rk", 30)"#));
            s.extend(mint_vfy());
            s.push(adv(350));

            s.push(sb("SR", "stat", "0x726b:bytes"));
            s.push(v_ok());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST3.LOADFAIL",
            "load on recoverable fails",
            "storage_load on recoverable key ->StorageNotActive error ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc("SR", r#"C.write_kv("rk", "rv")"#));
            s.extend(mint_vfy());
            s.push(cc("SR", r#"C.recv("rk", 30)"#));
            s.extend(mint_vfy());
            s.push(adv(350));

            s.push(cc("SR", r#"C.load("rk")"#));
            s.push(expect_reject(
                "load on recoverable key refused",
                "StorageNotActive(108)",
            ));
            s
        },
    }));
}

fn register_test4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST4",
            "rent restores recoverable key",
            "On recoverable key: recv→adv→rent(restores live)→load succeeds again",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");
            s.push(cc("SR", r#"C.write_kv("r4", "v4")"#));
            s.extend(mint_vfy());
            s.push(cc("SR", r#"C.recv("r4", 50)"#));
            s.extend(mint_vfy());

            s.push(adv(350));

            s.push(cc("SR", r#"C.rent("r4", 10)"#));
            s.extend(mint_vfy());

            s.push(sb("SR", "load", "0x7234:bytes"));
            s.push(v_eq("v4"));
            s
        },
    }));
}

fn register_test5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SRECV.TEST5",
            "stat lifecycle full",
            "storage_stat: live non-nil ->recoverable non-nil ->expired nil",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SR", &srecv_test_contract())],
        steps: {
            let mut s = d_steps("SR");

            s.push(cc("SR", r#"C.write_kv("s5", "x5")"#));
            s.extend(mint_vfy());
            s.push(cc("SR", r#"C.recv("s5", 10)"#));
            s.extend(mint_vfy());

            s.push(sb("SR", "stat", "0x7335:bytes"));
            s.push(v_ok());

            s.push(adv(350));
            s.push(sb("SR", "stat", "0x7335:bytes"));
            s.push(v_ok());

            s.push(adv(1000));
            s.push(sb("SR", "stat", "0x7335:bytes"));
            s.push(v_eq("0"));
            s
        },
    }));
}
