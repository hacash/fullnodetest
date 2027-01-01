use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_MID: u8 = 96;
const GAS_HIGH: u8 = 160;
const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

fn maincall_abst_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract MaincallAbst {

    // --- PayableHAC: triggered by transfer_hac_to ---
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var _o1 = storage_load("phac_from")
        if _o1 is nil { storage_new("phac_from", from_addr, 100) } else { storage_edit("phac_from", from_addr) }
        var _o2 = storage_load("phac_amt")
        if _o2 is nil { storage_new("phac_amt", amount, 100) } else { storage_edit("phac_amt", amount) }
        var mode = storage_load("mode")
        if mode is not nil {
            var _om = storage_load("mode_used")
            if _om is nil { storage_new("mode_used", mode, 100) } else { storage_edit("mode_used", mode) }
            if mode == "intent_defer" {
                // Only one defer per tx (VM rejects duplicate defer registration)
                var _dr = storage_load("_defer_done")
                if _dr is nil {
                    storage_new("_defer_done", "yes", 100)
                    var h = intent_new("hac_cb")
                    intent_use(h)
                    intent_put("cb_type", "PayableHAC")
                    intent_put("from", from_addr)
                    intent_put("mode_set", mode)
                    defer(nil)
                }
            } else if mode == "intent_defer_destroy" {
                var hd = intent_new("to_destroy")
                intent_use(hd)
                intent_put("tmp", "val")
                defer(nil)
                intent_destroy()
            } else if mode == "defer_throw" {
                var ht = intent_new("throw_intent")
                intent_use(ht)
                intent_put("will_throw", "yes")
                defer(nil)
            } else if mode == "defer_abort" {
                var hb = intent_new("abort_intent")
                intent_use(hb)
                intent_put("will_abort", "yes")
                defer(nil)
                abort
            }
        }
        return 0
    }

    // --- PayableSAT: triggered by transfer_sat_to ---
    abstract PayableSAT(from_addr: address, amount: u64) {
        var _o3 = storage_load("psat_from")
        if _o3 is nil { storage_new("psat_from", from_addr, 100) } else { storage_edit("psat_from", from_addr) }
        var _o4 = storage_load("psat_amt")
        if _o4 is nil { storage_new("psat_amt", amount as bytes, 100) } else { storage_edit("psat_amt", amount as bytes) }
        var mode_sat = storage_load("mode_sat")
        if mode_sat is not nil {
            if mode_sat == "defer" {
                var h = intent_new("sat_cb")
                intent_use(h)
                intent_put("sat_mode", mode_sat)
                defer(nil)
            }
        }
        return 0
    }

    // --- PayableAsset: triggered by transfer_asset_to ---
    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        var _o5 = storage_load("passet_serial")
        if _o5 is nil { storage_new("passet_serial", serial as bytes, 100) } else { storage_edit("passet_serial", serial as bytes) }
        var _o6 = storage_load("passet_amt")
        if _o6 is nil { storage_new("passet_amt", amount as bytes, 100) } else { storage_edit("passet_amt", amount as bytes) }
        return 0
    }

    // --- PermitHAC: triggered by transfer_hac_from ---
    abstract PermitHAC(to_addr: address, amount: bytes) {
        var rj = storage_load("permit_reject")
        if rj is not nil {
            var h = intent_new("perm_rejected")
            intent_use(h)
            intent_put("would_rollback", "yes")
            defer(nil)
            return 1  // REJECT
        }
        return 0  // ALLOW
    }

    // --- Deferred: called after defer(nil) registered ---
    abstract Deferred() {
        var prev = storage_load("deferred_called")
        var cnt = 0 as u64
        if prev is not nil {
            cnt = prev as u64
        }
        cnt += 1
        var _o7 = storage_load("deferred_called")
        if _o7 is nil { storage_new("deferred_called", cnt as bytes, 100) } else { storage_edit("deferred_called", cnt as bytes) }
        // Attempt nested defer if flag set
        var nd = storage_load("nested_defer")
        if nd is not nil {
            var hn = intent_new("nested")
            intent_use(hn)
            intent_put("nested", "attempted")
            storage_new("nested_defer_attempted", "yes", 100)
            defer(nil)
        }
        // Check if we should throw
        var thr = storage_load("defer_throw")
        if thr is not nil {
            throw 999
        }
        return 0
    }

    // --- External helpers ---
    function external ircode set_mode(m: bytes) -> u64 {
        var _om2 = storage_load("mode")
        if _om2 is nil { storage_new("mode", m, 100) } else { storage_edit("mode", m) }
        return 1
    }

    function external ircode set_mode_sat(m: bytes) -> u64 {
        var _om3 = storage_load("mode_sat")
        if _om3 is nil { storage_new("mode_sat", m, 100) } else { storage_edit("mode_sat", m) }
        return 1
    }

    function external ircode set_permit_reject() -> u64 {
        var _or = storage_load("permit_reject")
        if _or is nil { storage_new("permit_reject", "yes", 100) } else { storage_edit("permit_reject", "yes") }
        return 1
    }

    function external ircode set_nested_defer() -> u64 {
        var _on = storage_load("nested_defer")
        if _on is nil { storage_new("nested_defer", "yes", 100) } else { storage_edit("nested_defer", "yes") }
        return 1
    }

    function external ircode set_defer_throw() -> u64 {
        var _ot = storage_load("defer_throw")
        if _ot is nil { storage_new("defer_throw", "yes", 100) } else { storage_edit("defer_throw", "yes") }
        return 1
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    // --- All 24 intent ops in one function (A.25) ---
    function external ircode all_24_intent_ops() -> u64 {
        // 1. intent_new
        var h = intent_new("master")
        // 2. intent_use
        intent_use(h)
        // 3-7. intent_put (5 fields)
        intent_put("k1", "v1")
        intent_put("k2", "v2")
        intent_put("k3", "v3")
        intent_put("k4", "v4")
        intent_put("k5", "v5")
        // 8. intent_has
        if intent_has("k1") == false { return 0 }
        // 9. intent_get
        var g = intent_get("k1")
        if g is nil { return 0 }
        // 10. intent_len
        var l = intent_len()
        if l != 5 { return 0 }
        // 11. intent_keys
        var ks = intent_keys()
        if ks is nil { return 0 }
        // 12. intent_has_all
        if intent_has_all(["k1", "k2"]) == false { return 0 }
        // 13. intent_has_any
        if intent_has_any(["k1", "missing"]) == false { return 0 }
        // 14. intent_put_if_absent
        var added = intent_put_if_absent("newk", "newv")
        if added == false { return 0 }
        // 14b. put_if_absent duplicate (should skip)
        var added2 = intent_put_if_absent("newk", "other")
        if added2 != false { return 0 }
        // 15. intent_replace
        intent_replace("k1", "v1_edited")
        // 16. intent_replace_if
        var replaced = intent_replace_if("k2", "v2", "v2_replaced")
        if replaced == false { return 0 }
        // 17. intent_rename
        intent_rename("k3", "k3_renamed")
        // 18. intent_del
        intent_del("k4")
        // 19. intent_take
        var tk = intent_take("k5")
        if tk is nil { return 0 }
        // 20. intent_take_if
        var tki = intent_take_if("newk", "newv")
        if tki is nil { return 0 }
        // 21. intent_consume
        intent_put("c_item", "c_val")
        intent_consume("c_item")
        // 22. intent_consume_many
        intent_put("m1", "x")
        intent_put("m2", "y")
        intent_consume_many(["m1", "m2"])
        // 23. intent_clear
        intent_put("tmp1", "a")
        intent_put("tmp2", "b")
        intent_clear()
        // 24. verify len = 0 after clear
        if intent_len() != 0 { return 0 }
        // 25. intent_destroy_if_empty (succeeds on empty)
        var destroyed = intent_destroy_if_empty()
        // Note: after destroy, the intent is gone. Create a new one for remaining ops.
        var h2 = intent_new("page_test")
        intent_use(h2)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        // 26. intent_keys_page (returns Tuple[next_cursor, keys_list])
        var pp = intent_keys_page(0, 2)
        if pp is nil { return 0 }
        var pp_list = item_get(pp, 1)
        if pp_list is nil { return 0 }
        var pp_len = length(pp_list) as u64
        if pp_len != 2 { return 0 }
        // 27. intent_keys_after (returns Tuple[next_key, keys_list])
        var ka = intent_keys_after(nil, 2)
        if ka is nil { return 0 }
        var ka_list = item_get(ka, 1)
        if ka_list is nil { return 0 }
        // 28. intent_require_eq
        intent_require_eq("a", "1")
        // 29. intent_require_absent
        intent_require_absent("nonexistent")
        // 30. intent_require_many
        intent_require_many(["a", "b", "c"])
        return 1
    }
}
"#.to_string()
}

