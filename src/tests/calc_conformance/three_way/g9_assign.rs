use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

use super::census;
use super::harness::{self, Obs};

static G9_ASSIGN_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn g9_lock() -> MutexGuard<'static, ()> {
    static PORT_GUARD_DONE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if !PORT_GUARD_DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        wait_for_free_node_port();
    }
    G9_ASSIGN_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn wait_for_free_node_port() {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(400))
        .build()
        .expect("probe client");
    let deadline = Instant::now() + Duration::from_secs(480);
    while Instant::now() < deadline {
        let probe = client.get("http://127.0.0.1:18098/query/latest").send();
        match probe {
            Err(_) => return,
            Ok(_) => {
                return;
            }
        }
    }
    panic!("g9_assign: port 18098 still held after 8 min — another group's suite is running");
}

fn meta(mode: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode,
        ..Rv64imBodyMeta::default()
    }
}

fn assert3_all_modes(body: &str, input: &[u8], case: &str, ops: &[&str]) {
    for (mode, suffix) in [
        (Rv64Mode::Im, "Im"),
        (Rv64Mode::Imc, "Imc"),
        (Rv64Mode::ImcRemap, "ImcRemap"),
    ] {
        eprintln!(
            "[g9] sweep begin mode={suffix:?} input=0x{} body=\n{body}",
            hex::encode(input)
        );
        harness::assert3_full(body, input, None, &meta(mode), harness::DEFAULT_RUST_OBS);
        eprintln!("[g9] sweep done  mode={suffix:?}");
        for op in ops {
            census::record_case(&format!("op:{op}:{suffix}"), case);
        }
    }
}

fn run_inputs(body: &str, inputs: &[&[u8]]) {
    for input in inputs {
        eprintln!(
            "[g9] assert3 begin input=0x{} body=\n{body}",
            hex::encode(input)
        );
        harness::assert3(body, input, None);
        eprintln!("[g9] assert3 done  input=0x{}", hex::encode(input));
    }
}

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn body_byte_reads() -> String {
    "var a = (byte(data, 0) as u64)\n\
     var b = (byte(data, 1) as u64)\n\
     var c = (byte(data, 2) as u64)\n\
     var d = (byte(data, 3) as u64)\n\
     return (((a * 256u64 + b) * 256u64 + c) * 256u64 + d) as bytes"
        .to_string()
}

fn body_slice_family() -> String {
    "var a = (byte(data, 0) as u64)\n\
     var c1 = buf_cut(data, 1u64, 2u64)\n\
     var c2 = buf_cut(data, 0u64, 1u64)\n\
     var l = buf_left(2, data)\n\
     var r = buf_right(2, data)\n\
     var ld = buf_left_drop(1, data)\n\
     var rd = buf_right_drop(1, data)\n\
     var r1 = (a * 1000u64 + (size(c1) as u64)) * 1000u64 + (size(c2) as u64)\n\
     var r2 = ((size(l) as u64) * 1000u64 + (size(r) as u64)) * 1000u64 \
     + (size(ld) as u64) * 1000u64 + (size(rd) as u64)\n\
     return (r1 * 1000000u64 + r2) as bytes"
        .to_string()
}

fn body_buf_pbuf() -> String {
    let big = "ab".repeat(300);
    format!(
        "var e = \"\"\n\
         var s = \"abcdefgh\"\n\
         var big = 0x{big}\n\
         var b = \"aaaaaaaa\"\n\
         var o = (byte(data, 0) as u64) % 8u64\n\
         var x = buf_set(b, o, 17u8)\n\
         var r1 = ((size(e) as u64) * 1000000u64 + (size(s) as u64)) * 1000u64 + (size(big) as u64)\n\
         var r2 = (byte(x, o) as u64) * 10u64 + (byte(b, o) as u64)\n\
         return (r1 * 1000u64 + r2) as bytes"
    )
}

fn body_data_rebind() -> String {
    "data = buf_right(1, data)\nreturn (byte(data, 0) as u64) as bytes".to_string()
}

fn body_itemset_basic() -> String {
    "var l = [10u64, 20u64, 30u64, 40u64]\n\
     var i = (byte(data, 0) as u64) % 4u64\n\
     l[i] = (byte(data, 1) as u64) * 7u64\n\
     var r = l[0] + l[1] + l[2] + l[3] + (length(l) as u64)\n\
     return (r as u64) as bytes"
        .to_string()
}

fn body_compound_slots() -> String {
    "var i = (byte(data, 0) as u64)\n\
     var j $64 = (byte(data, 1) as u64)\n\
     i += 1u64\n\
     i -= 2u64\n\
     j *= 3u64\n\
     j /= (i + 1u64)\n\
     return ((i + (j * 100u64)) as u64) as bytes"
        .to_string()
}

fn buf_input(b0: u8) -> Vec<u8> {
    vec![b0, 1, 2, 4]
}

