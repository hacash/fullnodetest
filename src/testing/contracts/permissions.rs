//! Call-permission test contracts: permit / deny / transfer-sink /
//! payable generators and the call permission matrix suites.

pub fn call_test_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CallTest {
    function external ircode call_this_test() -> u64 {
        return this.internal_func()
    }
    
    function internal_func() -> u64 {
        return 42
    }
    
    function external ircode call_self_test() -> u64 {
        return self.internal_func()
    }

    function external ircode test_context_address() -> address {
        return context_address()
    }

    function external ircode test_block_height() -> u64 {
        return block_height()
    }

    function external ircode recurse(n: u64) -> u64 {
        if n == 0 { return 0 }
        return this.recurse(n - 1)
    }
}
"#
    .to_string()
}

pub fn permit_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract PermitTest {
    abstract PayableHAC(from_addr: address, amount: bytes) { return 0 }
    abstract PayableSAT(from_addr: address, satoshi: u64) { return 0 }
    abstract PayableHACD(from_addr: address, dianum: u32, diamonds: bytes) { return 0 }
    // Default allow HAC transfer out
    abstract PermitHAC(to_addr: address, amount: bytes) {
        return 0
    }
    
    // Default reject SAT transfer out
    abstract PermitSAT(to_addr: address, amount: u64) {
        return 1
    }
    
    // Conditionally allow HACD transfer out
    abstract PermitHACD(to_addr: address, dianum: u32, diamonds: bytes) {
        // Only allow transfer to specific address
        if to_addr == 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9 {
            return 0
        }
        return 1
    }
    
    function external ircode check_permit() -> u64 {
        return 1
    }
}
"#
    .to_string()
}

pub fn transfer_sink_contract() -> String {
    r#"
use pragma 0.1.0

contract TransferSink {
    abstract PayableHAC(from_addr: address, hacash: bytes) { return 0 }
    abstract PayableSAT(from_addr: address, satoshi: u64) { return 0 }
    abstract PayableHACD(from_addr: address, dianum: u32, diamonds: bytes) { return 0 }
    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) { return 0 }

    abstract PermitHAC(to_addr: address, hacash: bytes) { return 0 }
    abstract PermitSAT(to_addr: address, satoshi: u64) { return 0 }
    abstract PermitHACD(to_addr: address, dianum: u32, diamonds: bytes) { return 0 }
    abstract PermitAsset(to_addr: address, serial: u64, amount: u64) { return 0 }
}
"#
    .to_string()
}

pub fn deny_permit_contract() -> String {
    r#"
use pragma 0.1.0

contract DenyPermitTest {
    abstract PayableHAC(from_addr: address, amount: bytes) { return 0 }
    abstract PayableSAT(from_addr: address, satoshi: u64) { return 0 }
    abstract PermitHAC(to_addr: address, amount: bytes) { return 1 }
    abstract PermitSAT(to_addr: address, satoshi: u64) { return 1 }
}
"#
    .to_string()
}

pub fn payable_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract PayableTest {
    // HAC payment callback
    abstract PayableHAC(from_addr: address, amount: bytes) {
        // Record payment
        var key = "pay_hac_" ++ from_addr
        var __sv_2_k = key
        var __sv_2_v = amount
        var __sv_2_old = storage_load(__sv_2_k)
        if __sv_2_old is nil {
            storage_new(__sv_2_k, __sv_2_v, 100)
        } else {
            storage_edit(__sv_2_k, __sv_2_v)
        }
        var count = storage_load("pay_hac_count")
        if count is nil { storage_new("pay_hac_count", 1 as u64, 100) }
        else { storage_edit("pay_hac_count", (count as u64) + 1) }
        return 0
    }
    
    // SAT payment callback
    abstract PayableSAT(from_addr: address, amount: u64) {
        var key = "pay_sat_" ++ from_addr
        var __sv_3_k = key
        var __sv_3_v = amount as bytes
        var __sv_3_old = storage_load(__sv_3_k)
        if __sv_3_old is nil {
            storage_new(__sv_3_k, __sv_3_v, 100)
        } else {
            storage_edit(__sv_3_k, __sv_3_v)
        }
        var count = storage_load("pay_sat_count")
        if count is nil { storage_new("pay_sat_count", 1 as u64, 100) }
        else { storage_edit("pay_sat_count", (count as u64) + 1) }
        return 0
    }
    
    function external ircode get_pay_record(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode hac_callback_count() -> u64 {
        var v = storage_load("pay_hac_count")
        if v is nil { return 0 }
        return v as u64
    }

    function external ircode sat_callback_count() -> u64 {
        var v = storage_load("pay_sat_count")
        if v is nil { return 0 }
        return v as u64
    }
}
"#
    .to_string()
}

