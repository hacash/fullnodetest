use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use vm::fitshc::Rv64imBodyMeta;

use super::census;
use super::harness::{self, Obs};

static G10_ALGO_LOCK: Mutex<()> = Mutex::new(());

fn algo_lock() -> MutexGuard<'static, ()> {
    match G10_ALGO_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn fullnode_root() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut p = here.as_path();
    while p.file_name().is_some() {
        let cand = p.join("hacash/rust/fullnode");
        if cand.is_dir() {
            return cand;
        }
        p = p.parent().unwrap();
    }
    panic!("fullnode checkout not found above {}", here.display());
}

fn elf(name: &str) -> PathBuf {
    harness::workload_elf(name)
}

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn be_wire(vals: &[u64]) -> Vec<u8> {
    let mut w = Vec::new();
    for v in vals {
        w.extend_from_slice(&v.to_be_bytes());
    }
    w
}

fn assert3_c_container(
    body: &str,
    input: &[u8],
    meta: &Rv64imBodyMeta,
    c_container: &[u8],
    cycles: u64,
) -> Obs {
    let container = harness::compile_body_container(body, meta);
    let b_native = harness::container_native_obs(&container, input, cycles);
    let a = harness::fitsh_hvm_obs(body, "run", input);
    let b = harness::fitsh_rv64_obs_with_meta(body, input, meta);
    let c = harness::container_native_obs(c_container, input, cycles);

    let fail = |detail: &str| -> ! {
        panic!(
            "three-way divergence ({detail}):\n  A(fitsh→HVM)  = {}\n  B(on-chain)     = {}\n  B(native)       = {}\n  C(rust container) = {}\n  input = 0x{}\n  body =\n{body}",
            a.repr(),
            b.repr(),
            b_native.repr(),
            c.repr(),
            hex::encode(input)
        );
    };
    match (&a, &b_native) {
        (Obs::Ok(x), Obs::Ok(y)) => {
            if x != y {
                fail("A vs B-native bytes");
            }
            if let Obs::Ok(z) = &c {
                if x != z {
                    fail("A vs C bytes");
                }
            } else {
                fail("A/B Ok but C trapped");
            }
            if !matches!(b, Obs::Ok(_)) {
                fail("A/B-native Ok but B chain trapped");
            }
        }
        (Obs::Trap(x), Obs::Trap(n)) => {
            if x != n {
                fail("A vs B-native trap code");
            }
            match &c {
                Obs::Trap(z) => {
                    if x != z {
                        fail("A vs C trap code");
                    }
                }
                Obs::Ok(_) => fail("A/B trap but C Ok"),
            }
            if !matches!(b, Obs::Trap(_)) {
                fail("A/B-native trap but B chain Ok");
            }
        }
        _ => fail("Ok/Trap class disagreement between A and B-native"),
    }
    b
}

fn median_fitsh() -> String {
    let mut src = String::new();
    for i in 0..16u64 {
        let v = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let r = v.rotate_left(7);
        src.push_str(&format!("var m{i} = {r}u64\n"));
    }
    let net: [(usize, usize); 60] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (8, 9),
        (10, 11),
        (12, 13),
        (14, 15),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (8, 10),
        (9, 11),
        (12, 14),
        (13, 15),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
        (8, 12),
        (9, 13),
        (10, 14),
        (11, 15),
        (0, 8),
        (1, 9),
        (2, 10),
        (3, 11),
        (4, 12),
        (5, 13),
        (6, 14),
        (7, 15),
        (5, 10),
        (6, 9),
        (3, 12),
        (13, 14),
        (1, 2),
        (4, 8),
        (7, 11),
        (11, 14),
        (2, 4),
        (5, 8),
        (9, 12),
        (13, 15),
        (3, 8),
        (7, 12),
        (1, 4),
        (9, 13),
        (3, 5),
        (7, 9),
        (11, 13),
        (2, 3),
        (6, 7),
        (10, 11),
        (12, 13),
        (5, 6),
        (9, 10),
        (3, 4),
        (7, 8),
        (11, 12),
    ];
    for (n, (a, b)) in net.iter().enumerate() {
        src.push_str(&format!(
            "if m{a} > m{b} {{ var t{n} = m{a}\nm{a} = m{b}\nm{b} = t{n} }}\n"
        ));
    }
    src.push_str("return m8 as bytes");
    src
}

#[test]
fn g10_median_three_way() {
    let _g = algo_lock();
    let body = median_fitsh();
    for input in [&[][..], &[255u8, 1][..]] {
        let out = harness::assert3(&body, input, Some(&elf("median.elf")));
        assert_eq!(
            out,
            Obs::Ok(hex_bytes("6ef372fe94f82a3c")),
            "median pin drifted"
        );
    }
    for t in [
        "op:LT:ImcRemap",
        "op:GET:ImcRemap",
        "op:PUT:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g10.median");
    }
}

