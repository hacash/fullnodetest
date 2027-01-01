//! The unchanged deployments expose five raw keys each. Compare the values
//! inside a public call, then negate each clause in turn on a separate fork.
use super::*;

fn assert_views(w: &World, r: &Row) {
    let l = functions(image(vec![]), methods(4, step(r)));
    let mut a = functions(
        image(vec![(50, deferred(r)), (65, pay(r))]),
        methods(3, stage(r)),
    );
    a.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    assert!(a.size() <= 2048 && l.size() <= 2048);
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
    let bill = Bill::subtotal(stop, -((num(r[27]) * HAC) as i64)).selected(r[21]);
    let (head, _) = w.run(&start, &[tx], &[bill]);
    let mut text = r[28..33].join("");
    text.push_str(".....");
    let actual = text.bytes().map(decoded).collect::<Vec<_>>();
    for wrong in std::iter::once(None).chain((0..10).map(Some)) {
        let mut code = bc![PTRUE];
        for (i, v) in text.bytes().enumerate() {
            code.extend(bc![
                PBUF,
                1,
                KEYS[i % 5],
                CALLEXTVIEW,
                i / 5 + 1,
                0,
                0,
                0,
                2
            ]);
            code.extend(match v {
                b'.' => bc![TNIL],
                b't' => bc![PTRUE, EQ],
                b'f' => bc![PFALSE, EQ],
                b'e' | b'x' | b'y' => bc![PBUF, 1, v, EQ],
                _ => unreachable!(),
            });
            if wrong == Some(i) {
                code.push(NOT as u8);
            }
            code.push(AND as u8);
        }
        code.extend(bc![NOT, RET]);
        let probe = signed(
            3,
            &[&w.sponsor],
            &table,
            zhu(FEE),
            99,
            NOW - 1,
            vec![maincall(code)],
        );
        let stop = if wrong.is_some() { "M.true" } else { "-" };
        let (end, logs) = w.run(&head, &[probe], &[Bill::subtotal(stop, 0)]);
        let observed = sites(&logs[0], CALLEXTVIEW as u8)
            .map(|(_, s)| reply(s).unwrap().clone())
            .collect::<Vec<_>>();
        assert_eq!(observed, actual);
        w.status(&end, &[]);
        state_is(&end, w.c(2), &status(KEYS, &text[..5]));
    }
}

#[test]
fn signed_origin_bnd_views() {
    let w = World::new("bindings");
    let schedules = table(include_str!("../../../semantics/hvm/bindings.tsv"));
    for c in cases("BND") {
        verify(&format!("ORIGIN.NEXT.{}", c[0]), "BLOCK", || {
            let r = schedules.iter().find(|t| c[15].starts_with(t[0])).unwrap();
            assert_views(&w, r);
        });
    }
    finish();
}