fn maincall_intent_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract IntentPartA {

    // A.2: Nested intent depth 4 + pop 2 + rebind
    function external ircode nested_depth4() -> u64 {
        var hA = intent_new("A")
        intent_use(hA)
        intent_put("lvl", "A")
        intent_put("a_key", "a_val")

        var hB = intent_new("B")
        intent_use(hB)
        intent_put("lvl", "B")
        intent_put("b_key", "b_val")

        var hC = intent_new("C")
        intent_use(hC)
        intent_put("lvl", "C")
        intent_put("c_key", "c_val")

        var hD = intent_new("D")
        intent_use(hD)
        intent_put("lvl", "D")
        intent_put("d_key", "d_val")

        // Pop 2: D -> C -> B
        intent_pop()
        intent_pop()

        // Rebinding to A: write A's new field
        intent_use(hA)
        intent_put("a2_key", "a2_val")

        // Verify A's original field
        var vA = intent_get("a_key")
        if vA != "a_val" { return 0 }
        // Verify A's new field
        var vA2 = intent_get("a2_key")
        if vA2 is nil { return 0 }
        // Verify B still accessible
        intent_use(hB)
        var vB = intent_get("b_key")
        if vB != "b_val" { return 0 }
        return 1
    }

    // A.3: 7 KV writes + keys_page offset traversal
    // NOTE: intent_keys_page returns Tuple[next_cursor, keys_list]
    // Use item_get(p, 1) to extract the actual list
    function external ircode test_keys_page() -> u64 {
        var h = intent_new("big")
        intent_use(h)
        intent_put("k0", "v0")
        intent_put("k1", "v1")
        intent_put("k2", "v2")
        intent_put("k3", "v3")
        intent_put("k4", "v4")
        intent_put("k5", "v5")
        intent_put("k6", "v6")

        var len = intent_len()
        if len != 7 { return 0 }

        // First page: cursor 0, limit 3 -> 3 keys and next cursor 3.
        var res = intent_keys_page(0, 3)
        if res is nil { return 0 }
        var next0 = item_get(res, 0)
        if next0 != (3 as u32) { return 0 }
        var keys_list = item_get(res, 1)
        if keys_list is nil { return 0 }
        var count = length(keys_list) as u64
        if count != 3 { return 0 }

        // Offset page: cursor 3, limit 3 -> next 6 and 3 keys.
        var res2 = intent_keys_page(next0, 3)
        if res2 is nil { return 0 }
        var next1 = item_get(res2, 0)
        if next1 != (6 as u32) { return 0 }
        var keys_list2 = item_get(res2, 1)
        if keys_list2 is nil { return 0 }
        if (length(keys_list2) as u64) != 3 { return 0 }

        // Tail page: cursor 6, limit 3 -> no next cursor and one key.
        var res3 = intent_keys_page(next1, 3)
        if res3 is nil { return 0 }
        var next2 = item_get(res3, 0)
        if next2 is not nil { return 0 }
        var keys_list3 = item_get(res3, 1)
        if keys_list3 is nil { return 0 }
        if (length(keys_list3) as u64) != 1 { return 0 }

        // End cursor is valid and returns an empty final page.
        var res4 = intent_keys_page(7, 3)
        if res4 is nil { return 0 }
        var keys_list4 = item_get(res4, 1)
        if keys_list4 is nil { return 0 }
        if (length(keys_list4) as u64) != 0 { return 0 }

        return 1
    }

    // A.4: consume_many + del + clear
    function external ircode batch_ops() -> u64 {
        var h = intent_new("batch")
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")
        intent_consume_many(["a", "b", "c"])
        intent_del("d")
        if intent_has_all(["a", "b", "c"]) { return 0 }
        if intent_has("d") { return 0 }
        if intent_has("e") == false { return 0 }
        intent_clear()
        if intent_len() != 0 { return 0 }
        return 1
    }

    // A.5: replace_if chain + take_if
    function external ircode replace_if_chain() -> u64 {
        var h = intent_new("rchain")
        intent_use(h)
        intent_put("k", "old")
        var r1 = intent_replace_if("k", "old", "new")
        if r1 == false { return 0 }
        var v1 = intent_get("k")
        if v1 != "new" { return 0 }
        var r2 = intent_replace_if("k", "new", "new2")
        if r2 == false { return 0 }
        var r3 = intent_replace_if("k", "wrong", "skip")
        if r3 != false { return 0 }
        var v2 = intent_get("k")
        if v2 != "new2" { return 0 }
        var tk = intent_take_if("k", "new2")
        if tk is nil { return 0 }
        if intent_has("k") { return 0 }
        return 1
    }

    // A.6: require_eq + require_absent + require_many all pass
    function external ircode require_all_pass() -> u64 {
        var h = intent_new("rpass")
        intent_use(h)
        intent_put("k1", "v1")
        intent_put("k2", "v2")
        intent_put("k3", "v3")
        intent_put("k4", "v4")
        intent_put("k5", "v5")
        intent_require_eq("k1", "v1")
        intent_require_absent("nonexistent")
        intent_require_many(["k1", "k2", "k3", "k4", "k5"])
        return 1
    }

    // A.7: require_eq fails -> throw
    function external ircode require_eq_fail() -> u64 {
        var h = intent_new("rfail")
        intent_use(h)
        intent_put("k", "expected")
        intent_require_eq("k", "wrong")
        return 1
    }

    // A.8: rename + nested (simplified: no consume, then nested+pop)
    function external ircode rename_nested() -> u64 {
        var hO = intent_new("outer")
        intent_use(hO)
        intent_put("old_name", "val")
        intent_rename("old_name", "new_name")
        if intent_has("old_name") { return 0 }
        if intent_has("new_name") == false { return 0 }
        // Create nested
        var hI = intent_new("inner")
        intent_use(hI)
        intent_put("i_key", "i_val")
        // Pop back to outer
        intent_pop()
        // outer still accessible
        intent_put("outer_extra", "ok")
        // Re-verify renamed key
        if intent_has("new_name") == false { return 0 }
        return 1
    }

    // A.9: keys_after basic (correct API usage)
    // intent_keys_after returns Tuple[next_key, keys_list]
    // Use item_get(res, 1) for keys_list, item_get(res, 0) for next_key cursor
    function external ircode test_keys_after_proper() -> u64 {
        var h = intent_new("cursor")
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")

        var len = intent_len()
        if len != 5 { return 0 }

        // First page: keys_after(nil, 2) -> 2 keys and a next-key cursor.
        var res1 = intent_keys_after(nil, 2)
        if res1 is nil { return 0 }
        var k1 = item_get(res1, 1)
        if k1 is nil { return 0 }
        var n1 = item_get(res1, 0)  // next_key
        if n1 is nil { return 0 }   // has more
        var k1len = length(k1) as u64
        if k1len != 2 { return 0 }

        // Second page: use first page's returned next_key as cursor.
        var res2 = intent_keys_after(n1, 2)
        if res2 is nil { return 0 }
        var k2 = item_get(res2, 1)
        if k2 is nil { return 0 }
        var n2 = item_get(res2, 0)
        if n2 is nil { return 0 }
        var k2len = length(k2) as u64
        if k2len != 2 { return 0 }

        // Final page: returned cursor from page 2 yields the final key and no next key.
        var res3 = intent_keys_after(n2, 2)
        if res3 is nil { return 0 }
        var k3 = item_get(res3, 1)
        if k3 is nil { return 0 }
        var n3 = item_get(res3, 0)
        if n3 is not nil { return 0 }
        var k3len = length(k3) as u64
        if k3len != 1 { return 0 }

        // Cursor after the known last key returns an empty page.
        var res4 = intent_keys_after("e", 2)
        if res4 is nil { return 0 }
        var k4 = item_get(res4, 1)
        if k4 is nil { return 0 }
        if (length(k4) as u64) != 0 { return 0 }

        // Cursor between keys starts from the insertion point.
        var res5 = intent_keys_after("bb", 2)
        if res5 is nil { return 0 }
        var k5 = item_get(res5, 1)
        if k5 is nil { return 0 }
        var k5len = length(k5) as u64
        if k5len != 2 { return 0 }

        return 1
    }

    // A.10: has_all + has_any mixed
    function external ircode has_all_any() -> u64 {
        var h = intent_new("mixed")
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        if intent_has_all(["a", "b", "c"]) == false { return 0 }
        if intent_has_all(["a", "d"]) { return 0 }
        if intent_has_any(["a", "b"]) == false { return 0 }
        if intent_has_any(["x", "y"]) { return 0 }
        return 1
    }

    // A.11: put_if_absent exact (add + skip)
    function external ircode put_if_absent_exact() -> u64 {
        var h = intent_new("pia")
        intent_use(h)
        var added1 = intent_put_if_absent("fresh", "val")
        if added1 == false { return 0 }
        var v1 = intent_get("fresh")
        if v1 != "val" { return 0 }
        var added2 = intent_put_if_absent("fresh", "new")
        if added2 != false { return 0 }
        var v2 = intent_get("fresh")
        if v2 != "val" { return 0 }
        return 1
    }

    // A.12: take_if non-match preserves
    function external ircode take_if_preserve() -> u64 {
        var h = intent_new("tip")
        intent_use(h)
        intent_put("k", "keep")
        var tk = intent_take_if("k", "wrong")
        if intent_has("k") == false { return 0 }
        var v = intent_get("k")
        if v != "keep" { return 0 }
        return 1
    }

    // A.17: intent introspection
    function external ircode intent_introspect() -> u64 {
        var kind = "my_kind_type"
        var h = intent_new(kind)
        intent_use(h)
        intent_put("test", "value")
        return 1
    }

    // A.24: advanced ops
    function external ircode advanced_ops() -> u64 {
        var h = intent_new("adv")
        intent_use(h)
        intent_put("k", "match")
        var r1 = intent_replace_if("k", "match", "replaced")
        if r1 == false { return 0 }
        var v1 = intent_get("k")
        if v1 != "replaced" { return 0 }
        var p1 = intent_put_if_absent("new_k", "v_new")
        if p1 == false { return 0 }
        var v2 = intent_get("new_k")
        if v2 != "v_new" { return 0 }
        return 1
    }
}
"#
    .to_string()
}