const SCORE_SUM_FITSH: &str = r#"// five-dimension score, Diamond Analyzer v0.1.1
var n = size(data) / 24
var ne = n * 6
var nue = ne + n * 8
var sum = 0u64
var i = 0u64
while i < n {
    var nb = i * 6
    var xb = ne + i * 8
    var gb = nue + i * 10

    // ---- shape: nibbles 0/1 of the visual gene ----
    var b0 = byte(data, gb)
    var sa = b0 / 16
    var sb = b0 % 16
    var shape = 0u64
    if sa == 0 {
        if sb == 1 { shape = 30 }
        if sb == 2 { shape = 30 }
        if sb == 3 { shape = 50 }
        if sb == 4 { shape = 20 }
        if sb == 5 { shape = 30 }
        if sb == 6 { shape = 30 }
        if sb == 7 { shape = 20 }
        if sb == 8 { shape = 20 }
    }

    var colorish = 0u64
    // WP-R7 boundary note: digs/ch bound at while-body top level, BEFORE the
    // shape branch chains — the parser rolls branch-local slot bindings back
    // and the rv64 kernel subset keeps one static face per slot (int 8B cell
    // vs bytes 16B descriptor), so a bytes local must not take over a slot an
    // int branch-local held. Per-iteration initialization is unchanged.
    var digs = ""
    var ch = "9"
    if shape == 0 {
        // ---- style (Common shape): nibbles 14..17 = bytes 7/8 ----
        var h7 = byte(data, gb + 7)
        var h8 = byte(data, gb + 8)
        var c13 = h7 / 16
        var c14 = h7 % 16
        var c15 = h8 / 16
        var c16 = h8 % 16
        var pos = 0u64
        if c13 == c14 && c14 == c15 && c15 == c16 { pos = 250 } else {
        if c13 == c14 && c14 == c15 && c14 != c16 { pos = 20 } else {
        if c13 == c15 && c15 == c16 && c14 != c13 { pos = 20 } else {
        if c13 == c14 && c14 == c16 && c15 != c13 { pos = 20 } else {
        if c14 == c15 && c15 == c16 && c14 != c13 { pos = 20 } else {
        if c16 == c15 && c13 == c14 { pos = 20 } else {
        if c16 == c14 && c13 == c15 { pos = 20 } else {
        if c15 * 16 + c13 == c14 * 16 + c16 { pos = 20 } else {
        if c13 == c14 && c15 != c16 { pos = 3 } else {
        if c15 == c16 && c14 != c13 { pos = 3 }
        }}}}}}}}}
        var bitmap = 0u64
        var alldark = 1u64
        var alllight = 1u64
        var k = 2u64
        while k < 18 {
            var hv = byte(data, gb + k / 2)
            if k % 2 == 0 { hv = hv / 16 } else { hv = hv % 16 }
            bitmap = bitmap | (1u64 << hv)
            if hv > 4 { alldark = 0 }
            if hv <= 4 { alllight = 0 }
            k += 1
        }
        var px = bitmap & 65535
        px = px - ((px >> 1) & 21845)
        px = (px & 13107) + ((px >> 2) & 13107)
        px = (px + (px >> 4)) & 3855
        px = px + (px >> 8)
        var distinct = px & 31
        var cnt = 0u64
        if distinct == 4 { if 200 > cnt { cnt = 200 } }
        if distinct == 5 { if 100 > cnt { cnt = 100 } }
        if distinct == 6 { if 50 > cnt { cnt = 50 } }
        if distinct == 7 { if 20 > cnt { cnt = 20 } }
        if distinct == 14 { if 30 > cnt { cnt = 30 } }
        if distinct == 15 { if 100 > cnt { cnt = 100 } }
        if distinct == 16 { if 200 > cnt { cnt = 200 } }
        var dl = 0u64
        if alldark == 1 { if 20 > dl { dl = 20 } }
        if alllight == 1 { if 20 > dl { dl = 20 } }
        colorish = pos
        if cnt > colorish { colorish = cnt }
        if dl > colorish { colorish = dl }
    } else {
        // ---- color (non-Common shape): name[0] table ----
        var nc = byte(data, nb)
        var cs = 0u64
        if nc == 65 { cs = 7 }
        if nc == 66 { cs = 6 }
        if nc == 69 { cs = 1 }
        if nc == 72 { cs = 8 }
        if nc == 73 { cs = 8 }
        if nc == 75 { cs = 8 }
        if nc == 77 { cs = 2 }
        if nc == 78 { cs = 6 }
        if nc == 83 { cs = 6 }
        if nc == 84 { cs = 8 }
        if nc == 85 { cs = 3 }
        if nc == 86 { cs = 8 }
        if nc == 87 { cs = 3 }
        if nc == 88 { cs = 5 }
        if nc == 89 { cs = 3 }
        if nc == 90 { cs = 10 }
        var alldark2 = 1u64
        var alllight2 = 1u64
        var k2 = 2u64
        while k2 < 19 {
            var hv2 = byte(data, gb + k2 / 2)
            if k2 % 2 == 0 { hv2 = hv2 / 16 } else { hv2 = hv2 % 16 }
            if hv2 > 4 { alldark2 = 0 }
            if hv2 <= 4 { alllight2 = 0 }
            k2 += 1
        }
        if alldark2 == 1 { if 20 > cs { cs = 20 } }
        if alllight2 == 1 { if 20 > cs { cs = 20 } }
        colorish = cs
    }

    // ---- nameliteral (6 name bytes) ----
    var maxrun = 1u64
    var run = 1u64
    var q = 1u64
    while q < 6 {
        var c1 = byte(data, nb + q)
        var c0 = byte(data, nb + q - 1)
        if c1 == c0 {
            run += 1
            if run > maxrun { maxrun = run }
        } else {
            run = 1
        }
        q += 1
    }
    var bm2 = 0u64
    q = 0
    while q < 6 {
        var lc = byte(data, nb + q)
        var li = 16u64
        if lc == 87 { li = 0 }
        if lc == 84 { li = 1 }
        if lc == 89 { li = 2 }
        if lc == 85 { li = 3 }
        if lc == 73 { li = 4 }
        if lc == 65 { li = 5 }
        if lc == 72 { li = 6 }
        if lc == 88 { li = 7 }
        if lc == 86 { li = 8 }
        if lc == 77 { li = 9 }
        if lc == 69 { li = 10 }
        if lc == 75 { li = 11 }
        if lc == 66 { li = 12 }
        if lc == 83 { li = 13 }
        if lc == 90 { li = 14 }
        if lc == 78 { li = 15 }
        bm2 = bm2 | (1u64 << li)
        q += 1
    }
    var px2 = bm2 & 65535
    px2 = px2 - ((px2 >> 1) & 21845)
    px2 = (px2 & 13107) + ((px2 >> 2) & 13107)
    px2 = (px2 + (px2 >> 4)) & 3855
    px2 = px2 + (px2 >> 8)
    var distinct2 = px2 & 31
    var nl = 0u64
    if maxrun >= 3 {
        if maxrun == 6 { nl = 200 }
        if maxrun == 5 { if 50 > nl { nl = 50 } }
        if maxrun == 4 { if 10 > nl { nl = 10 } }
        if maxrun < 4 { if 2 > nl { nl = 2 } }
    }
    if distinct2 == 2 { if 10 > nl { nl = 10 } }
    if distinct2 == 3 { if 3 > nl { nl = 3 } }
    if byte(data, nb) == byte(data, nb + 3) && byte(data, nb + 1) == byte(data, nb + 4) && byte(data, nb + 2) == byte(data, nb + 5) {
        if 20 > nl { nl = 20 }
    }
    if byte(data, nb) == byte(data, nb + 5) && byte(data, nb + 1) == byte(data, nb + 4) && byte(data, nb + 2) == byte(data, nb + 3) {
        if 10 > nl { nl = 10 }
    }
    if byte(data, nb) == byte(data, nb + 1) && byte(data, nb + 3) == byte(data, nb + 4) {
        if 10 > nl { nl = 10 }
    }
    if byte(data, nb + 1) == byte(data, nb + 2) && byte(data, nb + 4) == byte(data, nb + 5) {
        if 10 > nl { nl = 10 }
    }

    // ---- numberliteral: BE u64 fold, then the decimal digit string ----
    var num = 0u64
    var j = 0u64
    while j < 8 {
        num = num * 256 + byte(data, xb + j)
        j += 1
    }
    var nu = 0u64
    if num < 10 { nu = 30 }
    var x = num
    if x == 0 { digs = "0" }
    while x > 0 {
        var d10 = x % 10
        ch = "9"
        if d10 == 0 { ch = "0" }
        if d10 == 1 { ch = "1" }
        if d10 == 2 { ch = "2" }
        if d10 == 3 { ch = "3" }
        if d10 == 4 { ch = "4" }
        if d10 == 5 { ch = "5" }
        if d10 == 6 { ch = "6" }
        if d10 == 7 { ch = "7" }
        if d10 == 8 { ch = "8" }
        digs = ch ++ digs
        x = x / 10
    }
    var dn = size(digs)
    var bm3 = 0u64
    j = 0
    while j < dn {
        bm3 = bm3 | (1u64 << (byte(digs, j) - 48))
        j += 1
    }
    var px3 = bm3 & 65535
    px3 = px3 - ((px3 >> 1) & 21845)
    px3 = (px3 & 13107) + ((px3 >> 2) & 13107)
    px3 = (px3 + (px3 >> 4)) & 3855
    px3 = px3 + (px3 >> 8)
    var distinct3 = px3 & 31
    if distinct3 == 1 { if 50 > nu { nu = 50 } }
    var up = 1u64
    var down = 1u64
    j = 1
    while j < dn {
        var cur = byte(digs, j)
        var pre = byte(digs, j - 1)
        if cur <= pre { up = 0 } else { if cur - pre != 1 { up = 0 } }
        if cur >= pre { down = 0 } else { if pre - cur != 1 { down = 0 } }
        j += 1
    }
    if up == 1 || down == 1 { if 25 > nu { nu = 25 } }
    var sym = 1u64
    j = 0
    while j < dn / 2 {
        if byte(digs, j) != byte(digs, dn - 1 - j) { sym = 0 }
        j += 1
    }
    if sym == 1 { if 10 > nu { nu = 10 } }
    var mrun = 1u64
    run = 1
    j = 1
    while j < dn {
        if byte(digs, j) == byte(digs, j - 1) {
            run += 1
            if run > mrun { mrun = run }
        } else {
            run = 1
        }
        j += 1
    }
    if mrun >= 4 {
        if mrun == 7 { nu = 200 }
        if mrun == 6 { if 100 > nu { nu = 100 } }
        if mrun == 5 { if 50 > nu { nu = 50 } }
        if mrun < 5 { if 20 > nu { nu = 20 } }
        if mrun > 7 { if 20 > nu { nu = 20 } }
    }

    // ---- total = max(1, shape + colorish + nl + nu) ----
    var total = shape + colorish + nl + nu
    if total < 1 { total = 1 }
    sum += total
    i += 1
}
return sum as bytes
"#;