// --- moved verbatim from contracts/call_lookup_matrix.rs

pub fn call_lookup_base_contract() -> String {
    r#"
use pragma 0.1.0

contract LookupBase {
    function upper_edit_parent() -> u64 { return 401 }
    function upper_view_parent() -> u64 { return 402 }
    function upper_pure_parent() -> u64 { return 403 }
    function super_lookup() -> u64 { return 501 }
}
"#
    .to_string()
}

pub fn call_lookup_owner_contract() -> String {
    r#"
use pragma 0.1.0

contract LookupOwner {
    inherit [
        Base: {{LookupBase}}
    ]

    // These are deliberately different from LookupHost.this_lookup().
    function this_lookup() -> u64 { return 201 }
    function self_edit_lookup() -> u64 { return 201 }
    function self_view_lookup() -> u64 { return 202 }
    function self_pure_lookup() -> u64 { return 203 }

    // `upper` must prefer its code owner's implementation before Base.
    function upper_edit_local() -> u64 { return 301 }
    function upper_view_local() -> u64 { return 302 }
    function upper_pure_local() -> u64 { return 303 }
    function super_lookup() -> u64 { return 601 }

    // The following execute through a splice from LookupHost, so `this` and
    // `self` have different anchors at runtime.
    function code_this() {
        var r = this.this_lookup()
        assert r == 101
        end
    }

    function code_self_edit() {
        var r = self.self_edit_lookup()
        assert r == 201
        end
    }

    function code_self_view() {
        var r = self:self_view_lookup()
        assert r == 202
        end
    }

    function code_self_pure() {
        var r = self::self_pure_lookup()
        assert r == 203
        end
    }

    function code_upper_edit_local() {
        var r = upper.upper_edit_local()
        assert r == 301
        end
    }

    function code_upper_edit_parent() {
        var r = upper.upper_edit_parent()
        assert r == 401
        end
    }

    function code_upper_view_local() {
        var r = upper:upper_view_local()
        assert r == 302
        end
    }

    function code_upper_view_parent() {
        var r = upper:upper_view_parent()
        assert r == 402
        end
    }

    function code_upper_pure_local() {
        var r = upper::upper_pure_local()
        assert r == 303
        end
    }

    function code_upper_pure_parent() {
        var r = upper::upper_pure_parent()
        assert r == 403
        end
    }

    function code_super() {
        var r = super.super_lookup()
        assert r == 501
        end
    }

    // Success paths entered in their exact View/Pure effect.
    function external ircode self_view_ok() -> u64 {
        return self:self_view_lookup()
    }

    function external ircode self_pure_ok() -> u64 {
        return self::self_pure_lookup()
    }

    function external ircode upper_view_ok() -> u64 {
        return upper:upper_view_local()
    }

    function external ircode upper_pure_ok() -> u64 {
        return upper::upper_pure_local()
    }

    // Edit local calls are not permitted after a View/Pure entry.
    function external ircode view_this_edit() -> u64 { return this.this_lookup() }
    function external ircode view_self_edit() -> u64 { return self.self_edit_lookup() }
    function external ircode view_upper_edit() -> u64 { return upper.upper_edit_local() }
    function external ircode view_super_edit() -> u64 { return super.super_lookup() }
    function external ircode pure_this_edit() -> u64 { return this.this_lookup() }
    function external ircode pure_self_edit() -> u64 { return self.self_edit_lookup() }
    function external ircode pure_upper_edit() -> u64 { return upper.upper_edit_local() }
    function external ircode pure_super_edit() -> u64 { return super.super_lookup() }
}
"#
    .to_string()
}