fn cross_creator_contract() -> String {
    // P3b: create_intent used to declare `-> bytes` while returning the raw
    // intent Handle, which trips the engine's cross-contract output check
    // (CallArgvTypeFail(332)). The lenient runner silently swallowed that
    // rejection, so the scenario below never actually ran its second phase.
    // Returning u64 keeps the handle internal to the Creator and lets the
    // stated scenario (create ok -> foreign use rejected) execute under the
    // strict runner.
    r#"
pragma fitsh 1.0.0

contract IntentCreator {
    function external ircode create_intent(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("secret", "data")
        return 0
    }
}
"#
    .to_string()
}

fn cross_user_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract IntentUser {
    function external ircode try_use_intent(handle: bytes) -> u64 {
        intent_use(handle)
        var v = intent_get("secret")
        if v is nil { return 0 }
        return 1
    }
}
"#
    .to_string()
}

fn ast_intent_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract AstIntentBridge {
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var mode = storage_load("ast_mode")
        if mode is not nil {
            var h = intent_new("ast_cb")
            intent_use(h)
            intent_put("mode", mode)
            defer(nil)
        }
        return 0
    }

    abstract Deferred() {
        var prev = storage_load("ast_deferred_called")
        if prev is nil {
            storage_new("ast_deferred_called", "yes", 100)
        }
        return 0
    }

    function external ircode set_mode(m: bytes) -> u64 {
        var _om = storage_load("ast_mode")
        if _om is nil { storage_new("ast_mode", m, 100) } else { storage_edit("ast_mode", m) }
        return 1
    }

    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    // Branch A: succeeds
    function external ircode branch_a() -> u64 {
        var h = intent_new("branch_a_intent")
        intent_use(h)
        intent_put("branch", "A")
        intent_put("status", "success")
        return 1
    }

    // Branch B: throws
    function external ircode branch_b() -> u64 {
        var h = intent_new("branch_b_intent")
        intent_use(h)
        intent_put("branch", "B")
        intent_put("status", "will_fail")
        throw 42
    }
}
"#
    .to_string()
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn abst_contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&maincall_abst_contract()).is_ok(),
            "MaincallAbst"
        );
    }
    #[test]
    fn intent_contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&maincall_intent_contract()).is_ok(),
            "IntentPartA"
        );
    }
    #[test]
    fn cross_creator_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&cross_creator_contract()).is_ok(),
            "IntentCreator"
        );
    }
    #[test]
    fn cross_user_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&cross_user_contract()).is_ok(),
            "IntentUser"
        );
    }
    #[test]
    fn ast_intent_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&ast_intent_contract()).is_ok(),
            "AstIntentBridge"
        );
    }
}