fn score_wire(n: usize, seed: u64) -> Vec<u8> {
    let mut s = seed | 1;
    let mut next = || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545F4914F6CDD1D)
    };
    let mut wire = Vec::with_capacity(n * 24);
    for _ in 0..n {
        for _ in 0..6 {
            wire.push(b'A' + (next() % 26) as u8);
        }
    }
    for _ in 0..n {
        wire.extend_from_slice(&next().to_be_bytes());
    }
    for _ in 0..n {
        for _ in 0..10 {
            wire.push((next() % 256) as u8);
        }
    }
    wire
}

#[test]
fn g10_score_sum_three_way() {
    let _g = algo_lock();
    let c_container =
        std::fs::read(fullnode_root().join("doc/hacdsdefi4000.loc/out/score_sum.hcf1"))
            .expect("rust score_sum.hcf1 container present");
    let meta = Rv64imBodyMeta {
        input_max: 4800,
        output_max: 8,
        ..Rv64imBodyMeta::default()
    };

    let mk = |names: &[u8], vg: &[u8], num: u64| {
        let mut w = names.to_vec();
        w.extend(num.to_be_bytes());
        w.extend(vg);
        w
    };

    let cases: Vec<Vec<u8>> = vec![
        score_wire(0, 0x9E37_79B9),
        score_wire(1, 0x9E37_79B9 + 1),
        score_wire(2, 0x9E37_79B9 + 2),
        mk(b"ABCDEF", &[0x00, 1, 2, 3, 4, 5, 6, 7, 0x11, 0x11], 0),
        mk(
            b"AAAAAA",
            &[0xAA, 0x11, 0x11, 0x00, 0x11, 0x00, 0x11, 0x00, 0x11, 0x00],
            0,
        ),
        mk(b"ABCABC", &[0x50; 10], 1234567890),
        mk(b"ABCCBA", &[0x50; 10], 121),
        mk(b"WWWWWW", &[0x51; 10], 1000000),
        mk(b"ABCDEF", &[0x52; 10], 111111111111),
        mk(&[0; 6], &[0; 10], 0),
        mk(b"ZZZZZZ", &[0xFF; 10], u64::MAX),
    ];
    for (i, input) in cases.iter().enumerate() {
        assert3_c_container(&SCORE_SUM_FITSH, input, &meta, &c_container, 50_000_000);
        let _ = i;
    }
    for t in [
        "op:ADD:ImcRemap",
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:MOD:ImcRemap",
        "op:SUB:ImcRemap",
        "op:BOR:ImcRemap",
        "op:BAND:ImcRemap",
        "op:BSHL:ImcRemap",
        "op:BSHR:ImcRemap",
        "op:EQ:ImcRemap",
        "op:NEQ:ImcRemap",
        "op:LT:ImcRemap",
        "op:GT:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g10.score_sum");
    }
}