pub fn call_lookup_host_contract() -> String {
    r#"
use pragma 0.1.0

contract LookupHost {
    library [
        Owner: {{LookupOwner}}
    ]

    function this_lookup() -> u64 { return 101 }

    function external ircode run_this() { codecall Owner.code_this end }
    function external ircode run_self_edit() { codecall Owner.code_self_edit end }
    function external ircode run_self_view() { codecall Owner.code_self_view end }
    function external ircode run_self_pure() { codecall Owner.code_self_pure end }
    function external ircode run_upper_edit_local() { codecall Owner.code_upper_edit_local end }
    function external ircode run_upper_edit_parent() { codecall Owner.code_upper_edit_parent end }
    function external ircode run_upper_view_local() { codecall Owner.code_upper_view_local end }
    function external ircode run_upper_view_parent() { codecall Owner.code_upper_view_parent end }
    function external ircode run_upper_pure_local() { codecall Owner.code_upper_pure_local end }
    function external ircode run_upper_pure_parent() { codecall Owner.code_upper_pure_parent end }
    function external ircode run_super() { codecall Owner.code_super end }
}
"#
    .to_string()
}

pub fn call_lookup_orphan_contract() -> String {
    r#"
use pragma 0.1.0

contract LookupOrphan {
    function external ircode no_parent() -> u64 {
        return super.missing_parent()
    }
}
"#
    .to_string()
}

// --- moved verbatim from contracts/call_perm.rs

pub fn call_perm_callee_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CallPermCallee {

    // --- Pure computation (no state access) ---
    function external ircode pure_add(a: u64, b: u64) -> u64 {
        return a + b
    }

    function external ircode pure_identity(x: u64) -> u64 {
        return x
    }

    // --- State read ---
    function external ircode read_marker() -> u64 {
        var v = storage_load("marker")
        if v is nil {
            return 0
        }
        return 1
    }

    // --- State write ---
    function external ircode write_marker() -> u64 {
        var __sv_1_k = "marker"
        var __sv_1_v = "set"
        var __sv_1_old = storage_load(__sv_1_k)
        if __sv_1_old is nil {
            storage_new(__sv_1_k, __sv_1_v, 100)
        } else {
            storage_edit(__sv_1_k, __sv_1_v)
        }
        return 1
    }

    // --- Internal call via CALLTHIS (this.helper) ---
    function external ircode nested_this() -> u64 {
        return this.helper_val()
    }

    // --- Internal call via CALLSELF (self.helper) ---
    function external ircode nested_self() -> u64 {
        return self.helper_val()
    }

    // --- Internal helper (not public -reachable only via this/self/super) ---
    function helper_val() -> u64 {
        return 77
    }

    // --- Nested CALLTHIS that writes state (for view-mode fail test) ---
    function external ircode nested_this_write() -> u64 {
        this.do_write()
        return 1
    }

    function do_write() -> u64 {
        var __sv_2_k = "nested_w"
        var __sv_2_v = "ok"
        var __sv_2_old = storage_load(__sv_2_k)
        if __sv_2_old is nil {
            storage_new(__sv_2_k, __sv_2_v, 100)
        } else {
            storage_edit(__sv_2_k, __sv_2_v)
        }
        return 0
    }

    // --- Self-referencing CALLVIEW inside an outer-mode function ---
    function external ircode outer_calls_view() -> u64 {
        var a = this.helper_val()
        return a
    }

    // --- Callcode targets (must end with `end`, no return value) ---
    function cc_pure_op() -> u64 {
        var x = 1 + 2
        return 0
    }

    function cc_write_marker() -> u64 {
        var __sv_3_k = "cc_done"
        var __sv_3_v = "yes"
        var __sv_3_old = storage_load(__sv_3_k)
        if __sv_3_old is nil {
            storage_new(__sv_3_k, __sv_3_v, 100)
        } else {
            storage_edit(__sv_3_k, __sv_3_v)
        }
        // While spliced into the caller's frame the write must be visible in
        // that frame: a codecall is terminal, so the caller can never observe
        // the splice after it runs — this in-splice read is the only vantage.
        var __sv_3_chk = storage_load(__sv_3_k)
        assert __sv_3_chk == __sv_3_v
        return 0
    }

    function cc_try_this() -> u64 {
        this.helper_val()
        return 0
    }

    function cc_try_self() -> u64 {
        self.helper_val()
        return 0
    }

    // --- Context introspection ---
    function external ircode get_ctx_addr() -> bytes {
        return context_address()
    }

    function external ircode get_blk_height() -> u64 {
        return block_height()
    }

    // --- Native Fold64 helpers round-trip ---
    function external ircode fold64_roundtrip(v: u64) -> u64 {
        var folded = u64_to_fold64(v)
        return fold64_to_u64(folded)
    }

    function external ircode pack_asset_size(serial: u64, amount: u64) -> u64 {
        return size(pack_asset(serial, amount)) as u64
    }
}
"#
    .to_string()
}