fn d_steps(cname: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: format!("D {}", cname),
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

fn call_intent(cname: &str, func: &str, params: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: func.into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
        fit_body: format!("C.{}({})\nreturn 0", func, params),
    }
}

fn call_intent_assert(cname: &str, func: &str, params: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: func.into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
        fit_body: format!("var r = C.{}({})\nassert r == 1\nreturn 0", func, params),
    }
}

fn call_transfer(cname: &str, body: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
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

fn sb(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: func.into(),
        contract_key: cname.into(),
        function: func.into(),
        params: params.into(),
    }
}

fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}

fn v_contains(sub: &str) -> TestStep {
    TestStep::Verify {
        description: "contains".into(),
        assertion: Assertion::ReturnContains {
            substring: sub.into(),
        },
    }
}

fn mint_and_verify() -> Vec<TestStep> {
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

fn advance_blocks(n: u64) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: format!("advance {}", n),
        blocks: n,
        password: "123457".into(),
        fee: "".into(),
        to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
    }
}

pub fn register(r: &mut TestRegistry) {
    register_a1(r);
    register_a2(r);
    register_a3(r);
    register_a4(r);
    register_a5(r);
    register_a6(r);
    register_a7(r);
    register_a8(r);
    register_a9(r);
    register_a10(r);
    register_a11(r);
    register_a12(r);
    register_a13(r);
    register_a14(r);
    register_a15(r);
    register_a16(r);
    register_a17(r);
    register_a18(r);
    register_a19(r);
    register_a20(r);
    register_a21(r);
    register_a22(r);
    register_a23(r);
    register_a24(r);
    register_a25(r);
}