fn settle_fitsh() -> String {
    "var pot = 1000000000000000000u64
var q = pot / 5050
var r = pot - q * 5050
var out = \"\"
var g = 0u64
while g < 10 {
    var grp = \"\"
    var k = 0u64
    while k < 10 {
        var idx = g * 10 + k + 1
        var pay = q * idx + (r * idx) / 5050
        var w8 = pay as bytes
        grp = grp ++ w8
        k += 1
    }
    out = out ++ grp
    g += 1
}
return out
"
    .to_string()
}

const SETTLE_PIN: &str = "0000b41913f49d260001683227e93a4c00021c4b3bddd7720002d0644fd274980003847d63c711be0004389677bbaee40004ecaf8bb04c0a0005a0c89fa4e930000654e1b3998656000708fac78e237c0007bd13db82c0a20008712cef775dc800092546036bfaee0009d95f17609814000a8d782b55353a000b41913f49d260000bf5aa533e6f86000ca9c367330cac000d5ddc7b27a9d2000e11f58f1c46f8000ec60ea310e41e000f7a27b705814400102e40cafa1e6a0010e259deeebb9000119672f2e358b600124a8c06d7f5dc0012fea51acc93020013b2be2ec13028001466d742b5cd4e00151af056aa6a740015cf096a9f079a001683227e93a4c00017373b928841e60017eb54a67cdf0c00189f6dba717c3200195386ce661958001a079fe25ab67e001abbb8f64f53a4001b6fd20a43f0ca001c23eb1e388df0001cd804322d2b16001d8c1d4621c83c001e40365a166562001ef44f6e0b0288001fa86881ff9fae00205c8195f43cd40021109aa9e8d9fa0021c4b3bddd7720002278ccd1d2144600232ce5e5c6b16c0023e0fef9bb4e93002495180dafebb90025493121a488df0025fd4a359926050026b163498dc32b0027657c5d826051002819957176fd770028cdae856b9a9d002981c7996037c3002a35e0ad54d4e9002ae9f9c149720f002b9e12d53e0f35002c522be932ac5b002d0644fd274981002dba5e111be6a7002e6e77251083cd002f2290390520f3002fd6a94cf9be1900308ac260ee5b3f00313edb74e2f8650031f2f488d7958b0032a70d9ccc32b100335b26b0c0cfd700340f3fc4b56cfd0034c358d8aa0a2300357771ec9ea74900362b8b0093446f0036dfa41487e195003793bd287c7ebb003847d63c711be10038fbef5065b9070039b008645a562d003a6421784ef353003b183a8c439079003bcc53a0382d9f003c806cb42ccac5003d3485c82167eb003de89edc160511003e9cb7f00aa237003f50d103ff3f5d004004ea17f3dc830040b9032be879a900416d1c3fdd16cf0042213553d1b3f50042d54e67c6511b004389677bbaee4100443d808faf8b670044f199a3a4288d0045a5b2b798c5b3004659cbcb8d62d9";

