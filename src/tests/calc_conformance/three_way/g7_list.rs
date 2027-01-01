use std::sync::{Mutex, MutexGuard, OnceLock};

use super::census;
use super::harness::{self, Obs};
use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::ir::rv64::Rv64Mode;
use vm::lang::Tokenizer;

static G7_LIST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn g7_lock() -> MutexGuard<'static, ()> {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        G7_LIST_LOCK.get_or_init(|| Mutex::new(()));
    });
    G7_LIST_LOCK.get().unwrap().lock().unwrap()
}

fn mode_name(m: Rv64Mode) -> &'static str {
    match m {
        Rv64Mode::Im => "Im",
        Rv64Mode::Imc => "Imc",
        Rv64Mode::ImcRemap => "ImcRemap",
    }
}

fn meta_mode(m: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode: m,
        ..Default::default()
    }
}

fn align_trap(body: &str, input: &[u8], code: u32, detail: &str) {
    harness::assert3(body, input, None);
    let a = harness::fitsh_hvm_obs(body, "run", input);
    assert_eq!(a, Obs::Trap(code), "{detail}: A drifted to {}", a.repr());
}

fn try_compile(body: &str) -> Result<Vec<u8>, String> {
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let cap = rv64::SpaceCap::new(0);
    compile_rv64im_body_kernel(
        "tw_kernel",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta::default(),
        &cap,
        &mainnet::params::address_policy(),
    )
    .map_err(|e| e.to_string())
}

const CREATE_BODY: &str = "var l = [1u64, 2u64, 3u64]\nvar i = (byte(data, 0) as u64) % 3u64\nvar r = l[i] + (length(l) as u64)\nreturn (r as u64) as bytes";

#[test]
fn g7_list_create_literal_three_modes() {
    let _g = g7_lock();
    for m in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let out = harness::assert3_full(
            CREATE_BODY,
            &[0u8],
            None,
            &meta_mode(m),
            harness::DEFAULT_RUST_OBS,
        );
        assert_eq!(
            out,
            Obs::Ok(4u64.to_be_bytes().to_vec()),
            "mode {m:?} drifted"
        );
        census::record_case(&format!("op:IRLISTR:{}", mode_name(m)), "g7.create.modes");
        let update = "var l = [1u64, 2u64]\nl[0] += 3u64\nreturn l[0] as bytes";
        let out = harness::assert3_full(
            update,
            &[0u8],
            None,
            &meta_mode(m),
            harness::DEFAULT_RUST_OBS,
        );
        assert_eq!(out, Obs::Ok(4u64.to_be_bytes().to_vec()), "mode {m:?}");
        census::record_case(&format!("op:IRLIST:{}", mode_name(m)), "g7.update.modes");
    }
    census::record_case("s:list-rodata", "g7.create.modes");
}

#[test]
fn g7_list_append_growable_frame_shadow() {
    let _g = g7_lock();
    let body = "var l = []\nvar i = 0u64\nwhile i < 5u64 {\nappend(l, i * 11u64)\ni += 1u64\n}\nvar r = (length(l) as u64) * 100u64 + l[0] + l[4]\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(544u64.to_be_bytes().to_vec()));
    census::record_case("s:list-frame-block", "g7.append.frame");
    census::record_case("s:len-shadow", "g7.append.frame");
}

#[test]
fn g7_list_clear_length_reshadow() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64]\nclear(l)\nvar l0 = (length(l) as u64)\nappend(l, 9u64)\nappend(l, 8u64)\nvar r = l0 * 10u64 + (length(l) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(2u64.to_be_bytes().to_vec()));
    census::record_case("s:len-shadow", "g7.clear");
    census::record_case("s:list-frame-block", "g7.clear");
}

