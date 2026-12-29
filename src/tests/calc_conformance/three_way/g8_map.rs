use std::sync::{Mutex, MutexGuard};

use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

use super::census;
use super::harness::{self, Obs};

static G8_MAP_LOCK: Mutex<()> = Mutex::new(());

fn chain_lock() -> MutexGuard<'static, ()> {
    G8_MAP_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn a3(body: &str, input: &[u8]) -> Obs {
    harness::assert3(body, input, None)
}

fn expect_be(obs: &Obs, n: u128, what: &str) {
    match obs {
        Obs::Ok(b) => {
            let v = b.iter().fold(0u128, |acc, x| (acc << 8) | *x as u128);
            assert_eq!(v, n, "{what}: obs = Ok(0x{})", hex::encode(b));
        }
        other => panic!("{what}: expect Ok(BE {n}), got {}", other.repr()),
    }
}

fn expect_bytes(obs: &Obs, bytes: &[u8], what: &str) {
    assert_eq!(obs, &Obs::Ok(bytes.to_vec()), "{what}");
}

fn b_must_reject(body: &str, frag: &str) {
    let tokens = vm::lang::Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let cap = rv64::SpaceCap::new(0);
    match vm::fitshc::compile_rv64im_body_kernel(
        "tw_kernel",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta::default(),
        &cap,
        &mainnet::params::address_policy(),
    ) {
        Ok(_) => panic!("rv64 must reject map body:\n{body}"),
        Err(e) => {
            let es = e.to_string();
            assert!(
                es.contains(frag),
                "reject must name {frag:?}: {es:?} (body:\n{body})"
            );
        }
    }
}

fn assert3_trap_consensus(body: &str, input: &[u8], code: u32) {
    harness::assert3(body, input, None);
    let a = harness::fitsh_hvm_obs(body, "run", input);
    assert_eq!(
        a,
        Obs::Trap(code),
        "A consensus trap code drifted (expect {code}) for body:\n{body}"
    );
}

#[test]
fn g8_map_create_and_length() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3("var m = new_map()\nreturn length(m) as bytes", &input),
        0,
        "new_map().length",
    );
    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nreturn length(m) as bytes",
            &input,
        ),
        1,
        "map{1}.length",
    );
    expect_be(
        &a3(
            "var m = map{1u64 : 2u64, 3u64 : 4u64, 5u64 : 6u64}\nreturn length(m) as bytes",
            &input,
        ),
        3,
        "map{3}.length",
    );
    expect_be(
        &a3("var m = map{}\nreturn length(m) as bytes", &input),
        0,
        "map{}.length",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.create");
    census::record_case("op:CU64:ImcRemap", "g8.map.create");
}

#[test]
fn g8_map_insert_itemget_haskey_overwrite() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 7u64, 40u64)\nreturn (m[7u64] as u64) as bytes",
            &input,
        ),
        40,
        "insert+itemget",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 7u64, 40u64)\nreturn (has_key(m, 7u64) as u64) as bytes",
            &input,
        ),
        1,
        "has_key true",
    );
    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 7u64, 40u64)\nreturn (has_key(m, 8u64) as u64) as bytes",
            &input,
        ),
        0,
        "has_key false",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\ninsert(m, 1u64, 9u64)\nreturn ((m[1u64] as u64) * 10u64 + length(m)) as bytes",
            &input,
        ),
        91,
        "insert overwrite",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 0u64, 5u64)\nreturn (m[0u64] as u64) as bytes",
            &input,
        ),
        5,
        "zero key",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64, 2u64 : 3u64}\nitem_set(m, 2u64, 9u64)\nreturn ((m[2u64] as u64) * 10u64 + length(m)) as bytes",
            &input,
        ),
        92,
        "item_set overwrite",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nm[1u64] = 9u64\nreturn (m[1u64] as u64) as bytes",
            &input,
        ),
        9,
        "index-assign overwrite",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.insert");
    census::record_case("op:CU64:ImcRemap", "g8.map.insert");
    census::record_case("op:MUL:ImcRemap", "g8.map.insert");
    census::record_case("op:ADD:ImcRemap", "g8.map.insert");
}