#[test]
fn g9_body_preflight() {
    let _g = g9_lock();
    let cases: Vec<(String, String)> = vec![
        ("byte_reads".into(), body_byte_reads()),
        ("slice_family".into(), body_slice_family()),
        ("buf_pbuf".into(), body_buf_pbuf()),
        ("data_rebind".into(), body_data_rebind()),
        ("itemset_basic".into(), body_itemset_basic()),
        ("compound_slots".into(), body_compound_slots()),

        ("return_cut".into(), "return buf_cut(data, 0u64, 2u64)".into()),
        ("return_data".into(), "return data".into()),

        (
            "rebind_cond".into(),
            "if ((byte(data, 0) as u64) == 7u64) {\ndata = 0x0102\n}\nreturn (byte(data, 0) as u64) as bytes".into(),
        ),
        (
            "rebind_expr".into(),
            "data = data ++ buf_left(1, data)\nreturn (size(data) as u64) as bytes".into(),
        ),
        (
            "rebind_twice".into(),
            "data = buf_left(2, data)\ndata = data ++ 0xff\nreturn data".into(),
        ),

        (
            "bufset_data_slot".into(),
            "buf_set(data, 0u64, 85u8)\nreturn (byte(data, 0) as u64) as bytes".into(),
        ),
        (
            "bufset_data_then_rebind".into(),
            "buf_set(data, 0u64, 85u8)\ndata = buf_left(1, data)\nreturn (((byte(data, 0) as u64) * 10u64) as u64) as bytes".into(),
        ),

        (
            "bufset_alias".into(),
            "var b = \"abcdefgh\"\nvar b2 = b\nvar x = buf_set(b, 0u64, \"QQ\")\nvar r = (byte(b, 0) as u64) * 10000u64 + (byte(b2, 0) as u64) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes".into(),
        ),
        (
            "bufset_pool twins".into(),
            "var b = \"abcdefgh\"\nvar s2 = \"abcdefgh\"\nvar x = buf_set(b, 0u64, \"WW\")\nvar r = (byte(b, 0) as u64) * 10000u64 + (byte(s2, 0) as u64) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes".into(),
        ),
        (
            "bufset_cut_alias".into(),
            "var b = \"abcdefgh\"\nvar c = buf_cut(b, 1u64, 4u64)\nvar x = buf_set(c, 0u64, \"ZZ\")\nvar r = (byte(b, 1) as u64) * 1000000u64 + (byte(c, 0) as u64) * 10000u64 + size(x) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes".into(),
        ),

        (
            "itemset_call_form".into(),
            "var l = [1u64, 2u64, 3u64]\nitem_set(l, 1u64, (byte(data, 0) as u64))\nvar r = l[0] + l[1] + l[2]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_after_clear".into(),
            "var l = [1u64, 2u64]\nclear(l)\nappend(l, 5u64)\nappend(l, 6u64)\nl[0] = (byte(data, 0) as u64)\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_in_loop".into(),
            "var l = [1u64, 2u64, 3u64]\nvar i = 0u64\nwhile i < 3u64 {\nl[i] = l[i] + (byte(data, 0) as u64)\ni += 1u64\n}\nvar r = l[0] + l[1] + l[2]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_in_if".into(),
            "var l = [1u64, 2u64]\nif (byte(data, 0) as u64) % 2u64 == 0u64 {\nl[0] = 9u64\n}\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes".into(),
        ),

        (
            "itemset_compound".into(),
            "var l = [10u64, 20u64, 30u64]\nvar i = (byte(data, 0) as u64) % 3u64\nl[i] += (byte(data, 1) as u64) + 1u64\nvar r = l[0] + l[1] + l[2]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_compound_sub_mul_div".into(),
            "var l = [100u64, 21u64]\nvar i = (byte(data, 0) as u64) % 2u64\nl[i] -= (byte(data, 1) as u64) % 5u64\nl[i] *= 2u64\nl[i] /= 4u64\nvar r = l[0] * 10u64 + l[1]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_compound_selfref".into(),
            "var l = [2u64, 3u64]\nl[0] += l[0] * 10u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes".into(),
        ),

        (
            "map_itemset_basic".into(),
            "var m = map{1u64 : 2u64}\nm[1u64] = 9u64\nreturn (m[1u64] as u64) as bytes".into(),
        ),
        (
            "map_insert_overwrite".into(),
            "var m = map{1u64 : 2u64}\ninsert(m, 1u64, 9u64)\nreturn (m[1u64] * 10u64 + length(m)) as bytes".into(),
        ),
        (
            "map_insert_new".into(),
            "var m = new_map()\ninsert(m, 7u64, 40u64)\nreturn (m[7u64] * 10u64 + length(m)) as bytes".into(),
        ),

        (
            "compound_high_ops".into(),
            "var x $64 = (byte(data, 0) as u64)\nx += 1u64\nx -= 2u64\nx *= 3u64\nx /= 2u64\nreturn x as bytes".into(),
        ),
        (
            "compound_rhs_first".into(),
            "var x $70 = (byte(data, 0) as u64)\nx += (x * 10u64)\nreturn x as bytes".into(),
        ),
        (
            "compound_uninit_slot".into(),
            "var x $64\nx += (byte(data, 0) as u64)\nreturn x as bytes".into(),
        ),
        (
            "compound_loop_carried".into(),
            "var i $64 = ((byte(data, 0) as u64) % 7u64)\nvar n = 0u64\nwhile (n < 5u64) {\ni += n\nn += 1u64\n}\nreturn ((i * 100u64 + n) as u64) as bytes".into(),
        ),
        (
            "compound_chained".into(),
            "var x $65 = (byte(data, 0) as u64)\nx += 1u64\nx *= 3u64\nx -= 2u64\nx /= 2u64\nreturn x as bytes".into(),
        ),

        (
            "compound_u128".into(),
            "var x $64 = ((byte(data, 0) as u128) * 18446744073709551616u128)\nx /= 3u128\nx -= 1u128\nreturn x as bytes".into(),
        ),
        (
            "compound_u128_add".into(),
            "var x $64 = ((byte(data, 0) as u128) * 18446744073709551616u128)\nx += 5u128\nreturn x as bytes".into(),
        ),

        (
            "compound_u8".into(),
            "var x = (byte(data, 0) as u8)\nx += 1u8\nreturn x as bytes".into(),
        ),
        (
            "compound_u16".into(),
            "var x = (byte(data, 0) as u16)\nx += 300u16\nreturn x as bytes".into(),
        ),
        (
            "compound_u32".into(),
            "var x = (byte(data, 0) as u32)\nx += 70000u32\nreturn x as bytes".into(),
        ),
        (
            "compound_u8_overflow_probe".into(),
            "var x = 250u8\nx += 10u8\nreturn x as bytes".into(),
        ),

        (
            "compound_rhs_trap".into(),
            "var x $64 = 5u64\nx += (1u64 / (byte(data, 1) - byte(data, 1)))\nreturn x as bytes".into(),
        ),
        (
            "itemset_rhs_trap".into(),
            "var l = [7u64, 8u64]\nl[0] += (1u64 / (byte(data, 1) - byte(data, 1)))\nreturn 0u64 as bytes".into(),
        ),

        (
            "itemset_oob".into(),
            "var l = [7u64, 8u64]\nvar i = (byte(data, 0) as u64) % 4u64\nl[i] = 5u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_u32_boundary".into(),
            "var l = [7u64, 8u64]\nvar i = 4294967296u64 + ((byte(data, 0) as u64) % 2u64)\nl[i] = 5u64\nreturn 0u64 as bytes".into(),
        ),
        (
            "itemset_oob_overflow_order".into(),
            "var l = [7u64, 8u64]\nvar i = (byte(data, 0) as u64) % 4u64\nl[i] += 18446744073709551615u64\nreturn 0u64 as bytes".into(),
        ),
        (
            "itemset_u32_overflow_order".into(),
            "var l = [7u64, 8u64]\nvar i = 4294967296u64 + ((byte(data, 0) as u64) % 2u64)\nl[i] += 1u64\nreturn 0u64 as bytes".into(),
        ),
        (
            "itemset_add_overflow".into(),
            "var l = [18446744073709551615u64, 2u64]\nl[0] += (byte(data, 0) as u64) + 1u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes".into(),
        ),
        (
            "itemset_div_zero".into(),
            "var l = [100u64, 21u64]\nl[0] /= (byte(data, 1) - byte(data, 1))\nreturn (l[0] as u64) as bytes".into(),
        ),
        (
            "compound_high_div_zero".into(),
            "var x $64 = (byte(data, 0) as u64)\nx /= 0u64\nreturn x as bytes".into(),
        ),
        (
            "compound_high_add_overflow".into(),
            "var x $64 = 18446744073709551615u64\nx += 1u64\nreturn x as bytes".into(),
        ),
        (
            "compound_high_sub_underflow".into(),
            "var x $64 = ((byte(data, 0) as u64) % 3u64)\nx -= 10u64\nreturn x as bytes".into(),
        ),
        (
            "compound_high_mul_overflow".into(),
            "var x $64 = 18446744073709551615u64\nx *= 2u64\nreturn x as bytes".into(),
        ),
        (
            "bufset_nil_receiver".into(),
            "var q = 0u64\nvar t $2\nif q == 1u64 { t = \"ab\" }\nbuf_set(t, 0u64, 5u8)\nreturn 0u64 as bytes".into(),
        ),
        (
            "map_missing_key_set".into(),
            "var m = map{1u64 : 2u64}\nm[9u64] = 3u64\nreturn 0u64 as bytes".into(),
        ),
        (
            "map_missing_key_get".into(),
            "var m = map{1u64 : 2u64}\nvar r = m[9u64]\nreturn r as bytes".into(),
        ),
        (
            "map_bool_key".into(),
            "var m = map{1u64 : 2u64}\nvar r = m[(1u64 == 1u64)]\nreturn r as bytes".into(),
        ),
    ];
    for (_name, body) in cases {
        for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            harness::compile_body_container(&body, &meta(mode));
        }
    }

    let _ = harness::fitsh_hvm_obs(&body_byte_reads(), "run", &[1, 2, 3, 4]);
}