pub fn call_perm_usecode_host_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CallPermUsecodeHost {
    library [
        Callee: {{Callee}}
    ]

    function external ircode usecode_pure_op() {
        codecall Callee.cc_pure_op
    }

    function external ircode usecode_write_marker() {
        codecall Callee.cc_write_marker
    }

    function external ircode view_then_usecode() {
        var r = Callee:read_marker()
        codecall Callee.cc_pure_op
    }

    function external ircode pure_then_usecode() {
        var r = Callee::pure_add(1 as u64, 2 as u64)
        codecall Callee.cc_pure_op
    }

    function external ircode all_call_types() {
        var w = Callee.write_marker()
        var r = Callee:read_marker()
        var p = Callee::pure_add(1 as u64, 2 as u64)
        codecall Callee.cc_pure_op
    }

    // A spliced write lands in the caller's storage context ("this" stays the
    // executing contract), so the codecall write is observed here, not on Callee.
    function external ircode read_ctx_marker() -> u64 {
        var v = storage_load("marker")
        if v is nil {
            return 0
        }
        return 1
    }

}
"#
    .to_string()
}

pub fn call_perm_super_base_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CallPermSuperBase {
    function external ircode base_value() -> u64 {
        return 1000
    }

    function external ircode overridable() -> u64 {
        return 1
    }
}
"#
    .to_string()
}

pub fn call_perm_super_child_contract(base_addr: &str) -> String {
    format!(
        r#"
pragma fitsh 1.0.0

contract CallPermSuperChild {{
    inherit [
        Base: {}
    ]

    function external ircode call_super_value() -> u64 {{
        return super.base_value()
    }}

    function external ircode overridable() -> u64 {{
        return 2
    }}

    function external ircode call_super_override() -> u64 {{
        return super.overridable()
    }}
}}
"#,
        base_addr
    )
}

// --- moved verbatim from contracts/call_permission_matrix.rs