#[test]
fn g8_map_keys_values_byte_lex_order() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 3u64, 30u64)\ninsert(m, 1u64, 10u64)\ninsert(m, 2u64, 20u64)\nvar ks = keys(m)\nreturn ((ks[0] as u64) * 100u64 + (ks[2] as u64)) as bytes",
            &input,
        ),
        103,
        "keys sorted",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 3u64, 30u64)\ninsert(m, 1u64, 10u64)\ninsert(m, 2u64, 20u64)\nvar vs = values(m)\nreturn ((vs[0] as u64) * 100u64 + (vs[1] as u64)) as bytes",
            &input,
        ),
        1020,
        "values follow key order",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 256u64, 3u64)\ninsert(m, 1u64, 2u64)\ninsert(m, 0u64, 1u64)\nvar ks = keys(m)\nreturn ((ks[0] as u64) * 10000u64 + (ks[1] as u64) * 100u64 + (ks[2] as u64)) as bytes",
            &input,
        ),
        356,
        "prefix-shorter-first",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 65536u64, 3u64)\ninsert(m, 256u64, 2u64)\ninsert(m, 1u64, 1u64)\nvar vs = values(m)\nreturn ((vs[0] as u64) * 100u64 + (vs[2] as u64)) as bytes",
            &input,
        ),
        103,
        "values prefix order",
    );

    expect_be(
        &a3(
            "var m = new_map()\nvar ks = keys(m)\nreturn length(ks) as bytes",
            &input,
        ),
        0,
        "empty keys",
    );
    expect_be(
        &a3(
            "var m = new_map()\nvar vs = values(m)\nreturn length(vs) as bytes",
            &input,
        ),
        0,
        "empty values",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nvar ks = keys(m)\ninsert(m, 3u64, 4u64)\nreturn length(ks) as bytes",
            &input,
        ),
        1,
        "snapshot isolated",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nvar ks = keys(m)\nreturn (has_key(ks, 0u64) as u64) as bytes",
            &input,
        ),
        1,
        "has_key on snapshot (in range)",
    );
    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nvar ks = keys(m)\nreturn (has_key(ks, 1u64) as u64) as bytes",
            &input,
        ),
        0,
        "has_key on snapshot (oob)",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.keys-values");
    census::record_case("op:CU64:ImcRemap", "g8.map.keys-values");
    census::record_case("op:MUL:ImcRemap", "g8.map.keys-values");
    census::record_case("op:ADD:ImcRemap", "g8.map.keys-values");
}

