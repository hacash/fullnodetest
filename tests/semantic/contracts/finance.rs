use super::*;
use protocol::{guard::BalanceFloor, transfer::TransferHacTo};

fn credit(to: Address, n: u64) -> Action {
    Action::TransferHacTo(TransferHacTo::new(to.into(), zhu(n)))
}
fn constant(n: u8, wide: bool) -> Vec<u8> {
    let mut v = bc![PU8, n];
    if wide {
        v.push(CU64 as u8);
    }
    v
}
fn verify_finance(f: &Fixture, r: &Row) {
    let b = addr(&f.other);
    let beneficiary = f.bystander();
    let sponsor = account("independent financial witness");
    let base = fund(
        &fund(&f.chain.parent(810_001), f.p, 1_000_000_000),
        addr(&sponsor),
        100_000_000,
    );
    let wide = r[3] == "u64_mad";
    let opcode = match r[1] {
        "FIN2" => FIN2,
        "FIN3" => FIN3,
        "FIN4" => FIN4,
        "FINP3" => FINP3,
        "FINP4" => FINP4,
        "FINPOW3" => FINPOW3,
        _ => unreachable!(),
    };
    let mut expr = r[6]
        .split(',')
        .flat_map(|n| constant(num(n), wide))
        .collect::<Vec<_>>();
    expr.extend(bc![opcode, num::<u8>(r[2])]);
    let predicate = matches!(opcode, FINP3 | FINP4);
    let mut body = expr.clone();
    if predicate {
        assert_eq!(r[9], "true");
        body.push(NOT as u8);
    } else {
        body.extend(constant(num(r[9]), wide));
        body.push(GT as u8);
    }
    body.push(RET as u8);
    let fault = r[10] == "FAULT";
    let mut bill = Bill(48, 0);
    bill.add(if fault { &expr } else { &body });
    if opcode == FINPOW3 {
        let exp = num::<u8>(r[6].split(',').nth(1).unwrap());
        if exp != 0 {
            bill.0 += 1 + 8 * i64::from(u8::BITS - exp.leading_zeros());
        }
    }
    let paid_b = num::<u64>(r[12]);
    let paid_f = num::<u64>(r[13]);
    let want = Prediction::new(
        bill.price(0, num(r[14])),
        if fault { "error:Arithmetic" } else { "-" },
    )
    .movement(-((paid_b + paid_f) as i64));
    let tx = signed(
        3,
        &[&f.payer],
        &[],
        zhu(10_000),
        99,
        NOW - 600,
        vec![
            credit(b, 7),
            s11(vec![main_raw(body), credit(beneficiary, 11)]),
        ],
    );
    let out = run(f, &base, &[tx], "", &[want], true);
    assert_eq!(out.kept == 1, r[11] == "ACCEPT");
    assert_eq!(
        [zbal(&out.snap, b), zbal(&out.snap, beneficiary)],
        [paid_b, paid_f]
    );
    if fault {
        assert_eq!(r[8], "Arithmetic");
        let control = signed(
            3,
            &[&f.payer],
            &[],
            zhu(10_000),
            99,
            NOW - 599,
            vec![credit(b, 7)],
        );
        let restored = run(
            f,
            &base,
            &[control],
            "",
            &[Prediction::new([0; 4], "-").movement(-7)],
            true,
        );
        assert_eq!(zbal(&restored.snap, b), 7);
        return;
    }
    let refusal = r[10] == "FALLBACK";
    assert_eq!(
        out.reports[0].frames[0].returned,
        Some(Value::Bool(refusal))
    );
    let (ty, expected) = r[8].strip_suffix(')').unwrap().split_once('(').unwrap();
    let (kind, value) = match ty {
        "U8" => (ValueTy::U8, constant(num(expected), false)),
        "U64" => (ValueTy::U64, constant(num(expected), true)),
        "Bool" => (
            ValueTy::Bool,
            bc![if num::<bool>(expected) { PTRUE } else { PFALSE }],
        ),
        _ => unreachable!(),
    };
    // Independently check the width and exact result, then prove every
    // positive entitlement from the committed snapshot using a fresh signer.
    let mut probe = expr;
    probe.extend(bc![DUP, TIS, kind, AST]);
    probe.extend(value);
    probe.extend(bc![EQ, AST, END]);
    let mut guards = vec![];
    for (who, amount) in [(b, paid_b), (beneficiary, paid_f)] {
        if amount > 0 {
            guards.push(Action::BalanceFloor(BalanceFloor::new(
                who.into(),
                zhu(amount),
                0.into(),
                Default::default(),
            )));
        }
    }
    guards.push(main_raw(probe));
    let check = signed(3, &[&sponsor], &[], zhu(10_000), 99, NOW - 598, guards);
    let snap = f.chain.block(&out.snap, &[check]).unwrap();
    assert_eq!([zbal(&snap, b), zbal(&snap, beneficiary)], [paid_b, paid_f]);
}
#[test]
fn financial_predicates() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/catalog/finance.tsv"));
    assert_eq!(table.len(), 65);
    for row in &table {
        verify(row[0], "BLOCK", || verify_finance(&f, row));
    }
    finish();
}