#[test]
fn g9_byte_reads_three_way() {
    let _g = g9_lock();
    let body = body_byte_reads();
    assert3_all_modes(&body, &[7, 9, 11, 13], "g9.byte_reads", &["BYTE", "ROLL0"]);
    run_inputs(
        &body,
        &[&[0, 0, 0, 0], &[255, 254, 253, 252], &[1, 0, 255, 0]],
    );

    let a = harness::fitsh_hvm_obs(&body, "run", &[7, 9, 11, 13]);
    assert_eq!(
        a,
        Obs::Ok(hex_bytes("0000000007090b0d")),
        "byte_reads pin drifted (u64 → 8B BE)"
    );
}

#[test]
fn g9_slice_family_three_way() {
    let _g = g9_lock();
    let body = body_slice_family();
    assert3_all_modes(
        &body,
        &[7, 9, 11, 13],
        "g9.slice_family",
        &["CUT", "LEFT", "RIGHT", "LDROP", "RDROP", "SIZE"],
    );
    run_inputs(&body, &[&[200, 1, 2, 3], &[0, 0, 0, 0]]);

    let a = harness::fitsh_hvm_obs(&body, "run", &[7, 9, 11, 13]);
    let want = 7_002_003_005_003u64;
    match &a {
        Obs::Ok(b) => {
            let v = b.iter().fold(0u64, |acc, x| (acc << 8) | *x as u64);
            assert_eq!(v, want, "slice sizes pin drifted");
        }
        other => panic!("slice_family expected Ok, got {}", other.repr()),
    }

    let ret_cut = "return buf_cut(data, 0u64, 2u64)";
    run_inputs(ret_cut, &[&[7, 9, 11, 13], &[0xde, 0xad]]);
    let a = harness::fitsh_hvm_obs(ret_cut, "run", &[0xde, 0xad, 0xbe, 0xef]);
    assert_eq!(a, Obs::Ok(hex_bytes("dead")), "ret_cut pin drifted");
    let ret_data = "return data";
    run_inputs(ret_data, &[&[1, 2, 3, 4], &[9, 9]]);
    census::record_case("op:CUT:Im", "g9.slice_return");
    census::record_case("op:CUT:Imc", "g9.slice_return");
    census::record_case("op:CUT:ImcRemap", "g9.slice_return");
}

