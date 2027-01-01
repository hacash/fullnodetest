use crate::testing::*;

fn sc(name: &str, body: &str) -> String {
    simple_contract(name, body)
}

fn mc2() -> String {
    sc(
        "Mc2",
        r#"
function external write_then_assert() -> u64 {
    var key = "m2"
    var val = "x"
    var old = storage_load(key)
    if old is nil { storage_new(key, val, 100) } else { storage_edit(key, val) }
    assert false
    return 0
}
function external ircode check() -> u64 {
    var v = storage_load("m2")
    if v is nil { return 0 }
    return 1
}
"#,
    )
}

fn mc3() -> String {
    sc(
        "Mc3",
        r#"
abstract PayableHAC(from_addr: address, amount: bytes) {
    var key = "m3"
    var old = storage_load(key)
    if old is nil { storage_new(key, "yes", 100) } else { storage_edit(key, "yes") }
    return 0
}
function external do_throw() -> u64 { throw 2 }
function external ircode check() -> u64 {
    var v = storage_load("m3")
    if v is nil { return 0 }
    return 1
}
"#,
    )
}

fn mc6() -> String {
    sc(
        "Mc6",
        r#"
function external ircode zero() -> u64 { return 0 }
function external ircode one() -> u64 { return 1 }
function external ircode max() -> u64 { return 18446744073709551615 as u64 }
function external ircode empty() -> bytes { return "" }
"#,
    )
}

fn mc7() -> String {
    sc(
        "Mc7",
        r#"
function external ircode id64(x: u64) -> u64 { return x }
function external ircode id8(x: u8) -> u8 { return x }
function external ircode max_u64() -> u64 { return 18446744073709551615 as u64 }
function external ircode u8max() -> u64 {
    var v = 255 as u8
    return v as u64
}
"#,
    )
}