pub fn call_matrix_a_contract() -> String {
    r#"
use pragma 0.1.0

contract CallMatrixA {
    library [
        B: {{CallMatrixB}}
    ]

    function external ircode entry_call() -> u64 {
        return B.relay_call()
    }

    function external ircode entry_view() -> u64 {
        return B:relay_view()
    }

    function external ircode entry_pure() -> u64 {
        return B::relay_pure()
    }

    function external ircode entry_view_pure() -> u64 {
        return B:relay_view_pure()
    }

    function external ircode entry_pure_view() -> u64 {
        return B::relay_pure_view()
    }

    function external ircode entry_view_write() -> u64 {
        return B:relay_view_write()
    }

    function external ircode entry_pure_write() -> u64 {
        return B::relay_pure_write()
    }

    function external ircode entry_code() {
        codecall B.relay_code
        end
    }

    function external ircode entry_code_nested() {
        codecall B.relay_code_call
        end
    }

    function external ircode entry_code_this() {
        codecall B.relay_code_this
        end
    }

    function external ircode entry_call_fail() -> u64 {
        return B.relay_call_fail()
    }

    function external ircode mark_a() -> u64 {
        var k = "a_marker"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        return 1
    }

    function matrix_helper() -> u64 { return 9 }

    function external ircode read_a() -> u64 {
        var v = storage_load("a_marker")
        if v is nil { return 0 }
        return 1
    }

    // Spliced (codecall) writes land in the caller's storage context, so the
    // markers written by B's relay_code* functions are observed here.
    function external ircode read_code(k: bytes) -> u64 {
        var v = storage_load(k)
        if v is nil { return 0 }
        return 1
    }
}
"#
    .to_string()
}

pub fn call_matrix_b_contract() -> String {
    r#"
use pragma 0.1.0

contract CallMatrixB {
    library [
        C: {{CallMatrixC}}
    ]

    function external ircode relay_call() -> u64 {
        return C.write_c()
    }

    function external ircode relay_view() -> u64 {
        return C:read_c()
    }

    function external ircode relay_pure() -> u64 {
        return C::pure_c()
    }

    function external ircode relay_view_pure() -> u64 {
        return C::pure_c()
    }

    function external ircode relay_pure_view() -> u64 {
        return C:read_c()
    }

    function external ircode relay_view_write() -> u64 {
        return C:write_c()
    }

    function external ircode relay_pure_write() -> u64 {
        return C::write_c()
    }

    function relay_code() -> u64 {
        var k = "code9"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        return 42
    }

    function relay_code_call() {
        var k = "code10"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        var r = C.pure_c()
        end
    }

    function relay_code_this() {
        var k = "code11"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        var r = this.matrix_helper()
        end
    }

    // Required for deployment-time call-target validation. In splice mode the
    // `this` binding remains the caller's state contract (A), which supplies
    // the same selector for the runtime permission test.
    function matrix_helper() -> u64 { return 8 }

    function external ircode relay_call_fail() -> u64 {
        return C.write_c_then_fail()
    }

}
"#
    .to_string()
}

pub fn call_matrix_c_contract() -> String {
    r#"
use pragma 0.1.0

contract CallMatrixC {

    function external ircode pure_c() -> u64 {
        return 40 + 2
    }

    function external ircode read_c() -> u64 {
        var v = storage_load("c_marker")
        if v is nil { return 0 }
        return 1
    }

    function external ircode write_c() -> u64 {
        var k = "c_marker"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        return 1
    }

    function external ircode write_c_then_fail() -> u64 {
        var k = "c_marker"
        var old = storage_load(k)
        if old is nil { storage_new(k, "set", 100) }
        else { storage_edit(k, "set") }
        assert 1 == 2
        return 1
    }

}
"#
    .to_string()
}

pub fn call_matrix_d_contract() -> String {
    r#"
use pragma 0.1.0

contract CallMatrixD {
    library [
        A: {{CallMatrixA}}
    ]

    function external ircode callback_call() -> u64 {
        return A.mark_a()
    }

    function external ircode callback_view_write() -> u64 {
        return A.mark_a()
    }
}
"#
    .to_string()
}

// --- moved verbatim from contracts/perm_edges.rs

pub fn perm_intent_gates_contract() -> String {
    include_str!("perm_intent_gates.fitsh").to_string()
}

pub fn perm_intent_owner_contract() -> String {
    include_str!("perm_intent_owner.fitsh").to_string()
}

