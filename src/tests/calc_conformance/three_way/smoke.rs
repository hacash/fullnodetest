use super::census;
use super::harness::{self, Obs};

#[test]
fn smoke_arith_op_three_way() {
    const BODY: &str = "var s = byte(data, 0) * 3 + byte(data, 1)\nreturn s as bytes";
    let input = [7u8, 9];

    harness::assert3(BODY, &input, None);

    let a = harness::fitsh_hvm_obs(BODY, "run", &input);
    assert_eq!(a, Obs::Ok(vec![30]), "A output drifted");
    let b = harness::fitsh_rv64_obs(BODY, &input);
    assert_eq!(b, Obs::Ok(vec![30]), "B output drifted");

    census::record_case("op:BYTE:ImcRemap", "smoke.arith");
    census::record_case("op:MUL:ImcRemap", "smoke.arith");
    census::record_case("op:ADD:ImcRemap", "smoke.arith");
    census::record_case("op:CU64:ImcRemap", "smoke.arith");
}

#[test]
fn smoke_divzero_trap_three_way() {
    const BODY: &str =
        "var d = byte(data, 1) - byte(data, 1)\nvar z = byte(data, 0) / d\nreturn z as bytes";
    let input = [5u8, 9];

    harness::assert3(BODY, &input, None);

    let a = harness::fitsh_hvm_obs(BODY, "run", &input);
    let b = harness::fitsh_rv64_obs(BODY, &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "A div-zero trap code drifted: {}",
        a.repr()
    );
    assert_eq!(
        b,
        Obs::Trap(155),
        "B div-zero chain surface drifted: {} (expect CalcTrap(155) wrap)",
        b.repr()
    );

    census::record_case("g:div-zero-90", "smoke.divzero");
    census::record_case("op:SUB:ImcRemap", "smoke.divzero");
    census::record_case("op:DIV:ImcRemap", "smoke.divzero");
}

#[test]
fn smoke_median_true_three_way() {
    let elf = harness::workload_elf("median.elf");
    let body = median_fitsh();
    let input = [0u8];

    let out = harness::assert3(&body, &input, Some(&elf));
    assert_eq!(
        out,
        Obs::Ok(hex_bytes("6ef372fe94f82a3c")),
        "median pin regressed"
    );

    census::record_case("op:LT:ImcRemap", "smoke.median");
    census::record_case("op:PUT:ImcRemap", "smoke.median");
    census::record_case("op:GET:ImcRemap", "smoke.median");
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

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
