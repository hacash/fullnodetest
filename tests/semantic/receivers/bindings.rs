//! BND. The Use and CODE_CALL programs have the same visible selector.
//! Run unchanged raw bodies so the complete four-component bill is fixed.
use super::*;
use vmwire::rt::Bytecode::*;
const KEYS: &[u8] = b"hurab";

fn mark(k: u8) -> Vec<u8> {
    bc![PBUF, 1, k, PNIL, NTCTL, 26, SPUT]
}
fn push(k: u8) -> Vec<u8> {
    bc![PBUF, 1, k, NTCTL, 24, POP]
}
fn ctl0(n: u8) -> Vec<u8> {
    bc![PNIL, NTCTL, n, POP]
}
fn pay(r: &Row) -> Vec<u8> {
    let mut body = bc![POP, PNIL, CALLSELF, 0, 0, 0, 3, POP];
    body.extend(mark(b'r'));
    if r[5] == "ForceX" {
        body.extend(push(b'x'));
    }
    body.extend(ctl0(if r[5] == "Nil" { 1 } else { 2 }));
    body.push(END as u8);
    body
}
fn stage(r: &Row) -> Vec<u8> {
    let mut body = bc![POP];
    body.extend(push(b'y').repeat(num(r[2]) as usize));
    body.push(PNIL as u8);
    if r[3] == "Use" {
        body.extend(bc![CALL, 5, 0, 0, 0, 0, 4, POP]);
        body.extend(mark(b'u'));
        body.push(END as u8);
    } else {
        body.extend(bc![CODE_CALL, 0, 0, 0, 0, 4]);
    }
    body
}
fn step(r: &Row) -> Vec<u8> {
    let mut body = bc![POP];
    body.extend(mark(b'h'));
    match r[4] {
        "Hold" => (),
        "Pop" => body.extend(ctl0(25)),
        "PushX" => body.extend(push(b'x')),
        _ => unreachable!(),
    }
    body.extend(bc![
        PNIL, NTCTL, 26, BRS, 5, PNIL, NTCTL, 1, POP, END, PNIL, NTCTL, 2, POP, END
    ]);
    body
}
fn deferred(r: &Row) -> Vec<u8> {
    let write = |k, vote| {
        bc![
            PBUF, 1, k, PNIL, NTCTL, 26, BRS, 5, PBUF, 1, b'e', JMPS, 3, PNIL, NTCTL, 28, SPUT,
            vote, RET
        ]
    };
    let second = write(b'b', if r[6] == "Veto" { PTRUE } else { PFALSE });
    [
        bc![POP, PBUF, 1, b'a', SGET, TNIL, BRS, second.len()],
        second,
        write(b'a', PFALSE),
    ]
    .concat()
}
fn attempt(r: &Row, a: Address, n: u64) -> Act {
    let mut m = vec![];
    for (key, kind, index) in [("X", b'x', 1), ("Y", b'y', 1), ("F", b'x', 2)] {
        m.extend(bc![PBUF, 1, kind, CALLEXT, index, 0, 0, 0, 1]);
        if key == r[1] {
            m.extend(bc![NTCTL, 23]);
        }
        m.push(POP as u8);
    }
    if r[1] == "E" {
        m.extend(ctl0(23));
    }
    m.extend(inline(a, n * HAC));
    if r[1] != "N" {
        m.extend(ctl0(25));
    }
    m.extend(bc![
        if n == 2 && r[6] == "Retry" {
            PTRUE
        } else {
            PFALSE
        },
        RET
    ]);
    maincall(m)
}
fn methods(selector: u8, body: Vec<u8>) -> Vec<ContractUserFunc> {
    vec![
        user(1, vec![ValueTy::Bytes], None, bc![NTCTL, 21, RET]),
        user(2, vec![ValueTy::Bytes], None, bc![SGET, RET]),
        user(selector, vec![], None, body),
    ]
}
fn decoded(c: u8) -> Value {
    match c {
        b'.' => Value::Nil,
        b'f' => Value::Bool(false),
        b't' => Value::Bool(true),
        b'e' | b'x' | b'y' => Value::Bytes(vec![c]),
        _ => unreachable!(),
    }
}
fn status(keys: &[u8], s: &str) -> Vec<(u8, Value)> {
    assert_eq!(keys.len(), s.len());
    keys.iter()
        .copied()
        .zip(s.bytes())
        .filter(|(_, v)| *v != b'.')
        .map(|(k, v)| (k, decoded(v)))
        .collect()
}
fn local(t: &Report, r: &Row) {
    let count = num(r[16]) as usize;
    let creates = ctl(t, 21)
        .map(|s| intent_id(reply(s).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(creates, [1, 2, 3].repeat(count));
    let mut expected = status(b"hur", r[19]);
    if count == 2 {
        expected.extend_from_within(..);
    }
    expected.extend(status(b"ab", r[20]));
    assert_eq!(puts(t), expected);
    let read = reads(t);
    if r[18] == "-" {
        assert!(read.is_empty());
    } else {
        assert_eq!(
            read,
            [(b'a', Value::Nil), (b'a', decoded(r[20].as_bytes()[0]))]
        );
        assert_eq!(r[20].to_uppercase(), r[18]);
        assert_eq!(r[18].chars().rev().collect::<String>(), r[17]);
    }
    let sites_of = |op: vmwire::rt::Bytecode| sites(t, op as u8).count();
    assert_eq!(sites_of(ACTION), count);
    assert_eq!(sites_of(CALLSELF), count);
    assert_eq!(
        sites_of(if r[3] == "Use" { CALL } else { CODE_CALL }),
        count
    );
    let pushes = ctl(t, 24)
        .filter(|s| s.operands.last() == Some(&Value::Bytes(vec![b'y'])) && s.resumed.is_some())
        .count();
    assert_eq!(pushes, count * num(r[2]) as usize);
    let mut requests = String::new();
    for (frame, site) in sites(t, NTCTL as u8) {
        let kind = frame.code[site.pc + 1];
        if !matches!(kind, 1 | 2) || site.resumed.is_none() {
            continue;
        }
        let slot = if kind == 1 {
            "E"
        } else if frame.code == step(r) {
            r[10]
        } else {
            assert_eq!(frame.code, pay(r));
            r[13]
        };
        requests.push_str(slot);
    }
    assert_eq!(requests, r[17].trim_matches('-').repeat(count));
    let issued = ctl(t, 23)
        .map(|site| match site.operands.last().unwrap() {
            Value::Nil => "E",
            v => ["", "X", "Y", "F"][intent_id(v)],
        })
        .collect::<Vec<_>>();
    assert_eq!(issued.join(""), r[1].trim_matches('N').repeat(count));
    let before = if pushes == 0 { r[1] } else { "Y" };
    let locals = if r[3] == "Use" { 0 } else { pushes / count };
    assert_eq!(r[7], if r[3] == "Use" { before } else { r[1] });
    assert_eq!(r[8], locals.to_string());
    assert_eq!(r[9], before);
    let frame = t.frames.iter().find(|f| f.code == step(r)).unwrap();
    let controls = frame
        .sites
        .iter()
        .filter(|s| frame.code[s.pc] == NTCTL as u8)
        .map(|s| (frame.code[s.pc + 1], reply(s)))
        .collect::<Vec<_>>();
    assert_eq!(
        controls[0],
        (26, Some(&Value::Bool(!matches!(before, "N" | "E"))))
    );
    if matches!(r[14], "EmptyStack" | "BindDepth") {
        assert_eq!(
            controls.last(),
            Some(&(if r[14] == "EmptyStack" { 25 } else { 24 }, None))
        );
        assert_eq!(r[10..14], ["-"; 4]);
    } else {
        let (new, after) = match r[4] {
            "Hold" => (locals, before),
            "Pop" => (locals - 1, if locals == 1 { r[1] } else { "Y" }),
            "PushX" => (locals + 1, "X"),
            _ => unreachable!(),
        };
        assert_eq!(r[11], new.to_string());
        assert_eq!(r[10], after);
        assert_eq!(
            controls[controls.len() - 2],
            (26, Some(&Value::Bool(!matches!(after, "N" | "E"))))
        );
        if r[14] != "Foreign1" {
            assert_eq!(r[12], r[1]);
            assert_eq!(
                r[13],
                match r[5] {
                    "ForceX" => "X",
                    "Nil" => "E",
                    _ => r[1],
                }
            );
        }
    }
    if r[21] != "-" {
        let votes = t
            .frames
            .iter()
            .filter(|f| {
                f.code.contains(&(ACTION as u8))
                    && f.sites.iter().any(|s| f.code[s.pc] == ACTION as u8)
            })
            .map(|f| f.returned.clone().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            votes,
            if r[21] == "02" {
                vec![Value::Bool(true), Value::Bool(false)]
            } else {
                vec![Value::Bool(false)]
            }
        );
    }
    note(format!(
        "issued {issued:?}, captured {requests}, provisional writes {expected:?}"
    ));
}
fn run(w: &World, r: &Row) {
    let l = functions(image(vec![]), methods(4, step(r)));
    let mut a = functions(
        image(vec![(50, deferred(r)), (65, pay(r))]),
        methods(3, stage(r)),
    );
    a.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    assert!(a.size() <= 2048 && l.size() <= 2048);
    let k = load(&a) + load(&l);
    let start = fund(&w.setup(&[l.clone(), a.clone()], &[]), w.p, 100 * HAC);
    let recipient = w.a(2);
    let table = [w.p, recipient, w.v];
    let tx = signed(
        3,
        &[&w.sponsor],
        &table,
        zhu(FEE),
        99,
        NOW - 30,
        vec![
            maincall(bc![END]),
            one(vec![attempt(r, recipient, 2), attempt(r, recipient, 3)]),
        ],
    );
    let stop = match r[14] {
        "-" => "-",
        "BindDepth" => "IntentBindDepth",
        "EmptyStack" => "IntentEmptyStack",
        "Veto2" => "D.true",
        _ => "DeferredError",
    };
    let mut bill = Bill::subtotal(stop, -((num(r[27]) * HAC) as i64)).selected(r[21]);
    bill.cost = vector(r, 22);
    bill.cost[1] += k as i64;
    assert_eq!(bill.gross(), num(r[26]) + k);
    assert_eq!(bill.accept(), r[15] == "ACCEPT");
    let (head, reps) = w.run(&start, &[tx], &[bill]);
    local(&reps[0], r);
    let text = r[28..33].join("");
    let published = status(KEYS, &text);
    state_is(&head, w.c(2), &published);
    w.status(&head, &[]);
    check_image(&head, w.c(2), &a);
    check_image(&head, w.c(1), &l);
    assert_eq!(zbal(&head, recipient), num(r[27]) * HAC);
    assert_eq!(zbal(&head, w.v), 0);
    let mut probe = vec![];
    for index in [1, 2] {
        for key in KEYS {
            probe.extend(bc![PBUF, 1, *key, CALLEXTVIEW, index, 0, 0, 0, 2, POP]);
        }
    }
    probe.push(END as u8);
    let check = signed(
        3,
        &[&w.sponsor],
        &table,
        zhu(FEE),
        99,
        NOW - 1,
        vec![maincall(probe)],
    );
    let (_, views) = w.run(&head, &[check], &[Bill::subtotal("-", 0)]);
    let expected = KEYS
        .iter()
        .copied()
        .cycle()
        .zip(text.bytes().chain(b".....".iter().copied()))
        .map(|(k, v)| (k, decoded(v)))
        .collect::<Vec<_>>();
    assert_eq!(reads(&views[0]), expected);
    assert_eq!(
        sites(&views[0], CALLEXTVIEW as u8)
            .map(|(_, s)| reply(s).cloned().unwrap())
            .collect::<Vec<_>>(),
        expected.into_iter().map(|(_, v)| v).collect::<Vec<_>>()
    );
}
#[test]
fn bnd_bindings() {
    let w = World::new("bindings");
    placements(
        "BND",
        table(include_str!("../../../semantics/hvm/bindings.tsv")),
        |r, _| run(&w, r),
    );
}

#[path = "signed_origin_bnd.rs"]
mod signed_origin_bnd;