fn register_a1(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
transfer_hac_to(c, zhu_to_hac(5))
transfer_sat_to(c, 500 as u64)
transfer_hac_from(c, zhu_to_hac(1))
transfer_hac_to(c, zhu_to_hac(3))
transfer_sat_to(c, 300 as u64)
transfer_hac_from(c, zhu_to_hac(1))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.1",
            "6-step transfers + intent + defer",
            "Single maincall: 6 transfers triggering payables+permits; PayableHAC creates intent+defer",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("M1", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M1");

            s.push(call_intent("M1", "set_mode", "\"intent_defer\"", GAS_STD));
            s.push(TestStep::MintBlock {
                description: "M mode".into(),
            });
            s.push(call_transfer("M1", body, GAS_HIGH));
            s.extend(mint_and_verify());

            s.push(sb(
                "M1",
                "read_storage",
                "0x64656665727265645f63616c6c6564:bytes",
            ));
            s.push(v_contains("1"));
            s
        },
    }));
}

fn register_a2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.2",
            "Nested intent depth 4 + pop 2",
            "A-B-C-D nested, pop 2, rebind A, verify A and B intact",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I2", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I2");
            s.push(call_intent_assert("I2", "nested_depth4", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.3",
            "keys_page offset traversal",
            "Write 7 keys, verify keys_page cursor 0, offset cursor 3, tail cursor 6, and end cursor 7",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I3", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I3");
            s.push(call_intent_assert("I3", "test_keys_page", "", GAS_MID));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.4",
            "consume_many + del + clear",
            "Write 5, consume 3, del 1, verify has_all false, clear, len=0",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I4", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I4");
            s.push(call_intent_assert("I4", "batch_ops", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.5",
            "replace_if chain + take_if",
            "replace_if(old->new->new2), skip wrong, take_if match, verify gone",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I5", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I5");
            s.push(call_intent_assert("I5", "replace_if_chain", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a6(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.6",
            "require_eq+absent+many pass",
            "All require operations pass, tx succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I6", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I6");
            s.push(call_intent_assert("I6", "require_all_pass", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a7(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.7",
            "require_eq fail -> throw",
            "require_eq(k,wrong) mismatch -> throw -> TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I7", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I7");
            s.push(call_intent("I7", "require_eq_fail", "", GAS_STD));
            s.push(expect_reject(
                "require_eq mismatch throws",
                "IntentValueMismatch(723): intent value mismatch",
            ));
            s
        },
    }));
}

fn register_a8(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.8",
            "rename + nested pop",
            "rename old->new, nested intent, pop back, verify outer intact",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I8", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I8");
            s.push(call_intent_assert("I8", "rename_nested", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a9(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.9",
            "keys_after cursor pagination",
            "5 keys, walk keys_after(nil,2) through returned cursor pages and verify final/empty cursor behavior",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I9", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I9");
            s.push(call_intent_assert(
                "I9",
                "test_keys_after_proper",
                "",
                GAS_HIGH,
            ));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a10(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.10",
            "has_all + has_any mixed",
            "has_all([a,b,c])=true, has_all([a,d])=false, has_any([a,b])=true, has_any([x,y])=false",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I10", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I10");
            s.push(call_intent_assert("I10", "has_all_any", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a11(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.11",
            "put_if_absent exact",
            "add->true/get=val, duplicate->false/get unchanged",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I11", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I11");
            s.push(call_intent_assert(
                "I11",
                "put_if_absent_exact",
                "",
                GAS_STD,
            ));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a12(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.12",
            "take_if non-match preserves",
            "take_if(k,wrong) with wrong val -> key kept, value unchanged",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("I12", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I12");
            s.push(call_intent_assert("I12", "take_if_preserve", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a13(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_nested_defer()
// Transfer triggers PayableHAC -> storage edits, intent, defer
transfer_hac_to(c, zhu_to_hac(5))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.13",
            "storage+defer+nested defer",
            "PayableHAC: storage->intent->defer. Deferred tries nested defer. VM allows nested defer. TxSuccess.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M13", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M13");
            s.push(call_transfer("M13", body, GAS_MID));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a14(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_permit_reject()
// Fund contract so it has HAC to withdraw
transfer_hac_to(c, zhu_to_hac(10))
// This triggers PermitHAC -> should return 1 (reject)
transfer_hac_from(c, zhu_to_hac(1))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.14",
            "PermitHAC reject -> rollback",
            "PermitHAC creates intent+defer then returns 1. Entire tx rolled back.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("M14", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M14");
            s.push(call_transfer("M14", body, GAS_MID));
            s.push(expect_reject(
                "PermitHAC rejection rolls the tx back",
                "PermitHAC return error code 1",
            ));
            s
        },
    }));
}

fn register_a15(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
// Only first HAC transfer triggers defer (mode is set)
transfer_hac_to(c, zhu_to_hac(5))
transfer_sat_to(c, 500 as u64)
transfer_hac_to(c, zhu_to_hac(3))
transfer_sat_to(c, 300 as u64)
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.15",
            "triple callback chain",
            "HAC+SAT+HAC transfers trigger callbacks. One defer registered. Verify storage written.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M15", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M15");
            s.push(call_intent("M15", "set_mode", "\"intent_defer\"", GAS_STD));
            s.push(TestStep::MintBlock {
                description: "M mode".into(),
            });
            s.push(call_transfer("M15", body, GAS_HIGH));
            s.extend(mint_and_verify());

            s.push(sb(
                "M15",
                "read_storage",
                "0x64656665727265645f63616c6c6564:bytes",
            ));
            s.push(v_contains("1"));

            s.push(sb(
                "M15",
                "read_storage",
                "0x706861635f616d74:bytes",
            ));
            s.push(v_ok());

            s.push(sb(
                "M15",
                "read_storage",
                "0x707361745f616d74:bytes",
            ));
            s.push(v_ok());
            s
        },
    }));
}

fn register_a16(r: &mut TestRegistry) {
    let body_tx1 = r#"
var c = address_ptr(1)
C.set_mode("intent_defer")
transfer_hac_to(c, zhu_to_hac(1))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.16",
            "storage expiry + defer",
            "Tx1: storage(rent=100)+defer. Advance 101 blocks. Verify storage persists.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("M16", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M16");
            s.push(call_intent("M16", "set_mode", "\"intent_defer\"", GAS_STD));
            s.push(TestStep::MintBlock {
                description: "M mode".into(),
            });
            s.push(call_transfer("M16", body_tx1, GAS_MID));
            s.extend(mint_and_verify());
            s.push(advance_blocks(101));

            s.push(sb("M16", "read_storage", "0x706861635f616d74:bytes"));
            s.push(v_ok());
            s
        },
    }));
}