#[test]
fn g8_map_remove_merge() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64, 3u64 : 4u64}\nremove(m, 1u64)\nreturn length(m) as bytes",
            &input,
        ),
        1,
        "remove length",
    );
    expect_be(
        &a3(
            "var m = map{1u64 : 2u64, 3u64 : 4u64}\nremove(m, 1u64)\nreturn (has_key(m, 1u64) as u64) as bytes",
            &input,
        ),
        0,
        "remove has_key",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 10u64, 2u64 : 20u64}\nremove(m, 1u64)\ninsert(m, 3u64, 30u64)\nreturn ((m[2u64] as u64) * 100u64 + (m[3u64] as u64)) as bytes",
            &input,
        ),
        2030,
        "remove+reinsert",
    );

    expect_be(
        &a3(
            "var a = map{1u64 : 2u64}\nvar b = map{3u64 : 4u64}\nmerge(a, b)\nreturn ((a[1u64] as u64) * 10u64 + (a[3u64] as u64)) as bytes",
            &input,
        ),
        24,
        "merge values",
    );
    expect_be(
        &a3(
            "var a = map{1u64 : 2u64}\nvar b = map{3u64 : 4u64}\nmerge(a, b)\nreturn length(b) as bytes",
            &input,
        ),
        1,
        "merge src intact",
    );

    expect_be(
        &a3(
            "var a = map{1u64 : 2u64}\nvar b = new_map()\nmerge(a, b)\nreturn ((length(a) as u64) * 10u64 + (a[1u64] as u64)) as bytes",
            &input,
        ),
        12,
        "merge empty src",
    );
    expect_be(
        &a3(
            "var a = new_map()\nvar b = map{3u64 : 4u64}\nmerge(a, b)\nreturn ((length(a) as u64) * 10u64 + (a[3u64] as u64)) as bytes",
            &input,
        ),
        14,
        "merge empty dst",
    );

    expect_be(
        &a3(
            "var a = map{1u64 : 10u64, 3u64 : 30u64}\nvar b = map{2u64 : 20u64, 4u64 : 40u64}\nmerge(a, b)\nvar ks = keys(a)\nreturn ((ks[1] as u64) * 10u64 + (ks[2] as u64)) as bytes",
            &input,
        ),
        23,
        "merge interleaved order",
    );

    expect_be(
        &a3(
            "var a = map{1u64 : 2u64}\nvar b = a\nvar c = map{2u64 : 3u64}\nmerge(b, c)\nreturn (a[2u64] as u64) as bytes",
            &input,
        ),
        3,
        "merge via alias",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.remove-merge");
    census::record_case("op:CU64:ImcRemap", "g8.map.remove-merge");
    census::record_case("op:MUL:ImcRemap", "g8.map.remove-merge");
    census::record_case("op:ADD:ImcRemap", "g8.map.remove-merge");
}

#[test]
fn g8_map_alias_shares_mutation() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var a = new_map()\nvar b = a\ninsert(a, 1u64, 2u64)\nreturn (b[1u64] as u64) as bytes",
            &input,
        ),
        2,
        "alias sees insert (a side)",
    );
    expect_be(
        &a3(
            "var a = new_map()\nvar b = a\ninsert(b, 1u64, 2u64)\nreturn (a[1u64] as u64) as bytes",
            &input,
        ),
        2,
        "alias sees insert (b side)",
    );
    expect_be(
        &a3(
            "var a = map{1u64 : 2u64}\nvar b = a\nremove(b, 1u64)\nreturn length(a) as bytes",
            &input,
        ),
        0,
        "alias remove shared",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 1u64, 2u64)\nm = map{3u64 : 4u64}\nreturn ((m[3u64] as u64) * 10u64 + length(m)) as bytes",
            &input,
        ),
        41,
        "unaliased rebind",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u64}\nvar c = (byte(data, 0) as u64)\nif c == 1u64 { m = map{3u64 : 4u64} }\nreturn length(m) as bytes",
            &[1u8],
        ),
        1,
        "conditional rebind taken",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.alias");
    census::record_case("op:IRIF:ImcRemap", "g8.map.alias");
}

#[test]
fn g8_map_missing_key_fault_85() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    assert3_trap_consensus(
        "var m = map{1u64 : 2u64}\nvar r = m[9u64]\nreturn r as bytes",
        &input,
        85,
    );

    assert3_trap_consensus(
        "var m = map{1u64 : 2u64}\nremove(m, 9u64)\nreturn 0u64 as bytes",
        &input,
        85,
    );

    assert3_trap_consensus(
        "var m = map{1u64 : 2u64}\nm[9u64] = 3u64\nreturn 0u64 as bytes",
        &input,
        85,
    );

    assert3_trap_consensus(
        "var m = map{1u64 : 2u64}\nvar ks = keys(m)\nvar r = ks[9]\nreturn r as bytes",
        &input,
        85,
    );

    census::record_case("g:list-oob-85", "g8.map.missing-key-85");
}

