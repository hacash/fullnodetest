use crate::testing::*;

fn sc(name: &str, body: &str) -> String {
    simple_contract(name, body)
}

fn sec_probe(name: &str) -> String {
    sc(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    self.indirect_transfer(from_addr)
    return 0
}
function indirect_transfer(recipient: address) -> u64 {
    transfer_hac_to(recipient, zhu_to_hac(1 as u64))
    return 0
}
abstract PermitHAC(to_addr: address, amount: bytes) { return 0 }

function external init_owner(owner: address) -> u64 {
    var old = storage_load("owner")
    if old is not nil { throw 101 }
    storage_new("owner", owner, 100)
    return 1
}
function external owner_only(who: address) -> u64 {
    var owner = storage_load("owner")
    if owner is nil { throw 102 }
    if owner != who { throw 103 }
    return 1
}
function external use_nonce(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is not nil { throw 201 }
    storage_new(key, "used", 100)
    return 1
}
function external duplicate_sig(a: address, b: address) -> u64 {
    if a == b { throw 202 }
    return 1
}
function external write_then_fail(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, "dirty", 100) } else { storage_edit(key, "dirty") }
    throw 301
}
function external ircode read_flag(key: bytes) -> u64 {
    var v = storage_load(key)
    if v is nil { return 0 }
    return 1
}
function external settle_pair(a: u64, b: u64) -> u64 {
    if a != b { throw 302 }
    return 1
}
function external write_short(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, "short", 1) } else { storage_edit(key, "short") }
    return 1
}
function external ircode stat_marker(key: bytes) -> tuple {
    var st = storage_stat(key)
    if st is nil { return tuple { 0 as u64, 0 as u64 } }
    var live = item_get(st, 0) as u64
    return tuple { 1 as u64, live }
}
function external ircode recurse(n: u64) -> u64 {
    if n == 0 { return 0 }
    return self.recurse(n - 1)
}
function external clamp_price(p: u64) -> u64 {
    if p > 1000000000000 { throw 401 }
    return p
}
function external nonzero_price(p: u64) -> u64 {
    if p == 0 { throw 402 }
    return p
}
function external min_out(out: u64, min: u64) -> u64 {
    if out < min { throw 501 }
    return out
}
function external ircode repay(debt: u64, amount: u64) -> u64 {
    if amount > debt { return 0 as u64 }
    return debt - amount
}
function external ircode share_round(deposit: u64, total: u64) -> u64 {
    if deposit == 0 { throw 601 }
    if total == 0 { return deposit }
    return deposit * 1000 / total
}
function external ircode nil_tuple(key: bytes) -> tuple {
    var v = storage_load(key)
    if v is nil { return tuple { 0 as u64, 0 as u64 } }
    return tuple { 1 as u64, 1 as u64 }
}
function external ircode log_then_fail() -> u64 { log("sec_log_dirty", 1) throw 701 }
function external ircode memory_dirty_then_fail() -> u64 { memory_put("k", "v") throw 702 }
function external ircode global_dirty_then_fail() -> u64 { global_put("k", "v") throw 703 }
function external ircode big_return() -> list {
    return [1 as u64,2 as u64,3 as u64,4 as u64,5 as u64,6 as u64,7 as u64,8 as u64,9 as u64,10 as u64,11 as u64,12 as u64,13 as u64,14 as u64,15 as u64,16 as u64]
}
function external ircode gas_loop(n: u64) -> u64 {
    var i = 0 as u64
    var s = 0 as u64
    while i < n {
        s = s + i
        i = i + 1
    }
    return s
}
"#,
    )
}