#[test]
fn g10_settle_three_way() {
    let _g = algo_lock();
    let body = settle_fitsh();

    let rust_obs = (0u32, 16u16, 800u16, 5_000_000u64);
    for input in [&[0u8][..], &[][..]] {
        let out = harness::assert3_full(
            &body,
            input,
            Some(&elf("settle.elf")),
            &Rv64imBodyMeta::default(),
            rust_obs,
        );
        assert_eq!(out, Obs::Ok(hex_bytes(SETTLE_PIN)), "settle pin drifted");
    }
    for t in [
        "op:DIV:ImcRemap",
        "op:MUL:ImcRemap",
        "op:SUB:ImcRemap",
        "op:ADD:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g10.settle");
    }
}

fn sha256_r4_fitsh() -> String {
    sha256_reduced_fitsh(4)
}

fn sha256_reduced_fitsh(rounds: usize) -> String {
    const K4: [u32; 4] = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5];
    const IV: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut s = String::new();
    for (n, v) in ["a", "b", "c", "d", "e", "f", "g", "h"].iter().zip(IV) {
        s += &format!("var {n}={v}u64\n");
    }

    s += "var k1=256u64\nvar k2=65536u64\nvar k3=16777216u64\n";
    for i in 0..8u64 {
        let (b0, b1, b2, b3) = (4 * i, 4 * i + 1, 4 * i + 2, 4 * i + 3);
        s += &format!(
            "var w{i}=(byte(data,{b0})*k3)+((byte(data,{b1})*k2)+((byte(data,{b2})*k1)+byte(data,{b3})))\n"
        );
    }
    for t in 0..rounds {
        let k = K4[t];

        s += &format!("var s1{t}=((e>>6)|(e<<26))^((e>>11)|(e<<21))^((e>>25)|(e<<7))\n");
        s += &format!("var cq{t}=((e&f)^(((e^4294967295)&g)))\n");
        s += &format!("var u1{t}=(h+s1{t}+cq{t}+{k}+w{t})&4294967295\n");
        s += &format!("var s0{t}=((a>>2)|(a<<30))^((a>>13)|(a<<19))^((a>>22)|(a<<10))\n");
        s += &format!("var mj{t}=((a&b)^((a&c)^(b&c)))\n");
        s += &format!("var u2{t}=(s0{t}+mj{t})&4294967295\n");
        s += "h=g\ng=f\nf=e\n";
        s += &format!("e=(d+u1{t})&4294967295\nd=c\nc=b\nb=a\n");
        s += &format!("a=(u1{t}+u2{t})&4294967295\n");
    }
    s += "var out=\"\"\n";
    for n in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        s += &format!("var wb{n}={n} as bytes\nout=out++buf_cut(wb{n},4,4)\n");
    }
    s += "return out\n";
    s
}

#[test]
fn g10_sha256_reduced_ab() {
    let _g = algo_lock();
    let body = sha256_r4_fitsh();
    assert!(body.len() <= 4096, "sha256 body {} > 4KB", body.len());
    let pins = [
        (
            "0a24b1aaf3dd6c3f7ad96290fc08884d909cf5c9c57b68fb9df1b21698c7e2a2",
            vec![0u8; 32],
        ),
        (
            "a7885168564b877d5426441ffc098a507d210a9828c622464adec82498c8e4a5",
            (0u8..32).collect(),
        ),
        (
            "912140204605f575aeb1600efc08884c1f2aadd1a50aac7a91d1b39498c7e2a1",
            vec![0xffu8; 32],
        ),
    ];
    for (want, msg) in pins {
        let out = harness::assert3(&body, &msg, None);
        assert_eq!(
            out,
            Obs::Ok(hex_bytes(want)),
            "sha256_r4 pin drifted for msg 0x{}",
            hex::encode(&msg)
        );
    }
    for t in [
        "op:BXOR:ImcRemap",
        "op:BOR:ImcRemap",
        "op:BAND:ImcRemap",
        "op:BSHR:ImcRemap",
        "op:BSHL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:MOD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g10.sha256r4");
    }
}