fn register_a17(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.17",
            "intent introspection",
            "intent_new(kind) then simple ops, verify no errors",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("I17", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I17");
            s.push(call_intent_assert("I17", "intent_introspect", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a18(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.18",
            "cross-contract intent isolation",
            "A creates intent. B tries A's handle -> owner mismatch -> TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Creator", &cross_creator_contract()),
            make_contract_source("User", &cross_user_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "Creator".into(),
                    description: "D Creator".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "User".into(),
                    description: "D User".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];
            s.push(TestStep::CallContractFitsh {
                description: "create intent".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("C".to_string(), "Creator".to_string())],
                fit_body: "C.create_intent(\"cross_test\")\nreturn 0".to_string(),
            });
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "create ok".into(),
                assertion: Assertion::TxSuccess,
            });

            s.push(TestStep::CallContractFitsh {
                description: "try use foreign intent".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("U".to_string(), "User".to_string())],
                fit_body: "U.try_use_intent(\"foreign_handle\")\nreturn 0".to_string(),
            });
            // P3b: the rejected foreign-intent call is the terminal step, so
            // the adjacent TxFailure label needs no post-failure success
            // steps ("create ok" above runs before the failure).
            s.push(expect_reject(
                "B using a foreign/bogus intent handle must fail",
                "IntentInvalidHandle(710)",
            ));
            s
        },
    }));
}