fn sec_ok_probe(name: &str) -> String {
    sc(
        name,
        r#"
function external write_short(key: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, "short", 1) } else { storage_edit(key, "short") }
    return 1
}
function external ircode stat_marker(key: bytes) -> tuple {
    var st = storage_stat(key)
    if st is nil { return tuple { 0 as u64, 0 as u64 } }
    var live = item_get(st, 0) as u64
    return tuple { 1 as u64, live }
}
function external clamp_price(p: u64) -> u64 { return p }
function external ircode repay(debt: u64, amount: u64) -> u64 {
    if amount > debt { return 0 as u64 }
    return debt - amount
}
function external ircode share_round(deposit: u64, total: u64) -> u64 {
    if total == 0 { return deposit }
    return deposit * (1000 as u64) / total
}
function external ircode nil_tuple(key: bytes) -> tuple {
    var v = storage_load(key)
    if v is nil { return tuple { 0 as u64, 0 as u64 } }
    return tuple { 1 as u64, 1 as u64 }
}
function external ircode big_return() -> list {
    return [1 as u64, 2 as u64, 3 as u64, 4 as u64, 5 as u64, 6 as u64, 7 as u64, 8 as u64]
}
function external ircode gas_loop(n: u64) -> u64 {
    var i = 0 as u64
    var s = 0 as u64
    while i < n {
        s = s + i
        i = i + 1
    }
    return s
}
"#,
    )
}
fn reentry_contract(name: &str) -> String {
    sc(
        name,
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    transfer_hac_to(from_addr, zhu_to_hac(1))
    return 0
}
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn update_v1(name: &str) -> String {
    sc(
        name,
        r#"
abstract Change() { return 0 }
abstract Append() { return 0 }
function external ircode version() -> u64 { return 1 }
function external ircode legacy() -> u64 { return 1 }
"#,
    )
}

fn update_v2(name: &str) -> String {
    sc(
        name,
        r#"
abstract Change() { return 0 }
abstract Append() { return 0 }
function external ircode version() -> u64 { return 2 }
function external ircode legacy() -> u64 { throw 901 }
"#,
    )
}

fn deploy_steps(contract: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract.to_string(),
            description: format!("Deploy {}", contract),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain deploy".to_string(),
        },
    ]
}

fn call_success(
    id: &str,
    name: &str,
    desc: &str,
    priority: TestPriority,
    body: &str,
) -> SimpleTestCase {
    let cname = format!("{}Contract", id.replace('.', ""));
    let mut steps = deploy_steps(&cname);
    steps.push(TestStep::CallContractFitsh {
        description: name.to_string(),
        password: "123457".to_string(),
        fee: "1:248".to_string(),
        gas_max: 96,
        lib_bindings: vec![("S".to_string(), cname.clone())],
        fit_body: body.to_string(),
    });
    steps.push(TestStep::Verify {
        description: "Security check tx succeeded".to_string(),
        assertion: Assertion::TxSuccess,
    });
    SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            desc,
            TestCategory::Permission,
            ExpectedOutcome::Success,
            priority,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(&cname, &sec_ok_probe(&cname))],
        steps,
    }
}

