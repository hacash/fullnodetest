//! RLY. Permission gates are evaluated inside a live two-sided payment.
use super::*;
use vmwire::rt::Bytecode::*;

fn run(w: &World, r: &Row) {
    let parent = w.c(3);
    let a = w.a(4);
    let (stage, effect, body, policy) = (r[1], r[2], r[3], r[4]);
    let ping = bc![POP, PFALSE, RET];
    let b = functions(
        image(vec![]),
        vec![user(2, vec![], Some(ValueTy::Bool), ping.clone())],
    );
    let mut probe = if stage == "ROOT" { vec![] } else { bc![POP] };
    match body {
        "PASS" => probe.extend(bc![PFALSE, RET]),
        "STOP" => probe.extend(bc![PTRUE, RET]),
        "HEIGHT" => {
            probe.extend(bc![ACTENV, 1]);
            probe.extend(literal(&H.to_be_bytes()));
            probe.extend(bc![CU64, NEQ, RET]);
        }
        "SEND" => {
            probe.extend(inline(addr(&w.i), 3));
            probe.extend(bc![PFALSE, RET]);
        }
        "XV" | "XE" | "UE" => {
            let flags = match body {
                "XV" => 12,
                "XE" => 4,
                _ => 5,
            };
            probe.extend(bc![
                PNIL,
                CALL,
                flags,
                if stage == "ROOT" { 2 } else { 0 },
                0,
                0,
                0,
                2,
                RET
            ]);
        }
        _ => unreachable!(),
    }
    let mut lib = functions(
        image(vec![]),
        vec![user(
            1,
            vec![],
            Some(ValueTy::Bool),
            if stage == "ROOT" {
                bc![POP, PFALSE, RET]
            } else {
                probe.clone()
            },
        )],
    );
    lib.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    let decision = |location: &str| {
        if location != stage {
            return bc![END];
        }
        let mut code = match location {
            "ROOT" => return probe.clone(),
            "TAIL" => return bc![PNIL, CODE_CALL, 1, 0, 0, 0, 1],
            _ => {
                let mode = match effect {
                    "Edit" => 0,
                    "View" => 8,
                    "Pure" => 16,
                    _ => unreachable!(),
                };
                let (tag, n) = if location == "AFTER" { (4, 1) } else { (5, 0) };
                bc![PNIL, CALL, mode + tag, n, 0, 0, 0, 1]
            }
        };
        if policy == "ignore" {
            code.extend(bc![POP, END]);
        } else {
            code.extend(bc![RET]);
        }
        code
    };
    let lock = [verify_lock(a, 2 * HAC), bc![POP], decision("LOCK")].concat();
    let (s, proof) = proof_with(&lock, &[w.c(2)], 0xaa);
    let payable = [
        require_item(0, address_literal(s)),
        require_item(1, literal(&zhu(2 * HAC).encode())),
        bc![POP, PU8, b'k', P1, SPUT, PNIL, NTCTL, 1, POP],
        decision("HOOK"),
    ]
    .concat();
    let deferred = [bc![PU8, b'z', P2, SPUT], decision("FINAL")].concat();
    let mut u = image(vec![(50, deferred.clone()), (65, payable.clone())]);
    u.library = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
    let mut child = image(vec![]);
    child.inherit = ContractAddrListW1::from(vec![parent, w.c(2), w.c(1)]).unwrap();
    let start = fund(
        &w.setup(&[b, lib, u, child], &[w.setup_tx(0, vec![pay(s, 9 * HAC)])]),
        w.p,
        100 * HAC,
    );
    let end = match stage {
        "ROOT" | "TAIL" | "AFTER" => decision(stage),
        _ => bc![END],
    };
    let program = [send(s, a, 2 * HAC), end].concat();
    let tx = signed(
        3,
        &[&w.sponsor],
        &[w.p, w.a(2), w.a(1)],
        zhu(FEE),
        99,
        NOW - 20,
        vec![proof, one(vec![maincall(program), pay(w.o, 1)])],
    );
    let stop = match r[12] {
        "late refusal" => "D.true",
        "fallback" => "-",
        s => s,
    };
    let mut bill = Bill::subtotal(stop, -((num(r[25]) + num(r[26])) as i64))
        .selected(if r[12] == "fallback" { "02" } else { "01" });
    bill.cost[2] = num(r[19]) as i64;
    bill.cost[3] = num(r[20]) as i64 * 40;
    let (after, logs) = w.run(&start, &[tx], &[bill]);
    let t = &logs[0];
    let count = |code: &[u8]| t.frames.iter().filter(|f| f.code == code).count() as u64;
    assert_eq!(count(&lock), num(r[15]));
    proof_fields(
        t.frames.iter().find(|f| f.code == lock).unwrap(),
        a,
        2 * HAC,
    );
    assert_eq!(count(&payable), num(r[16]));
    assert_eq!(ctl(t, 1).count() as u64, num(r[17]));
    assert_eq!(count(&deferred), num(r[18]));
    if stage != "ROOT" {
        assert_eq!(count(&probe), 1);
    }
    if matches!(body, "UE" | "XE" | "XV") {
        assert_eq!(count(&ping), u64::from(stop == "-"));
    }
    let dispatched = sites(t, ACTION as u8)
        .filter(|(f, site)| f.code[site.pc + 1] == 1 && site.resumed.is_some())
        .count();
    assert_eq!(dispatched as u64, num(r[14]));
    assert_eq!(zbal(&after, s), num(r[21]) * HAC);
    assert_eq!(zbal(&after, a), num(r[22]) * HAC);
    assert_eq!(zbal(&after, w.o), num(r[25]));
    assert_eq!(zbal(&after, addr(&w.i)), num(r[26]));
    for c in 1..=3 {
        state_is(&after, w.c(c), &[]);
    }
    if r[23] == "∅" {
        state_is(&after, w.c(4), &[]);
    } else {
        state_is(
            &after,
            w.c(4),
            &[(b'k', Value::U8(1)), (b'z', Value::U8(2))],
        );
    }
}

#[test]
fn rly_gate_matrix() {
    let w = World::new("relay");
    placements(
        "RLY",
        table(include_str!("../../../semantics/hvm/relay.tsv")),
        |r, _| run(&w, r),
    );
}