pub fn perm_intent_foreign_contract() -> String {
    include_str!("perm_intent_foreign.fitsh").to_string()
}

pub fn perm_defer_gates_contract() -> String {
    include_str!("perm_defer_gates.fitsh").to_string()
}

pub fn perm_defer_construct_contract() -> String {
    include_str!("perm_defer_construct.fitsh").to_string()
}

pub fn perm_call_edges_contract() -> String {
    include_str!("perm_call_edges.fitsh").to_string()
}

//
#[cfg(test)]
pub fn perm_call_sixteen_contract() -> String {
    include_str!("perm_call_sixteen.fitsh").to_string()
}

pub fn perm_splice_lib_contract() -> String {
    include_str!("perm_splice_lib.fitsh").to_string()
}

pub fn perm_splice_host_contract() -> String {
    include_str!("perm_splice_host.fitsh").to_string()
}

pub fn perm_upper_grand_contract() -> String {
    include_str!("perm_upper_grand.fitsh").to_string()
}

pub fn perm_upper_parent_contract() -> String {
    include_str!("perm_upper_parent.fitsh").to_string()
}

pub fn perm_upper_child_contract() -> String {
    include_str!("perm_upper_child.fitsh").to_string()
}

pub fn perm_transfer_witness_contract() -> String {
    include_str!("perm_transfer_witness.fitsh").to_string()
}

pub fn perm_update_gate_contract() -> String {
    include_str!("perm_update_gates.fitsh").to_string()
}

pub fn perm_update_spare_contract() -> String {
    include_str!("perm_update_spare.fitsh").to_string()
}

pub fn perm_update_locked_contract() -> String {
    include_str!("perm_update_locked.fitsh").to_string()
}

pub fn perm_effect_matrix_contract() -> String {
    include_str!("perm_effect_matrix.fitsh").to_string()
}

pub fn perm_literal_overflow_contract() -> String {
    include_str!("perm_literal_overflow.fitsh").to_string()
}

pub fn perm_defer_badarg_contract() -> String {
    include_str!("perm_defer_badarg.fitsh").to_string()
}

pub fn perm_defer_deep_a_contract() -> String {
    include_str!("perm_defer_deep_a.fitsh").to_string()
}

pub fn perm_defer_peer_b_contract() -> String {
    include_str!("perm_defer_peer_b.fitsh").to_string()
}

pub fn perm_hook_balance_contract() -> String {
    include_str!("perm_hook_balance.fitsh").to_string()
}

pub fn perm_intent_cross_contract() -> String {
    include_str!("perm_intent_cross.fitsh").to_string()
}

pub fn perm_intent_peer_contract() -> String {
    include_str!("perm_intent_peer.fitsh").to_string()
}

pub fn perm_intent_ctor_contract() -> String {
    include_str!("perm_intent_ctor.fitsh").to_string()
}

pub fn perm_intent_upd_contract() -> String {
    include_str!("perm_intent_upd.fitsh").to_string()
}

pub fn perm_dia_pair_contract() -> String {
    include_str!("perm_dia_pair.fitsh").to_string()
}

pub fn perm_out_probe_contract() -> String {
    include_str!("perm_out_probe.fitsh").to_string()
}

pub fn perm_bare_probe_contract() -> String {
    include_str!("perm_bare_probe.fitsh").to_string()
}

pub fn perm_no_permit_probe_contract() -> String {
    include_str!("perm_no_permit_probe.fitsh").to_string()
}

// --- moved verbatim from contracts/multisig_wallet.rs

pub fn multisig_wallet_contract() -> String {
    include_str!("multisig_wallet.fitsh").to_string()
}

// --- moved verbatim from contracts/timelock.rs

pub fn timelock_contract() -> String {
    include_str!("timelock.fitsh").to_string()
}

// --- moved verbatim from contracts/token_lockup.rs

pub fn token_lockup_contract() -> String {
    include_str!("token_lockup.fitsh").to_string()
}