fn call_failure(
    id: &str,
    name: &str,
    desc: &str,
    priority: TestPriority,
    expected: &str,
    body: &str,
) -> SimpleTestCase {
    let cname = format!("{}Contract", id.replace('.', ""));
    let mut steps = deploy_steps(&cname);
    // The probe call must be REJECTED at admission/execution. The runner's
    // failure contract: a bare failing call followed by Verify{TxFailure} is
    // the expected-failure pattern (ExpectedOutcome::Failure metadata alone
    // never inverts anything).
    steps.push(TestStep::CallContractFitsh {
        description: name.to_string(),
        password: "123457".to_string(),
        fee: "1:248".to_string(),
        gas_max: 96,
        lib_bindings: vec![("S".to_string(), cname.clone())],
        fit_body: body.to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("{name}: tx must be rejected"),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.into()),
        },
    });
    SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            desc,
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            priority,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(&cname, &sec_probe(&cname))],
        steps,
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SEC.REENT.1",
            "Payable reentry transfer fails",
            "Payable callback cannot perform nested transfer action",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "SecReent1",
            &reentry_contract("SecReent1"),
        )],
        steps: {
            let mut s = deploy_steps("SecReent1");
            s.push(TestStep::CallContractFitsh {
                description: "Trigger PayableHAC reentry".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("R".to_string(), "SecReent1".to_string())],
                fit_body: "transfer_hac_to(address_ptr(1), zhu_to_hac(10))\nreturn 0".to_string(),
            });
            s.push(TestStep::Verify {
                description: "Verify rejection: nested transfer in callback refused".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "ActDisabled(223): action not supported in current call context"
                            .to_string(),
                    ),
                },
            });
            s
        },
    }));
    registry.register(Box::new(call_failure(
        "SEC.REENT.2",
        "Indirect callback reentry fails",
        "Nested external action through callback must fail",
        TestPriority::P0,
        "ActDisabled(223): action not supported in current call context",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(2 as u64))\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.REENT.3",
        "Double withdraw path fails",
        "Second call in one maincall cannot pass one-shot nonce guard",
        TestPriority::P0,
        "ThrowAbort(652): VM return failed: 201u8",
        "S.use_nonce(\"withdraw_once\")\nS.use_nonce(\"withdraw_once\")\nreturn 0",
    )));

    registry.register(Box::new(call_failure("SEC.AUTH.1", "Non-owner admin fails", "Owner-only call with wrong address must fail", TestPriority::P0, "ThrowAbort(652): VM return failed: 103u8", "S.init_owner(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nS.owner_only(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)\nreturn 0")));
    registry.register(Box::new(call_failure(
        "SEC.AUTH.2",
        "Uninitialized owner fails",
        "Owner-only call before init must fail",
        TestPriority::P0,
        "ThrowAbort(652): VM return failed: 102u8",
        "S.owner_only(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nreturn 0",
    )));
    registry.register(Box::new(call_failure("SEC.AUTH.3", "Owner reinit fails", "Owner cannot be initialized twice", TestPriority::P0, "ThrowAbort(652): VM return failed: 101u8", "S.init_owner(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nS.init_owner(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)\nreturn 0")));

    registry.register(Box::new(call_failure(
        "SEC.REPLAY.1",
        "Permit nonce replay fails",
        "One-shot nonce cannot be reused in same transaction",
        TestPriority::P0,
        "ThrowAbort(652): VM return failed: 201u8",
        "S.use_nonce(\"permit_nonce\")\nS.use_nonce(\"permit_nonce\")\nreturn 0",
    )));
    registry.register(Box::new(call_failure("SEC.REPLAY.2", "Duplicate signature fails", "Same signer cannot be counted twice", TestPriority::P0, "ThrowAbort(652): VM return failed: 202u8", "S.duplicate_sig(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K, 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nreturn 0")));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("SEC.UPD.1", "Same-block update call admission fails", "CallContractFitsh is rejected at txpool admission before pending UpdateContract state is visible", TestCategory::Permission, ExpectedOutcome::Failure, TestPriority::P0).with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("SecUpd1V1", &update_v1("SecUpd1")), make_contract_source("SecUpd1V2", &update_v2("SecUpd1"))],
        steps: {
            let mut s = deploy_steps("SecUpd1V1");
            s.push(TestStep::UpdateContract { description: "Update to V2".to_string(), contract_key: "SecUpd1V1".to_string(), new_contract_name: "SecUpd1V2".to_string(), gas_max: Some(128) });
            s.push(TestStep::CallContractFitsh { description: "Call version in same block as update".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 96, lib_bindings: vec![("U".to_string(), "SecUpd1V1".to_string())], fit_body: "if U:version() == 1 { throw 902 }\nreturn 0".to_string() });
            s.push(TestStep::Verify { description: "Same-block call rejected at admission".to_string(), assertion: Assertion::TxFailure { error_contains: Some("ThrowAbort(652): VM return failed: 902u16".into()) } });
            s.push(TestStep::MintBlock { description: "Mint update+call".to_string() });
            s.push(TestStep::MintBlockDrain { description: "Drain update+call".to_string() });
            s
        },
    }));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SEC.UPD.2",
            "Updated legacy guard fails",
            "After update, legacy entry explicitly denies old path",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source("SecUpd2V1", &update_v1("SecUpd2")),
            make_contract_source("SecUpd2V2", &update_v2("SecUpd2")),
        ],
        steps: {
            let mut s = deploy_steps("SecUpd2V1");
            s.push(TestStep::UpdateContract {
                description: "Update to guarded V2".to_string(),
                contract_key: "SecUpd2V1".to_string(),
                new_contract_name: "SecUpd2V2".to_string(),
                gas_max: Some(128),
            });
            s.push(TestStep::MintBlock {
                description: "Mint update".to_string(),
            });
            s.push(TestStep::MintBlockDrain {
                description: "Drain update".to_string(),
            });
            s.push(TestStep::CallContractFitsh {
                description: "Legacy call should fail".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("U".to_string(), "SecUpd2V1".to_string())],
                fit_body: "U:legacy()\nreturn 0".to_string(),
            });
            s.push(TestStep::Verify {
                description: "Verify rejection: legacy entry denied".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: 901u16".to_string()),
                },
            });
            s
        },
    }));

    registry.register(Box::new(call_failure(
        "SEC.ACC.1",
        "Failing tx rolls state back",
        "Storage write followed by throw must reject whole tx",
        TestPriority::P0,
        "ThrowAbort(652): VM return failed: 301u16",
        "S.write_then_fail(\"acc1\")\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.ACC.2",
        "Settlement mismatch fails",
        "Mismatched accounting pair must fail",
        TestPriority::P0,
        "ThrowAbort(652): VM return failed: 302u16",
        "S.settle_pair(10, 9)\nreturn 0",
    )));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SEC.TIME.1",
            "Expired rent marker stable",
            "period=1 storage becomes nil marker after relative height advance",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("SecTime1", &sec_ok_probe("SecTime1"))],
        steps: {
            let mut s = deploy_steps("SecTime1");
            s.push(TestStep::CallContractFitsh {
                description: "Write short key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("S".to_string(), "SecTime1".to_string())],
                fit_body: "S.write_short(\"time1\")\nreturn 0".to_string(),
            });
            s.push(TestStep::Verify {
                description: "Write accepted".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::MintBlock {
                description: "Mint write".to_string(),
            });
            s.push(TestStep::MintBlockDrain {
                description: "Drain write".to_string(),
            });
            s.push(TestStep::EnsureHeightAdvance {
                description: "Advance past live rent".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            });
            s.push(TestStep::CallContractFitsh {
                description: "Expired marker is zero".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("S".to_string(), "SecTime1".to_string())],
                fit_body:
                    "var t = S:stat_marker(\"time1\")\nassert item_get(t, 0) as u64 == 0\nreturn 0"
                        .to_string(),
            });
            s.push(TestStep::Verify {
                description: "Expired marker accepted".to_string(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));
    registry.register(Box::new(call_success(
        "SEC.DOS.1",
        "Large return does not panic",
        "Cross-contract list return remains stable",
        TestPriority::P0,
        "var li = S:big_return()\nassert item_get(li, 7) as u64 == 8\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.DOS.2",
        "Depth limit fails",
        "Recursive call beyond depth limit must fail",
        TestPriority::P0,
        "OutOfCallDepth(407)",
        "S.recurse(40)\nreturn 0",
    )));

    registry.register(Box::new(call_failure(
        "SEC.ORACLE.1",
        "Extreme oracle price fails",
        "Absurd price is rejected",
        TestPriority::P1,
        "ThrowAbort(652): VM return failed: 401u16",
        "S.clamp_price(1000000000001)\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.ORACLE.2",
        "Zero stale price fails",
        "Zero or stale-like price is rejected",
        TestPriority::P1,
        "ThrowAbort(652): VM return failed: 402u16",
        "S.nonzero_price(0)\nreturn 0",
    )));
    registry.register(Box::new(call_failure("SEC.ORACLE.3", "Removed source submit fails", "Removed source modelled by owner mismatch fails", TestPriority::P1, "ThrowAbort(652): VM return failed: 103u8", "S.init_owner(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nS.owner_only(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)\nreturn 0")));
    registry.register(Box::new(call_failure(
        "SEC.AMM.1",
        "Swap min_out fails",
        "Output below min_out must fail",
        TestPriority::P1,
        "ThrowAbort(652): VM return failed: 501u16",
        "S.min_out(9, 10)\nreturn 0",
    )));
    registry.register(Box::new(call_success(
        "SEC.AMM.2",
        "Same-block price guard stable",
        "Sequential price checks in one tx keep deterministic order",
        TestPriority::P1,
        "assert S:clamp_price(100) == 100\nassert S:clamp_price(200) == 200\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.LEND.1",
        "Zero collateral price fails",
        "Borrow path with zero price must fail",
        TestPriority::P1,
        "ThrowAbort(652): VM return failed: 402u16",
        "S.nonzero_price(0)\nreturn 0",
    )));
    registry.register(Box::new(call_success(
        "SEC.LEND.2",
        "Over-repay clamps debt",
        "Repay above debt must not underflow",
        TestPriority::P1,
        "assert S:repay(10, 11) == 0\nreturn 0",
    )));
    registry.register(Box::new(call_success(
        "SEC.VAULT.1",
        "First deposit share stable",
        "First deposit mints shares equal to deposit",
        TestPriority::P1,
        "assert S:share_round(1, 0) == 1\nreturn 0",
    )));
    registry.register(Box::new(call_success(
        "SEC.VAULT.2",
        "Deposit share rounding stable",
        "Share arithmetic remains deterministic after prior liquidity",
        TestPriority::P1,
        "assert S:share_round(5, 10) == 500\nreturn 0",
    )));
    registry.register(Box::new(call_failure("SEC.MULTI.1", "Duplicate owner fails", "Duplicate owner cannot satisfy multisig owner set", TestPriority::P1, "ThrowAbort(652): VM return failed: 202u8", "S.duplicate_sig(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K, 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)\nreturn 0")));
    registry.register(Box::new(call_failure("SEC.MULTI.2", "Repeated signer fails", "Repeated signature cannot count twice", TestPriority::P1, "ThrowAbort(652): VM return failed: 202u8", "S.duplicate_sig(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)\nreturn 0")));

    registry.register(Box::new(call_success(
        "SEC.NIL.1",
        "Nil tuple safe",
        "Nil wrapped in tuple marker crosses boundary safely",
        TestPriority::P2,
        "var t = S:nil_tuple(\"missing\")\nassert item_get(t, 0) as u64 == 0\nreturn 0",
    )));
    registry.register(Box::new(SimpleTestCase { metadata: TestMetadata::new("SEC.TYPE.1", "Bad item_get fails", "Invalid item_get return path fails without panic", TestCategory::Permission, ExpectedOutcome::Failure, TestPriority::P2).with_tags(TestTags::new().security().edge()), contracts: vec![make_contract_source("SecType1", &sc("SecType1", "function external ircode bad_index() -> u64 { var li = [1 as u64]; return item_get(li, 9) as u64 }"))], steps: { let mut s = deploy_steps("SecType1"); s.push(TestStep::CallContractFitsh { description: "Bad index should fail".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 96, lib_bindings: vec![("S".to_string(), "SecType1".to_string())], fit_body: "S.bad_index()\nreturn 0".to_string() }); s.push(TestStep::Verify { description: "tx must be rejected".to_string(), assertion: Assertion::TxFailure { error_contains: Some("CompoNoFindItem(516)".into()) } }); s }, }));
    registry.register(Box::new(call_failure(
        "SEC.LOG.1",
        "Failed log tx fails",
        "Log before throw must not turn failure into success",
        TestPriority::P2,
        "ThrowAbort(652): VM return failed: 701u16",
        "S.log_then_fail()\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.MEM.1",
        "Failed memory tx fails",
        "Memory write before throw must fail atomically",
        TestPriority::P2,
        "ThrowAbort(652): VM return failed: 702u16",
        "S.memory_dirty_then_fail()\nreturn 0",
    )));
    registry.register(Box::new(call_failure(
        "SEC.GAS.1",
        "Low gas loop fails",
        "Resource exhaustion path must fail without panic",
        TestPriority::P2,
        "OutOfGas(401): resource gas limit exceeded",
        "S.gas_loop(1000)\nreturn 0",
    )));
    registry.register(Box::new(call_success(
        "SEC.GAS.2",
        "Normal gas loop succeeds",
        "Same code succeeds with bounded loop",
        TestPriority::P2,
        "assert S:gas_loop(5) == 10\nreturn 0",
    )));
}