#[test]
fn g8_map_key_type_fault_73() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    assert3_trap_consensus(
        "var m = new_map()\ninsert(m, (1u64 == 1u64), 5u64)\nreturn 0u64 as bytes",
        &input,
        73,
    );
    assert3_trap_consensus(
        "var m = map{1u64 : 2u64}\nvar r = m[(1u64 == 1u64)]\nreturn r as bytes",
        &input,
        73,
    );

    assert3_trap_consensus(
        "var m = new_map()\nvar e = buf_left(0, data)\ninsert(m, e, 5u64)\nreturn 0u64 as bytes",
        &input,
        73,
    );

    let nil_body = "var q = (byte(data, 0) as u64)\nvar n $2\nif q == 1u64 { n = 5u64 }\nvar m = new_map()\ninsert(m, n, 1u64)\nreturn 0u64 as bytes";
    expect_be(&a3(nil_body, &[1u8]), 0, "nil-key body with bound n");
    assert3_trap_consensus(nil_body, &[2u8], 73);
}

#[test]
fn g8_map_dup_key_fault_84_self_merge_80() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    assert3_trap_consensus(
        "var m = map{1u64 : 2u64, 1u64 : 3u64}\nreturn length(m) as bytes",
        &input,
        84,
    );

    assert3_trap_consensus(
        "var a = map{1u64 : 2u64}\nvar b = map{1u64 : 3u64}\nmerge(a, b)\nreturn length(a) as bytes",
        &input,
        84,
    );

    assert3_trap_consensus(
        "var m = map{1u8 : 2u64, 1u64 : 3u64}\nreturn 0u64 as bytes",
        &input,
        84,
    );

    assert3_trap_consensus(
        "var a = map{1u64 : 2u64}\nmerge(a, a)\nreturn length(a) as bytes",
        &input,
        80,
    );

    assert3_trap_consensus(
        "var a = map{1u64 : 2u64}\nvar b = a\nmerge(a, b)\nreturn length(a) as bytes",
        &input,
        80,
    );
}

#[test]
fn g8_map_capacity_fault_40() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    let body = "var m = new_map()\nvar i = 0u64\nwhile i < 129u64 { insert(m, i, i)\ni += 1 }\nreturn length(m) as bytes";
    assert3_trap_consensus(body, &input, 40);

    census::record_case("g:list-cap-40", "g8.map.capacity-40");
    census::record_case("op:IRWHILE:ImcRemap", "g8.map.capacity-40");
    census::record_case("op:PUT:ImcRemap", "g8.map.capacity-40");
}

#[test]
fn g8_map_canonical_key_semantics() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 1u64, 5u64)\ninsert(m, buf_left(1, data), 6u64)\nreturn ((m[1u64] as u64) * 10u64 + length(m)) as bytes",
            &input,
        ),
        61,
        "bytes[0x01] collides uint 1",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 1u64, 5u64)\ninsert(m, buf_left(2, data), 6u64)\nreturn ((has_key(m, 1u64) as u64) * 10u64 + length(m)) as bytes",
            &input,
        ),
        12,
        "[0x00,0x01] distinct from [0x01]",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 65536u32, 9u64)\nreturn (m[65536u64] as u64) as bytes",
            &input,
        ),
        9,
        "u32 zero-extend key",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 1u16, 9u64)\nreturn (m[1u8] as u64) as bytes",
            &input,
        ),
        9,
        "u16/u8 same slot",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, 1u128, 9u64)\nreturn (m[1u64] as u64) as bytes",
            &input,
        ),
        9,
        "u128/u64 same slot",
    );

    let big = "340282366920938463463374607431768211455u128";
    expect_be(
        &a3(
            &format!(
                "var m = new_map()\ninsert(m, {big}, 7u64)\nreturn (m[{big}] as u64) as bytes"
            ),
            &input,
        ),
        7,
        "u128 big key roundtrip",
    );

    expect_bytes(
        &a3(
            &format!(
                "var m = new_map()\ninsert(m, 1u64, {big})\nvar vs = values(m)\nreturn vs[0] as bytes"
            ),
            &input,
        ),
        &u128::MAX.to_be_bytes(),
        "u128 value via values()",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.canonical-key");
    census::record_case("op:XOP:ImcRemap", "g8.map.canonical-key");
    census::record_case("op:CU64:ImcRemap", "g8.map.canonical-key");
}

