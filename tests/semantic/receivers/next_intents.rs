//! INT continuations live inside the same transaction. Repeat the complete
//! action list under a fresh signature on the surviving head to test resetting.
use super::*;
use vmwire::rt::IntentId;

fn render(v: &Scalar) -> Json {
    use Scalar::*;
    match v {
        Handle(h) => json!(["id", h.downcast_ref::<IntentId>().unwrap().0]),
        Compo(buf) => buf
            .with_list(|xs| Ok(Json::Array(xs.iter().map(render).collect())))
            .unwrap(),
        Tuple(t) => Json::Array(t.as_slice().iter().map(render).collect()),
        Address(a) => json!(hex::encode(a.as_ref())),
        Bytes(b) => json!(["bytes", hex::encode(b)]),
        _ => json!(format!("{v:?}")),
    }
}

fn tape(c: &Source, opening: &Snap, txs: &[Tx], scope: &str) -> (Json, Vec<i64>) {
    let t = meter::trace(&c.chain, opening, txs, 0);
    let mut data = vec![];
    for (i, f) in t.frames.iter().enumerate() {
        for s in &f.sites {
            let op = f.code[s.pc];
            let label = if op == NTCTL as u8 {
                format!("N{}", f.code[s.pc + 1])
            } else if let Some(what) = [GGET, MGET, MTAKE, SGET, SNEW, SDEL, NTENV, ACTION]
                .into_iter()
                .find(|a| *a as u8 == op)
            {
                format!("{what:?}")
            } else {
                continue;
            };
            let v = s.resumed.as_ref().and_then(|x| x.last()).map(render);
            let input = if op == NTCTL as u8 && matches!(f.code[s.pc + 1], 1 | 21 | 23 | 24) {
                s.operands.last().map(render)
            } else {
                None
            };
            data.push((s.ordinal, json!([label, i, s.ordinal, v, input])));
        }
    }
    data.sort_by_key(|v| v.0);
    let events = Json::Array(data.into_iter().map(|x| x.1).collect());
    let error = t.error.map(|e| e.msg);
    let frame_args: Vec<_> = t.frames.iter().map(|f| f.initial.len()).collect();
    record(
        "TRACE",
        json!({"scope":scope,"events":events,"cost":t.cost,"error":error,"frames":frame_args}),
    );
    if c.tag == "INT" {
        assert!(error.is_none());
        check(c.n, &events, frame_args.len());
    }
    (events, t.cost.to_vec())
}

fn select<'a>(events: &'a Json, op: &str) -> impl Iterator<Item = &'a Json> {
    let op = op.to_string();
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(move |v| v[0] == op)
}

fn check(n: u8, x: &Json, count: usize) {
    let seen = |op: &str| select(x, op).map(|ev| ev[3].clone()).collect::<Vec<_>>();
    let last = |op: &str| seen(op).pop().unwrap();
    let kind = json!(["bytes", "78"]);
    match n {
        1 => {
            assert_eq!(last("N55"), "U8(7)");
            assert_eq!(last("N31"), "Bool(true)");
        }
        3 => {
            assert_eq!(last("N60"), "U8(1)");
            assert_eq!(last("N38"), "Nil");
        }
        5 => assert_eq!(last("N28"), kind),
        8 => assert_eq!(last("N38"), "U8(3)"),
        11 => {
            assert_eq!(last("N33"), "U64(0)");
            assert_eq!(last("N27"), "Bool(true)");
        }
        12 => assert_eq!(last("N55"), "U16(255)"),
        15 => assert_eq!(last("N46"), "Bool(true)"),
        16 => assert_eq!(last("N37"), json!(["Nil", [["bytes", "63"]]])),
        17 => {
            assert_eq!(last("GGET"), "Nil");
            assert_eq!(last("MGET"), "U8(5)");
        }
        19 => assert_eq!(seen("MGET"), ["U8(2)", "U8(3)", "Nil"]),
        22 => assert_eq!(last("MGET"), "Nil"),
        31 => assert_eq!(last("N28"), kind),
        32 => {
            assert_eq!(last("N60"), "U8(7)");
            assert_eq!(last("N26"), "Bool(true)");
        }
        33 => {
            assert_eq!(count, 2);
            assert_eq!(seen("N1"), ["Nil"]);
            assert_eq!(select(x, "N1").next().unwrap()[4], json!(["id", 1]));
            assert_eq!(seen("N26"), ["Bool(true)"]);
        }
        37 => {
            assert_eq!(seen("N26"), ["Bool(true)", "Bool(false)"]);
            assert_eq!(last("N28"), kind);
        }
        _ => unreachable!(),
    }
}