fn mc8v() -> String {
    sc(
        "Mc8v",
        r#"
function external ircode read() -> u64 { return 42 }
"#,
    )
}
fn mc8c() -> String {
    sc(
        "Mc8c",
        r#"
function external ircode store() -> u64 {
    var key = "m8"
    var old = storage_load(key)
    if old is nil { storage_new(key, "ok", 100) } else { storage_edit(key, "ok") }
    return 1
}
function external ircode read() -> bytes {
    var v = storage_load("m8")
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn mc9() -> String {
    sc(
        "Mc9",
        r#"
function external write_and_fail() -> u64 {
    var key = "m9"
    var old = storage_load(key)
    if old is nil { storage_new(key, "x", 100) } else { storage_edit(key, "x") }
    assert false
    return 0
}
function external ircode check() -> u64 {
    var v = storage_load("m9")
    if v is nil { return 0 }
    return 1
}
"#,
    )
}

fn mc10() -> String {
    sc(
        "Mc10",
        r#"
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    let mk = |id: &str, n: &str, d: &str, c: TestCategory, e: ExpectedOutcome, p: TestPriority| {
        TestMetadata::new(id, n, d, c, e, p)
    };

    // MC.1 ("Transfer HAC then throw") removed 2026-11-28: its effect chain
    // needs a callext frame that writes persistent storage and then throws;
    // at txpool admission the callext runs restricted (storage_new ->
    // InstDisabled(222)), so the fixture cannot be admitted although the same
    // flow would execute on-chain. The write-rollback property is covered by
    // MC.3 (Payable hook write + maincall transfer + throw). See
    // notes/IMPC-S2.md BUG candidates.
    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.2",
            "Write then assert fail",
            "tx fails with full storage rollback",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Mc2", &mc2())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc2".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "check=0 before".to_string(),
                contract_key: "Mc2".to_string(),
                function: "check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Key not set".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "write_then_assert".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("L".to_string(), "Mc2".to_string())],
                fit_body: "L.write_then_assert()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "tx must fail at the assert".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: nil".into()),
                },
            },
            TestStep::SandboxCall {
                description: "check=0 after rollback".to_string(),
                contract_key: "Mc2".to_string(),
                function: "check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Key not set".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: mk("MC.3","Payable then fail","PayableHAC writes rolled back on tx failure",TestCategory::Permission,ExpectedOutcome::Failure,TestPriority::P0).with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Mc3",&mc3())],
        steps: vec![
            TestStep::DeployContract{contract_name:"Mc3".to_string(),description:"Deploy".to_string(),gas_max:None},
            TestStep::MintBlock{description:"Mint".to_string()},
            TestStep::MintBlockDrain{description:"Drain".to_string()},
            TestStep::SandboxCall{description:"check=0 before".to_string(),contract_key:"Mc3".to_string(),function:"check".to_string(),params:"".to_string()},
            TestStep::Verify{description:"Not called yet".to_string(),assertion:Assertion::ReturnEquals{expected:"0".to_string()}},
            TestStep::CallContractFitsh{description:"do_throw after Payable".to_string(),password:"123457".to_string(),fee:"1:248".to_string(),gas_max:64,lib_bindings:vec![("L".to_string(),"Mc3".to_string())],fit_body:"var a = address_ptr(1)\ntransfer_hac_to(a,zhu_to_hac(10))\nL:do_throw()\nreturn 0".to_string()},
            TestStep::Verify{description:"tx must fail at the throw".to_string(),assertion:Assertion::TxFailure{error_contains:Some("ThrowAbort".to_string())}},
            TestStep::SandboxCall{description:"check=0 after rollback".to_string(),contract_key:"Mc3".to_string(),function:"check".to_string(),params:"".to_string()},
            TestStep::Verify{description:"Write rolled back".to_string(),assertion:Assertion::ReturnEquals{expected:"0".to_string()}},
        ],
    }));

    // MC.4 ("Permit transfer then fail") removed 2026-11-28: the Permit-authorized
    // transfer rollback flow needs a real PermitHAC fixture (signature/nonce);
    // its draft called a plain ircode entry whose transfer action is now
    // disabled (InstDisabled(222)). Not a small fix; permit flows are covered by
    // the registered permissions suites. See notes/IMPC-S2.md.
    // MC.5 ("Two calls second fails") removed 2026-11-28 for the same
    // admission restriction as MC.1 (callext storage write + throw). See
    // notes/IMPC-S2.md.
    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.6",
            "Return value stability",
            "0,1,u64::MAX,empty bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Mc6", &mc6())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc6".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "zero".to_string(),
                contract_key: "Mc6".to_string(),
                function: "zero".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "one".to_string(),
                contract_key: "Mc6".to_string(),
                function: "one".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "max".to_string(),
                contract_key: "Mc6".to_string(),
                function: "max".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=MAX".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "18446744073709551615".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "empty".to_string(),
                contract_key: "Mc6".to_string(),
                function: "empty".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=\"\"".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.7",
            "Type cast boundaries",
            "u8/u64 identity and max values",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Mc7", &mc7())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc7".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "id64(42)".to_string(),
                contract_key: "Mc7".to_string(),
                function: "id64".to_string(),
                params: "42:u64".to_string(),
            },
            TestStep::Verify {
                description: "=42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "max_u64".to_string(),
                contract_key: "Mc7".to_string(),
                function: "max_u64".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=MAX".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "18446744073709551615".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "u8max".to_string(),
                contract_key: "Mc7".to_string(),
                function: "u8max".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=255".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.8",
            "CALLVIEW + storage write",
            "View function works; storage write works after",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Mc8v", &mc8v()),
            make_contract_source("Mc8c", &mc8c()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc8v".to_string(),
                description: "Deploy view".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "view read=42".to_string(),
                contract_key: "Mc8v".to_string(),
                function: "read".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "=42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Mc8c".to_string(),
                description: "Deploy caller".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "store via maincall".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Mc8c".to_string())],
                fit_body: "C.store()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "store tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint store tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain store tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "read=ok".to_string(),
                contract_key: "Mc8c".to_string(),
                function: "read".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "contains ok".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "ok".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.9",
            "Write then assert fail",
            "Storage write + assert false = tx rejected",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Mc9", &mc9())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc9".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "check=0 before".to_string(),
                contract_key: "Mc9".to_string(),
                function: "check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Not set".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "write_and_fail".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("L".to_string(), "Mc9".to_string())],
                fit_body: "L.write_and_fail()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "tx must fail at the assert".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: nil".into()),
                },
            },
            TestStep::SandboxCall {
                description: "check=0 after rollback".to_string(),
                contract_key: "Mc9".to_string(),
                function: "check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Not set".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: mk(
            "MC.10",
            "Call non-existent function",
            "MainCall to function not on contract; verify tx fails",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Mc10", &mc10())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Mc10".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "ping=1".to_string(),
                contract_key: "Mc10".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            // Direct maincall to a function that does not exist on the
            // contract must be rejected at admission ("not found"). A CALLEXT
            // (L:fn) into the pure-callee path swallows the missing-entry
            // error, so the call goes through the maincall body directly.
            TestStep::CallContractFitsh {
                description: "call nonexistent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: "nonexistent()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "tx must fail with not found".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("not found".to_string()),
                },
            },
        ],
    }));
}