fn keccak_r1_fitsh() -> String {
    const RHO: [u32; 25] = [
        0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56,
        14,
    ];
    let mut s = String::new();

    for i in 0..25u64 {
        let (b0, b1) = (2 * i, 2 * i + 1);
        s += &format!("var l{i}=byte(data,{b0})*256u64+byte(data,{b1})\n");
    }
    for x in 0..5u64 {
        s += &format!(
            "var c{x}=l{x}^l{}^l{}^l{}^l{}\n",
            x + 5,
            x + 10,
            x + 15,
            x + 20
        );
    }
    for x in 0..5u64 {
        let (xm, xp) = ((x + 4) % 5, (x + 1) % 5);
        s += &format!("var d{x}=c{xm}^((c{xp}<<1)|(c{xp}>>63))\n");
    }
    for x in 0..5u64 {
        for y in 0..5u64 {
            s += &format!("l{}=l{}^d{x}\n", x + 5 * y, x + 5 * y);
        }
    }
    for x in 0..5u64 {
        for y in 0..5u64 {
            let idx = y + 5 * ((2 * x + 3 * y) % 5);
            let r = RHO[(x + 5 * y) as usize];
            if r == 0 {
                s += &format!("var b{idx}=l{}\n", x + 5 * y);
            } else {
                s += &format!(
                    "var b{idx}=(l{}<<{r})|(l{}>>{})\n",
                    x + 5 * y,
                    x + 5 * y,
                    64 - r
                );
            }
        }
    }
    s += "b0=b0^1\n";
    s += "var out2=\"\"\n";
    for i in 0..8u64 {
        s += &format!("var q{i}=b{i} as bytes\nout2=out2++q{i}\n");
    }
    s += "return out2\n";
    s
}

#[test]
fn g10_keccak_reduced_ab() {
    let _g = algo_lock();
    let body = keccak_r1_fitsh();
    assert!(body.len() <= 4096, "keccak body {} > 4KB", body.len());
    let pins = [
        (
            "00000000000000010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            vec![0u8; 50],
        ),
        (
            "000000000000343701c1e00000000000003020000000000000000003034000000000000019990000000003a38000000000000004446000000000000000010110",
            (0u8..50).collect(),
        ),
        (
            "000000000001555515554000000000000aaaa000000000000000002aaa80000000000000555500000000155540000000000000155540000000000000000aaaa0",
            vec![0xaau8; 50],
        ),
    ];
    for (want, msg) in pins {
        let out = harness::assert3(&body, &msg, None);
        assert_eq!(
            out,
            Obs::Ok(hex_bytes(want)),
            "keccak_r1 pin drifted for msg 0x{}",
            hex::encode(&msg)
        );
    }
    for t in [
        "op:BXOR:ImcRemap",
        "op:BSHL:ImcRemap",
        "op:BSHR:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g10.keccakr1");
    }
}

fn uni_v2_fitsh() -> String {
    "var ain = 0u64
var i = 0u64
while i < 8 {
    ain = ain * 256 + byte(data, i)
    i += 1
}
var rin = 0u64
var j = 0u64
while j < 8 {
    rin = rin * 256 + byte(data, 8 + j)
    j += 1
}
var rout = 0u64
var k = 0u64
while k < 8 {
    rout = rout * 256 + byte(data, 16 + k)
    k += 1
}
var feein = ain * 997
var den = rin * 1000 + feein
return mul_div_floor(feein, rout, den) as bytes
"
    .to_string()
}

#[test]
fn g10_uni_v2_swap_ab() {
    let _g = algo_lock();
    let body = uni_v2_fitsh();
    let ok_cases: [(u64, u64, u64, u64); 5] = [
        (
            1_000_000_000,
            1_000_000_000_000,
            2_000_000_000_000,
            1_992_013_962,
        ),
        (0, 5, 12345, 0),
        (1_000_000, 0, 987_654_321, 987_654_321),
        (
            1_000_000_000,
            1_000_000_000_000_000,
            u64::MAX,
            18_391_385_505_277,
        ),
        (7777, 555_555, 0, 0),
    ];
    for (ain, rin, rout, want) in ok_cases {
        let input = be_wire(&[ain, rin, rout]);
        let out = harness::assert3(&body, &input, None);
        assert_eq!(
            out,
            Obs::Ok(want.to_be_bytes().to_vec()),
            "uni_v2 pin drifted: ain={ain} rin={rin} rout={rout}"
        );
    }

    let input = be_wire(&[19_000_000_000_000_000, 1_000_000_000_000, 1_000_000_000_000]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "uni_v2 overflow should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "uni_v2 overflow consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:mul-ovf-90", "g10.uni_v2.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:MOD:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g10.uni_v2");
    }
}

