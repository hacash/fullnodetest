use crate::testing::*;

fn intent_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract IntentTest {

    function external ircode test_put_get(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("mykey", "myval")
        var v = intent_get("mykey")
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode test_has_true(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "v")
        if intent_has("k") {
            return 1
        }
        return 0
    }

    function external ircode test_len(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")
        return intent_len()
    }

    function external ircode test_del(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "v")
        intent_del("k")
        if intent_has("k") {
            return 0
        }
        return 1
    }

    function external ircode test_clear(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_clear()
        return intent_len()
    }

    function external ircode test_keys(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        var ks = intent_keys()
        if ks is nil {
            return 0
        }
        var len1 = length(ks) as u64
        if len1 != 1 {
            return 0
        }
        return 1
    }

    function external ircode test_take(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "takeval")
        var v2 = intent_take("k")
        if v2 is nil {
            return 0
        }
        if intent_has("k") {
            return 0
        }
        return 1
    }

    function external ircode test_destroy(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "v")
        intent_destroy()
        intent_len()
        return 1
    }

    function external ircode test_destroy_if_empty(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "v")
        if intent_destroy_if_empty() {
            return 0
        }
        return 1
    }

    function external ircode test_has_all(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        if intent_has_all(["a", "b", "c"]) {
            return 1
        }
        return 0
    }

    function external ircode test_has_any(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        if intent_has_any(["a", "b"]) {
            return 1
        }
        return 0
    }

    function external ircode test_put_if_absent(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var added1 = intent_put_if_absent("fresh", "val")
        if added1 == false {
            return 0
        }
        var v3 = intent_get("fresh")
        if v3 is nil {
            return 0
        }
        return 1
    }

    function external ircode test_replace(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "old")
        intent_replace("k", "newval")
        var v4 = intent_get("k")
        if v4 is nil {
            return 0
        }
        return 1
    }

    function external ircode test_replace_if(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "match_me")
        var ok1 = intent_replace_if("k", "match_me", "replaced")
        if ok1 == false {
            return 0
        }
        var v5 = intent_get("k")
        if v5 is nil {
            return 0
        }
        return 1
    }

    function external ircode test_rename(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("old_name", "val")
        intent_rename("old_name", "new_name")
        if intent_has("old_name") {
            return 0
        }
        if intent_has("new_name") == false {
            return 0
        }
        return 1
    }

    function external ircode test_consume(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_consume("a")
        if intent_has("b") == false {
            return 0
        }
        return 1
    }

    function external ircode test_consume_many(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_consume_many(["a", "b"])
        if intent_has("c") == false {
            return 0
        }
        if intent_has("d") == false {
            return 0
        }
        return 1
    }

    function external ircode test_take_if(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "match_val")
        var r18 = intent_take_if("k", "match_val")
        if r18 is nil {
            return 0
        }
        var flag18 = item_get(r18, 0)
        if flag18 == false {
            return 0
        }
        return 1
    }

    function external ircode test_require_eq(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "expected_val")
        intent_require_eq("k", "expected_val")
        return 1
    }

    function external ircode test_require_absent(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_require_absent("nonexistent")
        return 1
    }

    function external ircode test_require_many(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_require_many(["a", "b", "c"])
        return 1
    }

    function external ircode test_keys_page(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        var p22 = intent_keys_page(0, 3)
        if p22 is nil {
            return 0
        }
        return 1
    }

    function external ircode test_keys_after(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        var r23 = intent_keys_after(nil, 2)
        if r23 is nil {
            return 0
        }
        return 1
    }

    function external ircode test_nested_pop(key: bytes) -> u64 {
        var h1 = intent_new(key)
        intent_use(h1)
        intent_put("f1", "v1")
        var h2 = intent_new(key)
        intent_use(h2)
        intent_put("f2", "v2")
        intent_pop()
        if intent_has("f1") == false {
            return 0
        }
        return 1
    }
}
"#
    .to_string()
}

fn call_step(func: &str, params: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("call {}", func),
        password: "123457".into(),
        fee: "".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
        fit_body: format!("C.{}({})\nreturn 0", func, params),
    }
}

fn deploy_mint_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "IntentTest".into(),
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

fn nt(
    id: &str,
    name: &str,
    func: &str,
    params: &str,
    mint: bool,
    fail: Option<&str>,
) -> Box<SimpleTestCase> {
    let exp = if fail.is_some() {
        ExpectedOutcome::Failure
    } else {
        ExpectedOutcome::Success
    };
    let mut steps = deploy_mint_steps();
    steps.push(call_step(func, params));
    if let Some(err) = fail {
        steps.push(TestStep::Verify {
            description: format!("Verify rejection: {}", name),
            assertion: Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
        });
    }
    if mint {
        steps.push(TestStep::MintBlock {
            description: "M".into(),
        });
        steps.push(TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        });
    }
    Box::new(SimpleTestCase {
        metadata: TestMetadata::new(id, name, "", TestCategory::CallLogic, exp, TestPriority::P1),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps,
    })
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&intent_contract()).is_ok(),
            "IntentTest"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(nt(
        "FN.INTENT.1",
        "intent_new+put+get",
        "test_put_get",
        "\"i1\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.2",
        "intent_has",
        "test_has_true",
        "\"i2\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.3",
        "intent_len",
        "test_len",
        "\"i3\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.4",
        "intent_del",
        "test_del",
        "\"i4\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.5",
        "intent_clear",
        "test_clear",
        "\"i5\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.6",
        "intent_keys",
        "test_keys",
        "\"i6\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.7",
        "intent_take",
        "test_take",
        "\"i7\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.8",
        "intent_destroy fails",
        "test_destroy",
        "\"i8\"",
        false,
        Some("IntentNotFound(711): intent 1 not found"),
    ));
    r.register(nt(
        "FN.INTENT.9",
        "destroy_if_empty",
        "test_destroy_if_empty",
        "\"i9\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.10",
        "intent_has_all",
        "test_has_all",
        "\"i10\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.11",
        "intent_has_any",
        "test_has_any",
        "\"i11\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.12",
        "put_if_absent",
        "test_put_if_absent",
        "\"i12\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.13",
        "intent_replace",
        "test_replace",
        "\"i13\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.14",
        "replace_if",
        "test_replace_if",
        "\"i14\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.15",
        "intent_rename",
        "test_rename",
        "\"i15\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.16",
        "intent_consume",
        "test_consume",
        "\"i16\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.17",
        "consume_many",
        "test_consume_many",
        "\"i17\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.18",
        "take_if",
        "test_take_if",
        "\"i18\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.19",
        "require_eq",
        "test_require_eq",
        "\"i19\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.20",
        "require_absent",
        "test_require_absent",
        "\"i20\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.21",
        "require_many",
        "test_require_many",
        "\"i21\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.22",
        "keys_page",
        "test_keys_page",
        "\"i22\"",
        true,
        None,
    ));
    r.register(nt(
        "FN.INTENT.23",
        "keys_after",
        "test_keys_after",
        "\"i23\"",
        true,
        None,
    ));
    // The VM rejects a second intent_new on a kind that is already open
    // (IntentError 153 "intent kind already open") — same-key stacking was
    // never legal in the current intent model, so this probe now documents
    // the rejection.
    r.register(nt(
        "FN.INTENT.24",
        "nested intent same-key rejected",
        "test_nested_pop",
        "\"i24\"",
        false,
        Some("IntentAlreadyOpen(704): intent kind already open for this contract"),
    ));
}