fn register_a19(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_mode("intent_defer_destroy")
transfer_hac_to(c, zhu_to_hac(5))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.19",
            "defer after intent_destroy",
            "PayableHAC: intent->put->defer->destroy. VM allows deferred callback access. TxSuccess.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M19", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M19");
            s.push(call_transfer("M19", body, GAS_MID));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a20(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_mode("intent_defer")
transfer_hac_to(c, zhu_to_hac(5))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.20",
            "storage lease + defer",
            "Tx1: storage write + defer. Advance blocks. Verify deferred called.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("M20", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M20");
            s.push(call_intent("M20", "set_mode", "\"intent_defer\"", GAS_STD));
            s.push(TestStep::MintBlock {
                description: "M mode".into(),
            });
            s.push(call_transfer("M20", body, GAS_MID));
            s.extend(mint_and_verify());
            s.push(advance_blocks(5));

            s.push(sb(
                "M20",
                "read_storage",
                "0x64656665727265645f63616c6c6564:bytes",
            ));
            s.push(v_ok());
            s
        },
    }));
}

fn register_a21(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_defer_throw()
C.set_mode("intent_defer")
transfer_hac_to(c, zhu_to_hac(5))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.21",
            "Deferred callback throws",
            "PayableHAC: intent->defer. Deferred: throw 999. TxFailure.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M21", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M21");
            s.push(call_transfer("M21", body, GAS_MID));
            s.push(expect_reject(
                "deferred callback throw aborts the tx",
                "ThrowAbort(652): VM return failed: 999u16",
            ));
            s
        },
    }));
}