#[test]
fn g8_map_bytes_keys_and_values() {
    let _g = chain_lock();
    let input = [7u8, 9, 3, 4];

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, buf_left(2, data), 5u64)\nreturn (m[buf_left(2, data)] as u64) as bytes",
            &input,
        ),
        5,
        "bytes key roundtrip",
    );

    expect_be(
        &a3(
            "var m = new_map()\ninsert(m, buf_left(2, data), 5u64)\nreturn (has_key(m, buf_left(3, data)) as u64) as bytes",
            &input,
        ),
        0,
        "distinct prefixes",
    );

    expect_bytes(
        &a3(
            "var m = new_map()\ninsert(m, 1u64, buf_left(3, data))\nreturn m[1u64]",
            &input,
        ),
        &[7, 9, 3],
        "bytes value via itemget",
    );
    expect_bytes(
        &a3(
            "var m = new_map()\ninsert(m, 1u64, buf_left(3, data))\nvar vs = values(m)\nreturn vs[0]",
            &input,
        ),
        &[7, 9, 3],
        "bytes value via values()",
    );

    expect_bytes(
        &a3(
            "var m = new_map()\ninsert(m, buf_left(2, data), 1u64)\ninsert(m, buf_right(1, data), 2u64)\nvar ks = keys(m)\nreturn ks[0]",
            &input,
        ),
        &[4],
        "bytes key sort",
    );

    expect_be(
        &a3(
            "var m = map{1u64 : 2u8}\nvar vs = values(m)\nreturn (vs[0] as u64) as bytes",
            &input,
        ),
        2,
        "narrow value via values()",
    );

    census::record_case("op:PUT:ImcRemap", "g8.map.bytes-keys");
    census::record_case("op:XOP:ImcRemap", "g8.map.bytes-keys");
    census::record_case("op:CU64:ImcRemap", "g8.map.bytes-keys");
}

#[test]
fn g8_map_loops_over_maps() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    expect_be(
        &a3(
            "var m = new_map()\nvar i = 0u64\nwhile i < 20u64 { insert(m, i, i * 2u64)\ni += 1u64 }\nreturn ((length(m) as u64) + (m[7u64] as u64)) as bytes",
            &input,
        ),
        34,
        "loop insert + read",
    );

    expect_be(
        &a3(
            "var m = new_map()\nvar i = 0u64\nwhile i < 10u64 { insert(m, i, i)\ni += 1u64 }\nvar j = 0u64\nvar s = 0u64\nwhile j < 10u64 { s += m[j]\nj += 1u64 }\nreturn s as bytes",
            &input,
        ),
        45,
        "loop sum over map",
    );

    expect_be(
        &a3(
            "var m = new_map()\nvar i = 0u64\nwhile i < 12u64 { insert(m, i, i)\ni += 1u64 }\nvar j = 0u64\nwhile j < 5u64 { remove(m, j)\nj += 1u64 }\nreturn length(m) as bytes",
            &input,
        ),
        7,
        "loop insert/remove net",
    );

    census::record_case("op:IRWHILE:ImcRemap", "g8.map.loops");
    census::record_case("op:PUT:ImcRemap", "g8.map.loops");
    census::record_case("op:CU64:ImcRemap", "g8.map.loops");
    census::record_case("op:ADD:ImcRemap", "g8.map.loops");
}