#[test]
fn g7_list_append_binds_alias() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64]\nvar m = append(l, 3u64)\nappend(m, 4u64)\nvar r = (length(l) as u64) * 10u64 + (length(m) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(44u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_item_set_assignment_and_call_form() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64]\nl[1] = 9u64\nitem_set(l, 2u64, 7u64)\nvar r = (l[0] * 10u64 + l[1]) * 10u64 + l[2]\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(197u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_has_key_folds_bool() {
    let _g = g7_lock();
    let body = "var w = [4u64, 5u64]\nappend(w, 6u64)\nvar r = (has_key(w, 1u64) as u64) * 10u64 + (has_key(w, 9u64) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(10u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_oob_fault_85() {
    let _g = g7_lock();
    let read = "var l = [1u64, 2u64]\nvar i = (byte(data, 0) as u64) + 2u64\nvar r = l[i]\nreturn (r as u64) as bytes";
    align_trap(read, &[0u8], 85, "var-index oob read must trap 85");
    census::record_case("g:list-oob-85", "g7.oob.read");

    let remove = "var l = [1u64, 2u64]\nremove(l, 2u64)\nreturn 0u64 as bytes";
    align_trap(remove, &[0u8], 85, "remove idx >= len must trap 85");
    census::record_case("g:list-oob-85", "g7.oob.remove");
}

#[test]
fn g7_list_idx_ge_2p32_fault_72() {
    let _g = g7_lock();
    let get = "var l = [1u64, 2u64]\nvar i = (byte(data, 0) as u64) * 4294967296u64\nvar r = l[i]\nreturn (r as u64) as bytes";
    align_trap(get, &[1u8], 72, "idx >= 2^32 must trap 72");
    census::record_case("g:list-idx-72", "g7.idx72.itemget");

    let haskey =
        "var w = [4u64, 5u64]\nvar r = (has_key(w, 4294967296u64) as u64)\nreturn r as bytes";
    align_trap(haskey, &[0u8], 72, "has_key idx >= 2^32 must trap 72");
    census::record_case("g:list-idx-72", "g7.idx72.haskey");
}

#[test]
fn g7_list_remove_insert_idx_ge_2p32_fault_72() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64]\nvar i = 4294967296u64 + ((byte(data, 0) as u64) % 2u64)\nremove(l, i)\ninsert(l, i, 9u64)\nreturn (l[0] + l[1]) as bytes";
    align_trap(body, &[0u8], 72, "remove/insert idx >= 2^32 must trap 72");
    census::record_case("g:pair-idx-72", "g7.pairidx72.remove-insert");
}

#[test]
fn g7_list_cap_128_fault_40() {
    let _g = g7_lock();
    let over = "var l = []\nvar i = 0u64\nwhile i < 128u64 {\nappend(l, i)\ni += 1u64\n}\nappend(l, 5u64)\nreturn 0u64 as bytes";
    align_trap(over, &[0u8], 40, "129th append must trap 40");
    census::record_case("g:list-cap-40", "g7.cap.append129");

    let exact = "var l = []\nvar i = 0u64\nwhile i < 128u64 {\nappend(l, i)\ni += 1u64\n}\nreturn (length(l) as u64) as bytes";
    let out = harness::assert3(exact, &[0u8], None);
    assert_eq!(out, Obs::Ok(128u64.to_be_bytes().to_vec()));
    census::record_case("g:list-cap-40", "g7.cap.exact128");
}

#[test]
fn g7_list_nested_element_fault_76() {
    let _g = g7_lock();
    let literal = "var l = [1u64, 2u64]\nvar m = [l]\nreturn 0u64 as bytes";
    align_trap(literal, &[0u8], 76, "nested literal element must trap 76");
    census::record_case("g:nil-reqvalue-76", "g7.nested.literal");

    let append = "var a = [1u64]\nvar b = [2u64]\nappend(a, b)\nreturn 0u64 as bytes";
    align_trap(append, &[0u8], 76, "append(list) must trap 76");
    census::record_case("g:nil-reqvalue-76", "g7.nested.append");

    let itemset = "var a = [1u64]\nvar b = [2u64]\na[0] = b\nreturn 0u64 as bytes";
    align_trap(itemset, &[0u8], 76, "item_set(list) must trap 76");
    census::record_case("g:nil-reqvalue-76", "g7.nested.itemset");
}

#[test]
fn g7_list_take_first_last() {
    let _g = g7_lock();
    let body = "var l = [10u64, 20u64, 30u64]\nvar a = (take_first(l) as u64)\nvar b = (take_last(l) as u64)\nvar r = a * 100u64 + b\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(1030u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_take_alias_visibility() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64]\nvar m = l\nvar a = (take_first(m) as u64)\nvar r = (length(l) as u64) * 10u64 + l[0]\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(22u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_take_empty_fault_81() {
    let _g = g7_lock();
    let first = "var l = []\nvar a = (take_first(l) as u64)\nreturn (a as u64) as bytes";
    align_trap(first, &[0u8], 81, "take_first on empty must trap 81");

    let last = "var l = []\nvar a = (take_last(l) as u64)\nreturn (a as u64) as bytes";
    align_trap(last, &[0u8], 81, "take_last on empty must trap 81");
}

