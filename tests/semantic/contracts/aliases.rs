use super::*;

fn two(id: u8, body: Vec<u8>) -> ContractUserFunc {
    let mut fun = u(id, true, body);
    fun.pmdf =
        FuncArgvTypes::from_types(Some(ValueTy::U8), vec![ValueTy::Compo, ValueTy::Compo]).unwrap();
    fun
}
fn handles(r: &Row) -> Vec<u8> {
    let mut b = bc![ALLOC, 3, P2, P1, PACKLIST, PUT, 0, GET0];
    if matches!(r[1], "oy/x" | "o/xy" | "o/x/y") {
        b.push(CLONE as u8);
    }
    b.extend(bc![PUT, 1]);
    b.push(if r[1] == "o/xy" { GET1 } else { GET0 } as u8);
    if matches!(r[1], "ox/y" | "o/x/y") {
        b.push(CLONE as u8);
    }
    b.extend(bc![PUT, 2, GET1, GET2, P2, PACKTUPLE]);
    b.extend(match r[4] {
        "SELF" => bc![CALLSELFPURE, 0, 0, 0, 1],
        "USE" => bc![CALLUSEPURE, 0, 0, 0, 0, 1],
        "EXT" => bc![CALL, 20, 0, 0, 0, 0, 1],
        "TAIL" => bc![CALLSELFPURE, 0, 0, 0, 2],
        _ => unreachable!(),
    });
    b
}
fn check_alias(f: &Fixture, r: &Row) {
    let a = f.c(2);
    let g = num::<u8>(r[3]);
    let mut mutate = Vec::new();
    for v in r[2].bytes() {
        if v == b'X' {
            mutate.extend(bc![DUP, P0, ITEMGET, P3, APPEND, POP]);
        } else {
            mutate.extend(bc![DUP, P1, ITEMGET, PU8, 4, APPEND, POP]);
        }
    }
    mutate.extend(bc![P0, RET]);
    let tail = bc![CODE_CALL, 0, 0, 0, 0, 1];
    let mut body = handles(r);
    let mut resume = bc![POP, PU8, b'k'];
    for get in [GET0, GET1, GET2] {
        resume.extend(bc![get, LENGTH, CU8, get, DUP, LENGTH, P1, SUB, ITEMGET]);
    }
    resume.extend(bc![
        JOIN, 6, SPUT, GET0, DUP, LENGTH, P1, SUB, ITEMGET, PU8, g, NEQ, RET
    ]);
    let mut bill = Bill(num(r[15]), 0);
    bill.add(&body);
    body.extend(&resume);
    let denied = r[9] == "call denied";
    if !denied {
        bill.add(&resume);
        bill.add(&mutate);
        if r[4] == "TAIL" {
            bill.add(&tail);
        }
    }
    let fun = two(1, mutate);
    let lib = image(
        &[],
        &[],
        vec![hook(0, bc![PU8, b'k', PU8, 77, SPUT, END])],
        vec![fun.clone()],
    );
    let mut hooks = Vec::new();
    let mut funcs = vec![fun, two(2, tail)];
    let main = match r[5] {
        "DIRECT" => {
            funcs.push(vote(3, body));
            bc![P1, CALLEXT, 1, 0, 0, 0, 3, RET]
        }
        site => {
            if site == "NOW" {
                hooks.push(hook(65, body));
            } else {
                let defer = bc![PNIL, NTCTL, 1, POP, END];
                bill.add(&defer);
                hooks.extend([hook(50, body), hook(65, defer)]);
            }
            payment_body(None, a.to_addr(), 3)
        }
    };
    let target = image(&[], &[f.c(1)], hooks, funcs);
    let parent = fund(
        &f.setup(&[lib.clone(), target.clone()], &[]),
        f.p,
        10_000_000_000,
    );
    bill.1 += load(&target);
    if !denied && r[4] != "SELF" {
        bill.1 += load(&lib);
    }
    bill.add(if r[5] == "NOW" && (denied || r[9] == "refusal") {
        &main[..main.len() - 1]
    } else {
        &main
    });
    let tx = f.tx(700, 99, a, vec![s11(vec![main_raw(main), fallback(f)])]);
    let stop = match r[9] {
        "call denied" => "CallInAbst",
        "cleanup miss" => "Deferred",
        _ => "-",
    };
    let cash = num::<i64>(r[13]) * 100_000_000;
    let fee = num::<i64>(r[14]);
    let p = Prediction::new(bill.price(num(r[18]), num(r[16])), stop).movement(-cash - fee);
    assert_eq!(
        num::<u64>(r[17]),
        16 + 8 * num::<u64>(r[6]) + if denied { 0 } else { 136 }
    );
    let out = run(f, &parent, &[tx], "", &[p], true);
    let rep = &out.reports[0];
    if denied {
        assert!(sites(rep, SPUT).is_empty());
    } else {
        let bytes = Value::Bytes(hex::decode(r[7]).unwrap());
        assert_eq!(writes(rep), vec![(b'k', bytes)]);
        assert!(
            rep.frames
                .iter()
                .any(|fr| fr.returned == Some(Value::Bool(r[8] == "true")))
        );
        assert_eq!(sites(rep, CODE_CALL).len(), usize::from(r[4] == "TAIL"));
    }
    let vals = if r[11] == "∅" {
        vec![]
    } else {
        vec![(b'k', Value::Bytes(hex::decode(r[11]).unwrap()))]
    };
    check_record(&out.snap, a, &target, &vals, cash as u64);
    check_record(&out.snap, f.c(1), &lib, &[(b'k', Value::U8(77))], 0);
    assert_eq!(zbal(&out.snap, addr(&f.other)), fee as u64);
}

#[test]
fn sharing() {
    let f = Fixture::new();
    let entries = rows(include_str!("../../../semantics/hvm/aliases.tsv"));
    let primary = cases("ALS");
    assert_eq!((primary.len(), entries.len()), (51, 240));
    for r in &entries {
        let main = primary.iter().find(|c| c[15].starts_with(r[0]));
        projection(main, r[0], || {
            if let Some(c) = main {
                assert_eq!(c[8], r[10]);
            }
            check_alias(&f, r);
        });
    }
    finish();
}