#[test]
fn g8_map_compile_reject_faces() {
    b_must_reject("var m = new_map()\nreturn m", "RET");

    b_must_reject(
        "var m = new_map()\nvar r = ((m == m) as u64)\nreturn r as bytes",
        "EQ",
    );

    b_must_reject(
        "var m = new_map()\nvar x = insert(m, 1u64, 2u64)\nreturn 0u64 as bytes",
        "PUT",
    );

    b_must_reject(
        "var m = map{1u8 : 2u8}\ninsert(m, 2u64, 3u64)\nreturn 0u64 as bytes",
        "does not support an insertion",
    );

    b_must_reject(
        "var a = map{1u8 : 2u8}\nvar b = map{2u64 : 3u64}\nmerge(a, b)\nreturn 0u64 as bytes",
        "MERGE",
    );

    b_must_reject(
        "var m = map{1u64 : 2u64}\nm[1u64] += 5u64\nreturn 0u64 as bytes",
        "ITEMSET",
    );

    b_must_reject(
        "var m = new_map()\ninsert(m, 1u64, [2u64])\nreturn 0u64 as bytes",
        "does not support an insertion",
    );

    b_must_reject(
        "var q = (byte(data, 0) as u64)\nvar n $2\nif q == 1u64 { n = 5u64 }\nvar m = new_map()\ninsert(m, 1u64, n)\nreturn 0u64 as bytes",
        "does not support an insertion",
    );

    b_must_reject(
        "var m = map{1u64 : 2u64}\nvar n = m\nm = map{3u64 : 4u64}\nreturn 0u64 as bytes",
        "PUT",
    );

    b_must_reject(
        "var m = map{1u64 : 2u64}\nvar c = (byte(data, 0) as u64)\nif c == 1u64 { m = map{3u64 : 4u8} }\nreturn 0u64 as bytes",
        "PUT",
    );

    b_must_reject(
        "var m = map{1u64 : 2u64}\nvar c = (byte(data, 0) as u64)\nif c == 1u64 { var n = m }\nreturn 0u64 as bytes",
        "PUT",
    );

    census::record_case("rx:nil-value", "g8.map.compile-reject");
}

#[test]
fn g8_map_nonscalar_value_fault_76_a_face() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    let a = harness::fitsh_hvm_obs(
        "var m = new_map()\ninsert(m, 1u64, [2u64])\nreturn 0u64 as bytes",
        "run",
        &input,
    );
    assert_eq!(
        a,
        Obs::Trap(76),
        "A list-value insert must fault 76: {}",
        a.repr()
    );

    let a2 = harness::fitsh_hvm_obs(
        "var q = (byte(data, 0) as u64)\nvar n $2\nif q == 1u64 { n = 5u64 }\nvar m = new_map()\ninsert(m, 1u64, n)\nreturn 0u64 as bytes",
        "run",
        &[2u8],
    );
    expect_be(&a2, 0, "A accepts may-nil map value insert");
}

#[test]
fn g8_map_mode_triple_sweep() {
    let _g = chain_lock();
    let input = [1u8, 2, 3, 4];

    const BODY_A: &str = "var m = map{1u64 : 2u64}\ninsert(m, 3u64, 4u64)\nreturn ((m[1u64] as u64) * 10u64 + (m[3u64] as u64) + length(m)) as bytes";

    const BODY_B: &str = "var m = new_map()\nvar i = 0u64\nwhile i < 3u64 { insert(m, i, i * 2u64)\ni += 1u64 }\nvar k = buf_left(1, data)\nif (has_key(m, 2u64) as u64) == 1u64 { k = buf_right(1, data) }\nreturn ((m[2u64] as u64) * 10u64 + (byte(k, 0) as u64)) as bytes";

    let modes = [
        ("Im", Rv64Mode::Im),
        ("Imc", Rv64Mode::Imc),
        ("ImcRemap", Rv64Mode::ImcRemap),
    ];
    for (name, mode) in modes {
        let meta = Rv64imBodyMeta {
            mode,
            input_max: 4800,
            output_max: 1280,
            ..Rv64imBodyMeta::default()
        };

        expect_be(
            &harness::assert3_full(BODY_A, &input, None, &meta, harness::DEFAULT_RUST_OBS),
            26,
            &format!("BODY_A mode {name}"),
        );

        expect_be(
            &harness::assert3_full(BODY_B, &input, None, &meta, harness::DEFAULT_RUST_OBS),
            44,
            &format!("BODY_B mode {name}"),
        );

        census::record_case(&format!("op:PUT:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:CU64:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:MUL:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:ADD:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:IRWHILE:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:IRIF:{name}"), "g8.map.mode-sweep");
        census::record_case(&format!("op:XOP:{name}"), "g8.map.mode-sweep");
    }
}