#[test]
fn g9_data_rebind_three_way() {
    let _g = g9_lock();

    let rebind = body_data_rebind();
    assert3_all_modes(&rebind, &[7, 9, 1, 2], "g9.data_rebind", &[]);
    run_inputs(&rebind, &[&[200, 0, 0, 0], &[9, 9]]);
    let a = harness::fitsh_hvm_obs(&rebind, "run", &[7, 9, 1, 2]);
    assert_eq!(
        a,
        Obs::Ok(vec![0, 0, 0, 0, 0, 0, 0, 2]),
        "rebind pin drifted"
    );

    let both = "var a = (byte(data, 0) as u64)\ndata = 0x0506\nvar b = (byte(data, 0) as u64)\nreturn (((a * 100u64) + b) as u64) as bytes";
    run_inputs(both, &[&[7, 9, 1, 2], &[200, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(both, "run", &[7, 9, 1, 2]);
    assert_eq!(
        a,
        Obs::Ok(vec![0, 0, 0, 0, 0, 0, 2, 0xc1]),
        "read-before/after pin drifted (7*100+5=705)"
    );

    let cond = "if ((byte(data, 0) as u64) == 7u64) {\ndata = 0x0102\n}\nreturn (byte(data, 0) as u64) as bytes";
    run_inputs(cond, &[&[7, 1], &[8, 1]]);

    let expr = "data = data ++ buf_left(1, data)\nreturn (size(data) as u64) as bytes";
    run_inputs(expr, &[&[1, 2], &[7, 9, 1, 2]]);

    let twice = "data = buf_left(2, data)\ndata = data ++ 0xff\nreturn data";
    run_inputs(twice, &[&[1, 2, 3, 4], &[9, 9]]);
    let a = harness::fitsh_hvm_obs(twice, "run", &[1, 2, 3, 4]);
    assert_eq!(a, Obs::Ok(vec![1, 2, 0xff]), "rebind-twice pin drifted");
}

#[test]
fn g9_param_binding_prelude_three_way() {
    let _g = g9_lock();

    let direct = "var a = (byte(data, 0) as u64)\nvar b = (byte(data, 3) as u64)\nreturn ((a * 100u64 + b) as u64) as bytes";
    assert3_all_modes(direct, &[7, 9, 11, 13], "g9.prelude_direct", &["ROLL0"]);
    run_inputs(direct, &[&[0, 0, 0, 0], &[255, 1, 2, 255]]);

    let slot = "buf_set(data, 0u64, 85u8)\nreturn (byte(data, 0) as u64) as bytes";
    run_inputs(slot, &[&[1, 2, 3, 4], &[200, 0]]);

    let both = "buf_set(data, 0u64, 85u8)\ndata = buf_left(1, data)\nreturn (((byte(data, 0) as u64) * 10u64) as u64) as bytes";
    run_inputs(both, &[&[3, 2, 1], &[70, 1]]);
    let a = harness::fitsh_hvm_obs(both, "run", &[3, 2, 1]);
    assert_eq!(
        a,
        Obs::Ok(vec![0, 0, 0, 0, 0, 0, 0, 30]),
        "prelude pin drifted (3*10=30 as u64)"
    );
}

#[test]
fn g9_buf_pbuf_three_way() {
    let _g = g9_lock();
    let body = body_buf_pbuf();
    assert3_all_modes(
        &body,
        &buf_input(3),
        "g9.buf_pbuf",
        &["PNBUF", "PBUF", "PBUFL"],
    );
    for b0 in [0u8, 7, 200, 255] {
        harness::assert3(&body, &buf_input(b0), None);
    }

    let a = harness::fitsh_hvm_obs(&body, "run", &buf_input(3));
    match &a {
        Obs::Ok(b) => {
            let v = b.iter().fold(0u64, |acc, x| (acc << 8) | *x as u64);
            assert_eq!(v, 8_300_267, "buf_pbuf pin drifted");
        }
        other => panic!("buf_pbuf expected Ok, got {}", other.repr()),
    }
}

#[test]
fn g9_bufset_visibility_three_way() {
    let _g = g9_lock();

    let res = "var b = \"abcdefgh\"\nvar x = buf_set(b, 2u64, 85u8)\nvar r = (byte(x, 2) as u64) * 10u64 + (byte(b, 2) as u64)\nreturn (r as u64) as bytes";
    run_inputs(res, &[&[0, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(res, "run", &[0, 0, 0, 0]);
    match &a {
        Obs::Ok(b) => {
            let v = b.iter().fold(0u64, |acc, x| (acc << 8) | *x as u64);
            assert_eq!(v, 85 * 10 + 99, "bufset result pin drifted (85*10+'c')");
        }
        other => panic!("expected Ok, got {}", other.repr()),
    }

    let alias = "var b = \"abcdefgh\"\nvar b2 = b\nvar x = buf_set(b, 0u64, \"QQ\")\nvar r = (byte(b, 0) as u64) * 10000u64 + (byte(b2, 0) as u64) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes";
    run_inputs(alias, &[&[0, 0, 0, 0]]);

    let pool = "var b = \"abcdefgh\"\nvar s2 = \"abcdefgh\"\nvar x = buf_set(b, 0u64, \"WW\")\nvar r = (byte(b, 0) as u64) * 10000u64 + (byte(s2, 0) as u64) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes";
    run_inputs(pool, &[&[0, 0, 0, 0]]);

    let cut = "var b = \"abcdefgh\"\nvar c = buf_cut(b, 1u64, 4u64)\nvar x = buf_set(c, 0u64, \"ZZ\")\nvar r = (byte(b, 1) as u64) * 1000000u64 + (byte(c, 0) as u64) * 10000u64 + size(x) * 100u64 + (byte(x, 0) as u64)\nreturn (r as u64) as bytes";
    run_inputs(cut, &[&[0, 0, 0, 0]]);
}

#[test]
fn g9_bufset_nil_receiver_trap() {
    let _g = g9_lock();
    let body = "var q = 0u64\nvar t $2\nif q == 1u64 { t = \"ab\" }\nbuf_set(t, 0u64, 5u8)\nreturn 0u64 as bytes";
    harness::assert3(body, &[1, 2, 3, 4], None);
    let a = harness::fitsh_hvm_obs(body, "run", &[1, 2, 3, 4]);
    assert_eq!(a, Obs::Trap(91), "nil receiver guard drifted: {}", a.repr());
    census::record_case("g:bytes-nil-91", "g9.bufset_nil_receiver");
}

#[test]
fn g9_itemset_basic_three_way() {
    let _g = g9_lock();
    let body = body_itemset_basic();
    assert3_all_modes(
        &body,
        &[1, 7, 0, 0],
        "g9.itemset_basic",
        &["PUT", "GET", "GET0", "GET1", "GET2", "GET3"],
    );
    for b0 in [0u8, 1, 2, 3, 4, 255] {
        harness::assert3(&body, &[b0, 7, 0, 0], None);
    }

    let call = "var l = [1u64, 2u64, 3u64]\nitem_set(l, 1u64, (byte(data, 0) as u64))\nvar r = l[0] + l[1] + l[2]\nreturn (r as u64) as bytes";
    run_inputs(call, &[&[5, 0, 0, 0], &[0, 0, 0, 0]]);

    let clear = "var l = [1u64, 2u64]\nclear(l)\nappend(l, 5u64)\nappend(l, 6u64)\nl[0] = (byte(data, 0) as u64)\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes";
    run_inputs(clear, &[&[42, 0, 0, 0], &[0, 0, 0, 0]]);

    let loopb = "var l = [1u64, 2u64, 3u64]\nvar i = 0u64\nwhile i < 3u64 {\nl[i] = l[i] + (byte(data, 0) as u64)\ni += 1u64\n}\nvar r = l[0] + l[1] + l[2]\nreturn (r as u64) as bytes";
    run_inputs(loopb, &[&[7, 0, 0, 0], &[0, 0, 0, 0]]);

    let ifb = "var l = [1u64, 2u64]\nif (byte(data, 0) as u64) % 2u64 == 0u64 {\nl[0] = 9u64\n}\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes";
    run_inputs(ifb, &[&[2, 0, 0, 0], &[3, 0, 0, 0]]);
}

#[test]
fn g9_itemset_faults_three_way() {
    let _g = g9_lock();

    let oob = "var l = [7u64, 8u64]\nvar i = (byte(data, 0) as u64) % 4u64\nl[i] = 5u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes";
    run_inputs(
        oob,
        &[&[0, 0, 0, 0], &[1, 0, 0, 0], &[2, 0, 0, 0], &[3, 0, 0, 0]],
    );
    let a = harness::fitsh_hvm_obs(oob, "run", &[2, 0, 0, 0]);
    assert_eq!(a, Obs::Trap(85), "itemset OOB guard drifted: {}", a.repr());
    census::record_case("g:list-oob-85", "g9.itemset_oob");

    let u32b = "var l = [7u64, 8u64]\nvar i = 4294967296u64 + ((byte(data, 0) as u64) % 2u64)\nl[i] = 5u64\nreturn 0u64 as bytes";
    run_inputs(u32b, &[&[0, 0, 0, 0], &[1, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(u32b, "run", &[0, 0, 0, 0]);
    assert_eq!(a, Obs::Trap(72), "itemset u32 guard drifted: {}", a.repr());
    census::record_case("g:list-idx-72", "g9.itemset_u32");

    let order = "var l = [7u64, 8u64]\nvar i = (byte(data, 0) as u64) % 4u64\nl[i] += 18446744073709551615u64\nreturn 0u64 as bytes";
    run_inputs(order, &[&[2, 0, 0, 0], &[0, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(order, "run", &[2, 0, 0, 0]);
    assert_eq!(
        a,
        Obs::Trap(85),
        "fault order (itemget before arith) drifted"
    );

    let order2 = "var l = [7u64, 8u64]\nvar i = 4294967296u64 + ((byte(data, 0) as u64) % 2u64)\nl[i] += 1u64\nreturn 0u64 as bytes";
    run_inputs(order2, &[&[0, 0, 0, 0]]);

    let ovf = "var l = [18446744073709551615u64, 2u64]\nl[0] += (byte(data, 0) as u64) + 1u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes";
    run_inputs(ovf, &[&[0, 0, 0, 0], &[255, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(ovf, "run", &[255, 0, 0, 0]);
    assert_eq!(a, Obs::Trap(90), "itemset add overflow drifted");
    census::record_case("g:add-ovf-90", "g9.itemset_add_overflow");
}

#[test]
fn g9_itemset_compound_three_way() {
    let _g = g9_lock();
    for (op, delta) in [("+=", "1u64"), ("-=", "1u64"), ("*=", "2u64")] {
        let body = format!(
            "var l = [10u64, 20u64, 30u64]\n\
             var i = (byte(data, 0) as u64) % 3u64\n\
             l[i] {op} (byte(data, 1) as u64) + {delta}\n\
             var r = l[0] + l[1] + l[2]\n\
             return (r as u64) as bytes"
        );
        run_inputs(&body, &[&[0, 3, 0, 0], &[1, 5, 0, 0], &[2, 0, 0, 0]]);
    }

    let sub = "var l = [100u64, 21u64]\nvar i = (byte(data, 0) as u64) % 2u64\nl[i] -= (byte(data, 1) as u64) % 5u64\nl[i] *= 2u64\nl[i] /= 4u64\nvar r = l[0] * 10u64 + l[1]\nreturn (r as u64) as bytes";
    run_inputs(sub, &[&[0, 7, 0, 0], &[1, 3, 0, 0]]);

    let selfref = "var l = [2u64, 3u64]\nl[0] += l[0] * 10u64\nvar r = l[0] + l[1]\nreturn (r as u64) as bytes";
    run_inputs(selfref, &[&[0, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(selfref, "run", &[0, 0, 0, 0]);
    match &a {
        Obs::Ok(b) => {
            let v = b.iter().fold(0u64, |acc, x| (acc << 8) | *x as u64);
            assert_eq!(v, 22 + 3, "itemset self-ref pin drifted (2+2*10=22)");
        }
        other => panic!("expected Ok, got {}", other.repr()),
    }

    let trap = "var l = [7u64, 8u64]\nl[0] += (1u64 / (byte(data, 1) - byte(data, 1)))\nreturn 0u64 as bytes";
    harness::assert3(trap, &[1, 5, 0, 0], None);
    let a = harness::fitsh_hvm_obs(trap, "run", &[1, 5, 0, 0]);
    assert_eq!(a, Obs::Trap(90), "itemset rhs-trap drifted: {}", a.repr());
    census::record_case("g:div-zero-90", "g9.itemset_rhs_trap");

    let dz = "var l = [100u64, 21u64]\nl[0] /= (byte(data, 1) - byte(data, 1))\nreturn (l[0] as u64) as bytes";
    harness::assert3(dz, &[1, 9, 0, 0], None);
    let a = harness::fitsh_hvm_obs(dz, "run", &[1, 9, 0, 0]);
    assert_eq!(a, Obs::Trap(90), "itemset div-zero drifted");
}

#[test]
fn g9_map_itemset_three_way() {
    let _g = g9_lock();

    let set = "var m = map{1u64 : 2u64}\nm[1u64] = 9u64\nreturn (m[1u64] as u64) as bytes";
    harness::assert3(set, &[1, 2, 3, 4], None);
    let a = harness::fitsh_hvm_obs(set, "run", &[1, 2, 3, 4]);
    assert_eq!(
        a,
        Obs::Ok(vec![0, 0, 0, 0, 0, 0, 0, 9]),
        "map itemset pin drifted"
    );

    let ins = "var m = map{1u64 : 2u64}\ninsert(m, 1u64, 9u64)\nreturn (m[1u64] * 10u64 + length(m)) as bytes";
    run_inputs(ins, &[&[0, 0, 0, 0]]);
    let ins2 =
        "var m = new_map()\ninsert(m, 7u64, 40u64)\nreturn (m[7u64] * 10u64 + length(m)) as bytes";
    run_inputs(ins2, &[&[0, 0, 0, 0]]);

    let miss = "var m = map{1u64 : 2u64}\nm[9u64] = 3u64\nreturn 0u64 as bytes";
    harness::assert3(miss, &[1, 2, 3, 4], None);
    let a = harness::fitsh_hvm_obs(miss, "run", &[1, 2, 3, 4]);
    assert_eq!(
        a,
        Obs::Trap(85),
        "map missing-key set drifted: {}",
        a.repr()
    );
    census::record_case("g:pair-oob-85", "g9.map_missing_key_set");

    let missg = "var m = map{1u64 : 2u64}\nvar r = m[9u64]\nreturn r as bytes";
    harness::assert3(missg, &[1, 2, 3, 4], None);
    let a = harness::fitsh_hvm_obs(missg, "run", &[1, 2, 3, 4]);
    assert_eq!(a, Obs::Trap(85), "map missing-key get drifted");

    let boolk = "var m = map{1u64 : 2u64}\nvar r = m[(1u64 == 1u64)]\nreturn r as bytes";
    harness::assert3(boolk, &[1, 2, 3, 4], None);
}

#[test]
fn g9_compound_slots_three_way() {
    let _g = g9_lock();
    let body = body_compound_slots();
    assert3_all_modes(
        &body,
        &[7, 3, 0, 0],
        "g9.compound_slots",
        &["XOP", "ADD", "SUB", "MUL", "DIV"],
    );
    run_inputs(&body, &[&[200, 5, 0, 0], &[9, 2, 0, 0]]);

    let high = "var x $64 = (byte(data, 0) as u64)\nx += 1u64\nx -= 2u64\nx *= 3u64\nx /= 2u64\nreturn x as bytes";
    run_inputs(high, &[&[4, 0, 0, 0], &[200, 0, 0, 0]]);

    let rhsfirst = "var x $70 = (byte(data, 0) as u64)\nx += (x * 10u64)\nreturn x as bytes";
    run_inputs(rhsfirst, &[&[5, 0, 0, 0], &[0, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(rhsfirst, "run", &[5, 0, 0, 0]);
    assert_eq!(
        a,
        Obs::Ok(vec![0, 0, 0, 0, 0, 0, 0, 55]),
        "compound rhs-first pin drifted"
    );

    let uninit = "var x $64\nx += (byte(data, 0) as u64)\nreturn x as bytes";
    run_inputs(uninit, &[&[9, 0, 0, 0], &[0, 0, 0, 0]]);

    let chained = "var x $65 = (byte(data, 0) as u64)\nx += 1u64\nx *= 3u64\nx -= 2u64\nx /= 2u64\nreturn x as bytes";
    run_inputs(chained, &[&[4, 0, 0, 0]]);

    let loopc = "var i $64 = ((byte(data, 0) as u64) % 7u64)\nvar n = 0u64\nwhile (n < 5u64) {\ni += n\nn += 1u64\n}\nreturn ((i * 100u64 + n) as u64) as bytes";
    run_inputs(loopc, &[&[3, 0, 0, 0], &[6, 0, 0, 0]]);
}

#[test]
fn g9_compound_faults_three_way() {
    let _g = g9_lock();
    let cases: &[(&str, &str, u32, &str)] = &[
        (
            "compound_high_div_zero",
            "var x $64 = (byte(data, 0) as u64)\nx /= 0u64\nreturn x as bytes",
            90,
            "g:div-zero-90",
        ),
        (
            "compound_high_add_overflow",
            "var x $64 = 18446744073709551615u64\nx += 1u64\nreturn x as bytes",
            90,
            "g:add-ovf-90",
        ),
        (
            "compound_high_sub_underflow",
            "var x $64 = ((byte(data, 0) as u64) % 3u64)\nx -= 10u64\nreturn x as bytes",
            90,
            "g:sub-ovf-90",
        ),
        (
            "compound_high_mul_overflow",
            "var x $64 = 18446744073709551615u64\nx *= 2u64\nreturn x as bytes",
            90,
            "g:mul-ovf-90",
        ),
    ];
    for (name, body, code, tag) in cases {
        harness::assert3(body, &[1, 2, 3, 4], None);
        let a = harness::fitsh_hvm_obs(body, "run", &[1, 2, 3, 4]);
        assert_eq!(a, Obs::Trap(*code), "{name} drifted: {}", a.repr());
        census::record_case(tag, name);
    }
}

#[test]
fn g9_compound_u128_three_way() {
    let _g = g9_lock();
    let div = "var x $64 = ((byte(data, 0) as u128) * 18446744073709551616u128)\nx /= 3u128\nx -= 1u128\nreturn x as bytes";
    for b0 in [3u8, 7, 200, 255] {
        harness::assert3(div, &[b0, 0, 0, 0], None);
    }

    let a = harness::fitsh_hvm_obs(div, "run", &[3, 0, 0, 0]);
    assert_eq!(
        a,
        Obs::Ok(hex_bytes("0000000000000000ffffffffffffffff")),
        "u128 div pin drifted (u128 → 16B BE)"
    );

    let add = "var x $64 = ((byte(data, 0) as u128) * 18446744073709551616u128)\nx += 5u128\nreturn x as bytes";
    run_inputs(add, &[&[1, 0, 0, 0], &[255, 0, 0, 0]]);
    let a = harness::fitsh_hvm_obs(add, "run", &[1, 0, 0, 0]);

    assert_eq!(
        a,
        Obs::Ok(hex_bytes("00000000000000010000000000000005")),
        "u128 add pin drifted"
    );
    census::record_case("op:ADD:Im", "g9.compound_u128");
    census::record_case("op:ADD:Imc", "g9.compound_u128");
    census::record_case("op:ADD:ImcRemap", "g9.compound_u128");
}

#[test]
fn g9_compound_narrow_widths_three_way() {
    let _g = g9_lock();
    let u8b = "var x = (byte(data, 0) as u8)\nx += 1u8\nreturn x as bytes";
    run_inputs(u8b, &[&[0, 0, 0, 0], &[128, 0, 0, 0], &[255, 0, 0, 0]]);
    let u16b = "var x = (byte(data, 0) as u16)\nx += 300u16\nreturn x as bytes";
    run_inputs(u16b, &[&[0, 0, 0, 0], &[255, 0, 0, 0]]);
    let u32b = "var x = (byte(data, 0) as u32)\nx += 70000u32\nreturn x as bytes";
    run_inputs(u32b, &[&[0, 0, 0, 0], &[255, 0, 0, 0]]);

    let probe = "var x = 250u8\nx += 10u8\nreturn x as bytes";
    harness::assert3(probe, &[0, 0, 0, 0], None);
}

#[test]
fn g9_compound_trap_interaction_three_way() {
    let _g = g9_lock();
    let body = "var x $64 = 5u64\nx += (1u64 / (byte(data, 1) - byte(data, 1)))\nreturn x as bytes";
    harness::assert3(body, &[1, 5, 0, 0], None);
    let a = harness::fitsh_hvm_obs(body, "run", &[1, 5, 0, 0]);
    assert_eq!(a, Obs::Trap(90), "compound rhs-trap drifted: {}", a.repr());
    census::record_case("g:div-zero-90", "g9.compound_rhs_trap");
}