pub(super) fn execute(c: &Source) {
    let old = &c.txs[0];
    assert_eq!(c.txs.len(), 1);
    let fresh = signed(
        3,
        &[&c.payer],
        &old.tx().addrs(),
        zhu(FEE),
        99,
        NOW - 4,
        old.tx().actions().to_vec(),
    );
    assert_ne!(fresh.id(), old.id());
    assert_eq!(old.tx().ty(), fresh.tx().ty());
    let action_bytes = |t: &Tx| {
        t.tx()
            .actions()
            .iter()
            .map(|a| a.encode())
            .collect::<Vec<_>>()
    };
    assert_eq!(action_bytes(old), action_bytes(&fresh));
    let txs = &[fresh];
    let child = c.chain.block(&c.tip, txs).unwrap();
    assert_eq!(child.bind().height, H + 1);
    let original = tape(c, &c.start, &c.txs, "original");
    let next = tape(c, &c.tip, txs, "renewed");
    assert_eq!(original, next);
}

fn comparison(n: u8) -> Option<u8> {
    Some(match n {
        3 => 1,
        11 => 10,
        15 => 11,
        27 => 26,
        28 => 29,
        29 => 25,
        34 | 39 => 33,
        48 => 49,
        50 => 48,
        55 => 54,
        _ => return None,
    })
}

pub(super) fn cbk(c: &Source, packets: &Map) {
    // Existing B.Payable loads k before adding the paid amount. This reads
    // the original status through unchanged code even without a getter.
    if matches!(c.n, 2 | 3 | 4 | 8) {
        let b = c.a(2);
        let tx = signed(
            3,
            &[&c.payer],
            &[],
            zhu(FEE),
            99,
            NOW - 7,
            vec![Act::TransferHacTo(protocol::transfer::TransferHacTo::new(
                b.into(),
                zhu(HAC),
            ))],
        );
        let txs = &[tx];
        let after = c.chain.block(&c.tip, txs).unwrap();
        assert_eq!(zbal(&after, b), zbal(&c.tip, b) + HAC);
        let (events, _) = tape(c, &c.tip, txs, "increment");
        let reads: Vec<_> = select(&events, "SGET").collect();
        assert_eq!(reads.len(), 1);
        assert_eq!(
            reads[0][3],
            match c.n {
                3 => "U8(5)",
                4 => "U8(3)",
                _ => "Nil",
            }
        );
    }
    if matches!(
        c.n,
        18 | 24 | 27 | 28 | 29 | 39 | 40 | 44 | 46 | 47 | 48 | 49 | 50
    ) {
        let (events, _) = tape(c, &c.start, &c.txs, "original");
        if matches!(c.n, 18 | 24) {
            let a = hex::encode(c.a(1).as_ref());
            let b = hex::encode(c.a(2).as_ref());
            let owners = select(&events, "NTENV")
                .map(|x| x[3].clone())
                .collect::<Vec<_>>();
            assert_eq!(
                owners,
                if c.n == 18 {
                    [a.clone(), b, a]
                } else {
                    [b.clone(), a, b]
                }
            );
        }
    }
    let Some(other) = comparison(c.n) else { return };
    let id = format!("CBK-{other:03}");
    let (_, b) = focal(&packets[&id]);
    let alternate = decode(&c.chain, b);
    let (parent, mut expected) =
        input::restore(&c.chain, b, alternate.block().header.prev_hash, None);
    let same = publication::materialize(&c.start) == expected;
    assert_eq!(same, !matches!(c.n, 27 | 28 | 29 | 48));
    let before = if same { &c.start } else { &parent };
    let txs = if same {
        &alternate.block().txs[1..]
    } else {
        &c.txs[..]
    };
    let candidate = c.chain.candidate(before, txs);
    record(
        "SIBLING",
        json!({"to":id,"same_opening":same,"original_tx":!same}),
    );
    let result = c.chain.run(before, &candidate);
    if b["outcome"] == "REJECT" {
        let stop = result.err().expect("expected comparison refusal");
        assert!(
            b["error"]
                .as_str()
                .unwrap()
                .contains(&format!("msg: {stop:?},"))
        );
    } else {
        let material = publication::materialize(&result.unwrap().snapshot);
        input::project(b, &mut expected);
        if c.n == 48 {
            // CBK-049 drops the outer fallback wrapper. Here the retained
            // original actions still have it and therefore pay their own AST fee.
            assert!(material.keys().all(|key| key[0] != 205));
            for (k, v) in &expected {
                if k.starts_with(&[11, 1]) || k.starts_with(&[11, 5]) {
                    assert_eq!(material.get(k), Some(v));
                }
            }
        } else {
            assert_eq!(candidate.bytes(), alternate.bytes());
            assert_eq!(material, expected);
        }
    }
    tape(c, before, txs, "sibling");
}