fn black_scholes_fitsh() -> String {
    "var one = 1000000000u64
var d1 = 0u64
var i = 0u64
while i < 8 {
    d1 = d1 * 256 + byte(data, i)
    i += 1
}
var s = 0u64
var j = 0u64
while j < 8 {
    s = s * 256 + byte(data, 8 + j)
    j += 1
}
var kk = 0u64
var k = 0u64
while k < 8 {
    kk = kk * 256 + byte(data, 16 + k)
    k += 1
}
var t = mul_div_floor(one, one, one + mul_div_floor(327591, d1, one))
var tt = mul_div_floor(t, t, one)
var p1 = mul_div_floor(254829592, t, one)
var p2 = mul_div_floor(284496736, tt, one)
var poly = p1 - p2
var nd = 500000000 + mul_div_floor(poly, 1, one)
var pay = sat_sub(s, kk)
var out = \"\"
var w8 = t as bytes
out = out ++ w8
w8 = poly as bytes
out = out ++ w8
w8 = nd as bytes
out = out ++ w8
w8 = pay as bytes
out = out ++ w8
return out
"
    .to_string()
}

#[test]
fn g10_black_scholes_ab() {
    let _g = algo_lock();
    let body = black_scholes_fitsh();
    let ok_cases: [(u64, u64, u64, [u64; 4]); 3] = [
        (
            400_000_000_000,
            800_000_000,
            650_000_000,
            [884_144_842, 2_911_728, 500_000_000, 150_000_000],
        ),
        (
            500_000_000_000,
            u64::MAX,
            u64::MAX,
            [859_257_489, 8_913_629, 500_000_000, 0],
        ),
        (
            365_000_000_000,
            700_000_000,
            900_000_000,
            [893_199_497, 640_648, 500_000_000, 0],
        ),
    ];
    for (d1, s, k, want) in ok_cases {
        let input = be_wire(&[d1, s, k]);
        let out = harness::assert3(&body, &input, None);
        let want_bytes: Vec<u8> = want.iter().flat_map(|v| v.to_be_bytes()).collect();
        assert_eq!(
            out,
            Obs::Ok(want_bytes),
            "black_scholes pin drifted: d1={d1}"
        );
    }

    let input = be_wire(&[500_000_000, 800_000_000, 650_000_000]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "black_scholes negative poly should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "black_scholes sub-ovf consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:sub-ovf-90", "g10.black_scholes.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:SUB:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:MOD:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g10.black_scholes");
    }
}

fn rpow_fitsh() -> String {
    "var x = 0u64
var i = 0u64
while i < 8 {
    x = x * 256 + byte(data, i)
    i += 1
}
var n = 0u64
var j = 0u64
while j < 8 {
    n = n * 256 + byte(data, 8 + j)
    j += 1
}
var z = 0u64
var k = 0u64
while k < 8 {
    z = z * 256 + byte(data, 16 + k)
    k += 1
}
return rpow_half_up(x, n, z) as bytes
"
    .to_string()
}

#[test]
fn g10_rpow_ab() {
    let _g = algo_lock();
    let body = rpow_fitsh();
    let z = 1_000_000_000u64;
    let ok_cases: [(u64, u64, u64, u64); 6] = [
        (z, 0, z, 1_000_000_000),
        (z, 1, z, 1_000_000_000),
        (2 * z, 2, z, 4_000_000_000),
        (15 * z / 10, 2, z, 2_250_000_000),
        (3 * z, 3, z, 27_000_000_000),
        (7 * z / 10, 5, z, 168_070_000),
    ];
    for (x, n, zz, want) in ok_cases {
        let input = be_wire(&[x, n, zz]);
        let out = harness::assert3(&body, &input, None);
        assert_eq!(
            out,
            Obs::Ok(want.to_be_bytes().to_vec()),
            "rpow pin drifted: x={x} n={n} z={zz}"
        );
    }

    let input = be_wire(&[z, 2, 0]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "rpow z=0 should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "rpow z=0 consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:div-zero-90", "g10.rpow.trap");
    for t in [
        "op:MOD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g10.rpow");
    }
}

fn bpow_fitsh() -> String {
    "var b = 0u64
var i = 0u64
while i < 8 {
    b = b * 256 + byte(data, i)
    i += 1
}
var e = 0u64
var j = 0u64
while j < 8 {
    e = e * 256 + byte(data, 8 + j)
    j += 1
}
var acc = 1000000u64
var bas = b
var n = e
while n > 0 {
    if n % 2 == 1 {
        acc = mul_div_floor(acc, bas, 1000000)
    }
    n = n / 2
    if n > 0 {
        bas = mul_div_floor(bas, bas, 1000000)
    }
}
return acc as bytes
"
    .to_string()
}

#[test]
fn g10_bpow_ab() {
    let _g = algo_lock();
    let body = bpow_fitsh();
    let ok_cases: [(u64, u64, u64); 5] = [
        (1_500_000, 10, 57_665_038),
        (2_000_000, 3, 8_000_000),
        (0, 5, 0),
        (1_234_567, 0, 1_000_000),
        (999_983, 7, 999_881),
    ];
    for (b, e, want) in ok_cases {
        let input = be_wire(&[b, e]);
        let out = harness::assert3(&body, &input, None);
        assert_eq!(
            out,
            Obs::Ok(want.to_be_bytes().to_vec()),
            "bpow pin drifted: b={b} e={e}"
        );
    }

    let input = be_wire(&[17_592_186_044_416, 2]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "bpow overflow should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "bpow overflow consensus code drifted: {}",
        a.repr()
    );
    for t in [
        "op:MOD:ImcRemap",
        "op:DIV:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g10.bpow");
    }
}