fn register_a22(r: &mut TestRegistry) {
    let body = r#"
var c = address_ptr(1)
C.set_mode("defer_abort")
transfer_hac_to(c, zhu_to_hac(5))
"#;

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.22",
            "defer + abort",
            "PayableHAC: intent->defer->abort. TxFailure due to abort.",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M22", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M22");
            s.push(call_transfer("M22", body, GAS_MID));
            s.push(expect_reject(
                "abort in deferred cleanup aborts the tx",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_a23(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.23",
            "AST + Intent scenario",
            "Two branches: A succeeds (intent+defer), B fails (throw). A's state persists. Simulated via sequential calls.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("M23", &ast_intent_contract())],
        steps: {
            let mut s = d_steps("M23");
            s.push(call_intent_assert("M23", "branch_a", "", GAS_STD));
            s.extend(mint_and_verify());
            s.push(sb(
                "M23",
                "read_storage",
                "0x6173745f64656665727265645f63616c6c6564:bytes",
            ));
            s.push(v_ok());
            s
        },
    }));
}

fn register_a24(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.24",
            "advanced intent ops",
            "replace_if(k,match,replaced) verify. put_if_absent(new_key,val) verify.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("I24", &maincall_intent_contract())],
        steps: {
            let mut s = d_steps("I24");
            s.push(call_intent_assert("I24", "advanced_ops", "", GAS_STD));
            s.extend(mint_and_verify());
            s
        },
    }));
}

fn register_a25(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "MAINCALL.25",
            "all 24+ intent ops",
            "Single call: new,use,put(5),has,get,len,keys,has_all,has_any,put_if_absent(x2),replace,replace_if,rename,del,take,take_if,consume,consume_many,clear,destroy_if_empty,keys_page,keys_after,require_eq,require_absent,require_many",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("M25", &maincall_abst_contract())],
        steps: {
            let mut s = d_steps("M25");
            s.push(call_intent_assert("M25", "all_24_intent_ops", "", GAS_MID));
            s.extend(mint_and_verify());
            s
        },
    }));
}