#[test]
fn g7_list_take_through_clone_isolated() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64]\nvar m = clone(l)\nvar a = (take_first(m) as u64)\nvar r = (length(l) as u64) * 10u64 + (length(m) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(21u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_insert_middle_shift() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64]\ninsert(l, 1u64, 99u64)\nvar r = ((l[0] * 1000u64 + l[1]) * 1000u64 + l[2]) * 10u64 + (length(l) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(10990024u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_insert_at_end_and_empty() {
    let _g = g7_lock();
    let end = "var l = [1u64, 2u64]\ninsert(l, 2u64, 9u64)\nvar r = (length(l) as u64) * 10u64 + l[2]\nreturn (r as u64) as bytes";
    let out = harness::assert3(end, &[0u8], None);
    assert_eq!(out, Obs::Ok(39u64.to_be_bytes().to_vec()));

    let empty = "var l = []\ninsert(l, 0u64, 5u64)\nvar r = (length(l) as u64) * 10u64 + l[0]\nreturn (r as u64) as bytes";
    let out = harness::assert3(empty, &[0u8], None);
    assert_eq!(out, Obs::Ok(15u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_insert_alias_visibility() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64]\nvar m = l\ninsert(m, 0u64, 5u64)\nvar r = (length(l) as u64) * 100u64 + l[0]\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(405u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_insert_past_len_fault_81() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64]\ninsert(l, 3u64, 9u64)\nreturn 0u64 as bytes";
    align_trap(body, &[0u8], 81, "insert idx > len must trap 81");
}

#[test]
fn g7_list_remove_middle_shift() {
    let _g = g7_lock();
    let body = "var l = [1u64, 2u64, 3u64, 4u64]\nremove(l, 1u64)\nvar r = ((l[0] * 100u64 + l[1]) * 100u64 + l[2]) * 10u64 + (length(l) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(103043u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_remove_var_index_and_alias() {
    let _g = g7_lock();
    let varidx = "var l = [1u64, 2u64, 3u64, 4u64]\nvar i = (byte(data, 0) as u64) % 4u64\nremove(l, i)\nvar r = (length(l) as u64) * 100u64 + l[0]\nreturn (r as u64) as bytes";
    let out = harness::assert3(varidx, &[0u8], None);
    assert_eq!(out, Obs::Ok(302u64.to_be_bytes().to_vec()));

    let alias = "var l = [1u64, 2u64, 3u64]\nvar m = l\nremove(m, 0u64)\nvar r = (length(l) as u64) * 100u64 + l[0]\nreturn (r as u64) as bytes";
    let out = harness::assert3(alias, &[0u8], None);
    assert_eq!(out, Obs::Ok(202u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_remove_to_empty_then_take_81() {
    let _g = g7_lock();
    let body = "var l = [4u64]\nremove(l, 0u64)\nvar a = (take_first(l) as u64)\nreturn (a as u64) as bytes";
    align_trap(body, &[0u8], 81, "take after remove-to-empty must trap 81");
}

#[test]
fn g7_list_merge_basic() {
    let _g = g7_lock();
    let body = "var a = [1u64, 2u64]\nvar b = [3u64, 4u64]\nmerge(a, b)\nvar r = ((length(a) as u64) * 100u64 + a[2]) * 100u64 + a[3]\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(40304u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_merge_source_alias_unaffected() {
    let _g = g7_lock();
    let body = "var a = [1u64]\nvar b = [2u64]\nvar c = b\nmerge(a, b)\nvar r = (length(a) as u64) * 10u64 + (length(c) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(body, &[0u8], None);
    assert_eq!(out, Obs::Ok(21u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_merge_same_rc_fault_80() {
    let _g = g7_lock();
    let direct = "var a = [1u64, 2u64]\nmerge(a, a)\nreturn 0u64 as bytes";
    align_trap(direct, &[0u8], 80, "merge(a, a) must trap 80");

    let aliased = "var a = [1u64]\nvar b = a\nmerge(a, b)\nreturn 0u64 as bytes";
    align_trap(aliased, &[0u8], 80, "merge of aliased same Rc must trap 80");
}

#[test]
fn g7_list_merge_cap_40_and_exact_128() {
    let _g = g7_lock();
    let over = "var a = []\nvar i = 0u64\nwhile i < 100u64 {\nappend(a, i)\ni += 1u64\n}\nvar b = []\nvar j = 0u64\nwhile j < 29u64 {\nappend(b, j)\nj += 1u64\n}\nmerge(a, b)\nreturn 0u64 as bytes";
    align_trap(over, &[0u8], 40, "merge past cap must trap 40");
    census::record_case("g:list-cap-40", "g7.merge.over128");

    let exact = "var a = []\nvar i = 0u64\nwhile i < 100u64 {\nappend(a, i)\ni += 1u64\n}\nvar b = []\nvar j = 0u64\nwhile j < 28u64 {\nappend(b, j)\nj += 1u64\n}\nmerge(a, b)\nreturn (length(a) as u64) as bytes";
    let out = harness::assert3(exact, &[0u8], None);
    assert_eq!(out, Obs::Ok(128u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_merge_into_empty_adopts_width() {
    let _g = g7_lock();
    let adopt = "var a = []\nvar b = [1u8, 2u8]\nmerge(a, b)\nvar r = (a[0] as u64) * 10u64 + (a[1] as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(adopt, &[0u8], None);
    assert_eq!(out, Obs::Ok(12u64.to_be_bytes().to_vec()));

    let both_empty = "var a = []\nvar b = []\nmerge(a, b)\nreturn (length(a) as u64) as bytes";
    let out = harness::assert3(both_empty, &[0u8], None);
    assert_eq!(out, Obs::Ok(0u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_keys_values_fault_83() {
    let _g = g7_lock();
    let keys = "var l = [1u64, 2u64]\nvar m = keys(l)\nreturn 0u64 as bytes";
    align_trap(keys, &[0u8], 83, "keys(list) must trap 83");

    let values = "var l = [1u64, 2u64]\nvar m = values(l)\nreturn 0u64 as bytes";
    align_trap(values, &[0u8], 83, "values(list) must trap 83");

    let empty = "var l = []\nkeys(l)\nreturn 0u64 as bytes";
    align_trap(empty, &[0u8], 83, "keys(empty list) must trap 83");
}

#[test]
fn g7_list_clone_isolation_and_rebind() {
    let _g = g7_lock();
    let iso = "var l = [1u64, 2u64]\nvar m = clone(l)\nappend(m, 3u64)\nvar r = (length(l) as u64) * 10u64 + (length(m) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(iso, &[0u8], None);
    assert_eq!(out, Obs::Ok(23u64.to_be_bytes().to_vec()));

    let rebind = "var l = [1u64, 2u64]\nvar m = l\nl = clone(l)\nappend(l, 3u64)\nvar r = (length(l) as u64) * 10u64 + (length(m) as u64)\nreturn (r as u64) as bytes";
    let out = harness::assert3(rebind, &[0u8], None);
    assert_eq!(out, Obs::Ok(32u64.to_be_bytes().to_vec()));
}

#[test]
fn g7_list_rx_compile_rejects() {
    let _g = g7_lock();
    let err = try_compile("var l = [1u64, 2u64]\nreturn l")
        .err()
        .expect("list return must be an rv64 compile reject");
    assert!(err.contains("RET"), "reject text must name RET: {err}");
    census::record_case("rx:list-literal-return", "g7.rx.return");

    let body = "var r = (data[0] as u64)\nreturn r as bytes";
    let kern = try_compile(body)
        .err()
        .expect("bytes-receiver itemget must be a kernel compile reject");
    assert!(
        kern.contains("indexing") || kern.contains("ITEMGET"),
        "kernel reject text must name the bytes-indexing face: {kern}"
    );

    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let (ir, _, _) = vm::fitshc::compile_body(
        tokens,
        vec![("data".to_string(), vm::ValueTy::Bytes)],
        &[],
        &[],
        false,
        &mainnet::params::address_policy(),
    )
    .expect("plain frontend admits data[0]");
    for m in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let err = vm::ir::rv64::lower_body_mode_arena(
            &ir,
            true,
            m,
            vm::ir::rv64::ARENA_SIZE_MAX,
            &mainnet::params::address_policy(),
        )
        .err()
        .expect("rv64 lowering must reject the bytes-receiver itemget");
        assert!(
            err.to_string().contains("ITEMGET"),
            "mode {m:?} reject text must name ITEMGET: {err}"
        );
    }
    census::record_case("rx:list-itemget-bytes-receiver", "g7.rx.bytes-receiver");
}