fn curve_getd_fitsh() -> String {
    "var x = 0u64
var i = 0u64
while i < 8 {
    x = x * 256 + byte(data, i)
    i += 1
}
var y = 0u64
var j = 0u64
while j < 8 {
    y = y * 256 + byte(data, 8 + j)
    j += 1
}
var n = 2u64
var ann = 200u64
var s = x + y
var d = s
var dp = mul_div_floor(d, d, x * n)
dp = mul_div_floor(dp, d, y * n)
var num = ((ann * s) + (dp * n)) * d
var den = ((ann - 1) * d) + ((n + 1) * dp)
var dnew = num / den
return dnew as bytes
"
    .to_string()
}

#[test]
fn g10_curve_getd_ab() {
    let _g = algo_lock();
    let body = curve_getd_fitsh();
    let ok_cases: [(u64, u64, u64); 5] = [
        (1_000_000, 1_000_000, 2_000_000),
        (1_000_000, 999_999, 1_999_999),
        (1_234_567, 7_654_321, 8_841_673),
        (1, 2_000_000, 1_333_423),
        (1_999_999, 1_999_999, 3_999_998),
    ];
    for (x, y, want) in ok_cases {
        let input = be_wire(&[x, y]);
        let out = harness::assert3(&body, &input, None);
        assert_eq!(
            out,
            Obs::Ok(want.to_be_bytes().to_vec()),
            "curve_getd pin drifted: x={x} y={y}"
        );
    }

    let input = be_wire(&[0, 1_000_000]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "curve x=0 should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "curve div-zero consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:div-zero-90", "g10.curve.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:DIV:ImcRemap",
        "op:SUB:ImcRemap",
        "op:BYTE:ImcRemap",
    ] {
        census::record_case(t, "g10.curve");
    }
}

fn pos_hash_fitsh() -> String {
    "var h = 0u64
var i = 0u64
while i < size(data) {
    h = (h % 1000000007) * 131 + byte(data, i)
    i += 1
}
return h as bytes
"
    .to_string()
}

#[test]
fn g10_pos_polyhash_ab() {
    let _g = algo_lock();
    let body = pos_hash_fitsh();
    let cases: [(&str, &[u8], u64); 4] = [
        ("empty", &[], 0),
        ("abc", b"abc", 1_677_554),
        ("0..8", &[0, 1, 2, 3, 4, 5, 6, 7], 22_964_666_545),
        ("ff*16", &[0xffu8; 16], 81_387_515_064),
    ];
    for (name, msg, want) in cases {
        let out = harness::assert3(&body, msg, None);
        assert_eq!(
            out,
            Obs::Ok(want.to_be_bytes().to_vec()),
            "pos hash pin drifted: {name}"
        );
    }
    for t in [
        "op:MOD:ImcRemap",
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g10.pos_hash");
    }
}

#[test]
fn g10_body_size_ledger() {
    let sha = sha256_r4_fitsh();
    let kec = keccak_r1_fitsh();
    assert!(sha.len() <= 4096, "sha256 body {} > 4096", sha.len());
    assert!(kec.len() <= 4096, "keccak body {} > 4096", kec.len());
    assert!(
        SCORE_SUM_FITSH.len() > 4096,
        "score_sum expected over-limit (documented waiver)"
    );
    eprintln!(
        "g10 body sizes: sha256_r4={}B keccak_r1={}B score_sum={}B (documented waiver >4KB, container {}B) settle={}B",
        sha.len(),
        kec.len(),
        SCORE_SUM_FITSH.len(),
        3080,
        settle_fitsh().len()
    );
}

#[test]
fn g10_fullnode_mod_pow2_bug_candidate() {
    let body = "var m = 10000000000u64\nvar n = m % 4294967296u64\nreturn n as bytes\n";

    let expected = vec![0x00, 0x00, 0x00, 0x00, 0x54, 0x0B, 0xE4, 0x00];
    harness::fitsh_hvm_obs(body, "run", &[]);
    let out = harness::fitsh_rv64_obs(body, &[]);
    match out {
        Obs::Ok(b) => {
            assert!(
                b.len() <= 4 || b.iter().take(b.len().saturating_sub(4)).all(|&x| x == 0),
                "m % 2^32 returned {} (>= 2^32, mathematically impossible for unsigned mod)",
                hex::encode(&b)
            );
            let a = harness::fitsh_hvm_obs(body, "run", &[]);
            assert_eq!(a, Obs::Ok(b.clone()), "A vs B mod-pow2 divergence");
            assert_eq!(b, expected, "masked value 1410065408 (BE)");
        }
        Obs::Trap(t) => panic!("mod repro trapped unexpectedly: {t}"),
    }
}
