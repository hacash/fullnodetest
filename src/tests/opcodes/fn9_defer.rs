use crate::testing::*;

fn defer_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract DeferTest {

    // Single PayableHAC used for DEFER.1, DEFER.3, DEFER.4
    // Use amount to determine behavior:
    //   amount == zhu_to_hac(10) ->normal defer (DEFER.1)
    //   amount == zhu_to_hac(20) ->defer + throw (DEFER.3)
    //   amount == zhu_to_hac(30) ->defer + abort (DEFER.4)
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var h = intent_new("defer_hac")
        intent_use(h)
        if amount == zhu_to_hac(10) {
            intent_put("mode", "normal")
            defer(nil)
        } else if amount == zhu_to_hac(20) {
            intent_put("mode", "throw")
            defer(nil)
            throw 42
        } else if amount == zhu_to_hac(30) {
            intent_put("mode", "abort")
            defer(nil)
            abort
        }
        return 0
    }

    // Required: Deferred callback -VM calls this after defer(nil) is registered
    abstract Deferred() {
        return 0
    }

    // PayableSAT used for DEFER.2 (storage + defer)
    abstract PayableSAT(from_addr: address, amount: u64) {
        var sk = "stored_key"
        var old = storage_load(sk)
        if old is nil {
            storage_new(sk, "before_defer", 100)
        } else {
            storage_edit(sk, "before_defer")
        }
        var h = intent_new("defer_sat")
        intent_use(h)
        intent_put("sk", sk)
        defer(nil)
        return 0
    }

    function external ircode read_storage(k2: bytes) -> bytes {
        var v = storage_load(k2)
        if v is nil {
            return ""
        }
        return v
    }
}
"#
    .to_string()
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&defer_contract()).is_ok(),
            "DeferTest"
        );
    }
}

fn deploy_mint_drain() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "DeferTest".into(),
            description: "D".into(),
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

fn call(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "call".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 96,
        lib_bindings: vec![("C".to_string(), "DeferTest".to_string())],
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

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEFER.1",
            "defer via PayableHAC",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("DeferTest", &defer_contract())],
        steps: {
            let mut s = deploy_mint_drain();
            s.push(call(
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))",
            ));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "defer ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEFER.2",
            "defer storage persists",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("DeferTest", &defer_contract())],
        steps: {
            let mut s = deploy_mint_drain();
            s.push(call(
                "var adr = address_ptr(1)\ntransfer_sat_to(adr, 1000 as u64)",
            ));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "defer+storage ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::MintBlockDrain {
                description: "Dr".into(),
            });
            s.push(TestStep::SandboxCall {
                description: "read storage".into(),
                contract_key: "DeferTest".into(),
                function: "read_storage".into(),
                params: "0x73746f7265645f6b6579:bytes".into(),
            });
            s.push(TestStep::Verify {
                description: "storage preserved".into(),
                assertion: Assertion::ReturnContains {
                    substring: "before_defer".into(),
                },
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEFER.3",
            "defer then throw",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("DeferTest", &defer_contract())],
        steps: {
            let mut s = deploy_mint_drain();
            s.push(call(
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(20))",
            ));
            s.push(expect_reject(
                "throw after defer registration aborts the tx",
                "ThrowAbort(151): VM return failed: 42u8",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.DEFER.4",
            "defer then abort",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("DeferTest", &defer_contract())],
        steps: {
            let mut s = deploy_mint_drain();
            s.push(call(
                "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(30))",
            ));
            s.push(expect_reject(
                "abort after defer registration aborts the tx",
                "ThrowAbort(151): VM return failed: nil",
            ));
            s
        },
    }));
}
