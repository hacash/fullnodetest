//! Distinguish a missing inscription response from a successful false comparison.
use super::*;
use base::corestate::{
    balance_key, diamond_key, diamond_name_key, diamond_owned_key, diamond_smelt_key,
};
use field::{
    Balance, DiamondInscript, DiamondName, DiamondNumber, DiamondNumberAuto, DiamondOwnedForm,
    DiamondSmelt, DiamondSto, Inscripts,
};

fn item(owner: Address, inscribed: bool) -> DiamondSto {
    let mut inscriptions = vec![];
    if inscribed {
        for content in [b"a".to_vec(), b"bc".to_vec()] {
            inscriptions.push(DiamondInscript {
                engraved_type: 0.into(),
                content: BytesW1::from(content).unwrap(),
            });
        }
    }
    DiamondSto {
        status: 1.into(),
        address: owner,
        prev_engraved_height: if inscribed { 800_000 } else { 0 }.into(),
        inscripts: Inscripts::from(inscriptions).unwrap(),
    }
}
fn setup(w: &World, p: DiamondName, q: DiamondName) -> Snap {
    let mut f = w.chain.parent(H).fork();
    for (name, serial, owner) in [(p, 1, w.p), (q, 2, w.o)] {
        let number = DiamondNumber::from(serial);
        let mut bal = Balance::hac(if owner == w.p {
            Amount::mei(1)
        } else {
            Amount::zero()
        });
        bal.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(1));
        let mut form = DiamondOwnedForm::default();
        form.push_one(&name).unwrap();
        let mint = DiamondSmelt {
            diamond: name,
            number,
            born_height: (serial as u64 * 5).into(),
            miner_address: owner,
            ..Default::default()
        };
        f.set(&balance_key(&owner), bal.encode());
        f.set(&diamond_owned_key(&owner), form.encode());
        f.set(&diamond_key(&name), item(owner, name == p).encode());
        f.set(&diamond_smelt_key(&name), mint.encode());
        f.set(&diamond_name_key(number), name.encode());
    }
    f.freeze().unwrap().0
}
fn literal(bytes: Vec<u8>) -> Vec<u8> {
    [vec![0x22, bytes.len() as u8], bytes].concat()
}
fn view(id: u8, query: Vec<u8>, cmp: Vec<u8>) -> Act {
    maincall([literal(query), vec![6, id], cmp, raw("a3ee")].concat())
}
fn env(id: u8, cmp: Vec<u8>) -> Act {
    maincall([vec![7, id], cmp, raw("a3ee")].concat())
}
fn title(row: &Row) {
    let (kind, mask) = row[5].split_once('|').unwrap();
    let retry = kind == "RETRY";
    let nth = at(row[0], "OBS-") - 1;
    assert_eq!(retry, nth >= 32);
    let bits: Vec<_> = mask[..5]
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let bit = b == b'1';
            assert_eq!(bit, nth & (1 << i) != 0);
            bit
        })
        .collect();
    let w = World::new("OBS");
    let [p, q, u] = ["WTYUIA", "HXVMEK", "BSZNWT"].map(|s| DiamondName::from_readable(s).unwrap());
    let parent = setup(&w, p, q);
    let blob = |b| Act::Blob(Blob::new(BytesW2::from(vec![b]).unwrap()));
    let mut actions = vec![blob(0)];
    let group = vec![
        Act::TransferHacdSingleTo(TransferHacdSingleTo::new(p, AddrOrPtr::Addr(w.o))),
        view(0x11, if bits[0] { u } else { p }.encode(), vec![0x26]),
        view(
            0x12,
            [p.encode(), vec![1 + u8::from(bits[1])]].concat(),
            literal(b"bc".to_vec()),
        ),
        env(
            2,
            literal(if bits[2] { w.chain.miner } else { w.p }.encode()),
        ),
        env(
            3,
            literal(if bits[3] { w.p } else { w.chain.miner }.encode()),
        ),
        env(5, vec![0x26]),
    ];
    if retry {
        actions.push(one(vec![all(group), maincall(vec![0xef])]));
    } else {
        actions.extend(group);
    }
    actions.push(if bits[4] {
        one(vec![blob(255)])
    } else {
        blob(255)
    });
    let stop = row[9].split_once("Stop ").unwrap().1;
    let gas = row[12]
        .split_once('(')
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0;
    let mut amounts = gas.split(',').map(|s| num(s) as i64);
    let cost = [
        amounts.next().unwrap(),
        amounts.next().unwrap(),
        amounts.next().unwrap(),
        at(row[12], "+") as i64,
    ];
    let delivered = nth % 32 == 0;
    let bitmap = if !retry {
        "-"
    } else if delivered {
        "3f+01"
    } else if bits[4] {
        "02+01"
    } else {
        "02"
    };
    let bill = Bill {
        cost,
        stop,
        delta: 0,
        bitmap,
    };
    assert_eq!(bill.gross(), at(row[12], "="));
    assert_eq!(bill.accept(), row[8] == "ACCEPT");
    let tx = w.tx(57, 1, None, actions);
    let (head, reports) = w.run(&parent, &[tx], &[bill]);
    let report = &reports[0];
    let n = match stop {
        "N.missing" => 1,
        "I.range" => 2,
        "M.true" => 3,
        "A.true" => 4,
        _ => 5,
    };
    let fallback = retry && !delivered && bill.accept();
    assert_eq!(report.frames.len(), n + usize::from(fallback));
    let answers = [
        Value::U8(2),
        Value::Bytes(b"bc".to_vec()),
        Value::Address(w.p),
        Value::Address(w.chain.miner),
        Value::U8(if bits[4] { 1 } else { 2 }),
    ];
    for (i, f) in report.frames[..n].iter().enumerate() {
        assert_eq!(f.sites.len(), 1);
        let site = &f.sites[0];
        if i < 2 && bits[i] {
            assert_eq!(reply(site), None);
            assert_eq!(f.returned, None);
            assert_eq!(
                report.exit.as_ref().unwrap().host.unwrap().kind,
                0x611 + i as u16
            );
        } else {
            assert_eq!(reply(site), Some(&answers[i]));
            assert_eq!(f.returned, Some(Value::Bool(bits[i])));
        }
    }
    if fallback {
        assert_eq!(report.frames.last().unwrap().code, [0xef]);
    }
    w.check_primary(&head, row);
    assert_eq!(at(row[10], "W="), zbal(&head, w.chain.miner));
    assert_eq!(row[10].contains("MET"), delivered);
    let owner = if delivered { w.o } else { w.p };
    let recipient = if delivered {
        [q.encode(), p.encode()].concat()
    } else {
        q.encode()
    };
    let sender = if delivered { vec![] } else { p.encode() };
    // Each probe is a real signed sibling or next block. Check the inscriptions,
    // both owners via host calls, then the reverse index in each snapshot.
    let probe = w.tx(
        57,
        2,
        None,
        vec![
            view(0x12, [p.encode(), vec![0]].concat(), literal(b"a".to_vec())),
            view(
                0x12,
                [p.encode(), vec![1]].concat(),
                literal(b"bc".to_vec()),
            ),
            view(
                0x14,
                [vec![2], p.encode(), q.encode()].concat(),
                literal([owner.encode(), w.o.encode()].concat()),
            ),
        ],
    );
    let next = w.chain.block(&head, &[probe]).unwrap();
    assert_eq!(next.bind().height, at(row[13], "At "));
    for snapshot in [&head, &next] {
        let read = reader(snapshot);
        let core = CoreStateRead::wrap(&read);
        assert_eq!(core.diamond(&p).unwrap().unwrap(), item(owner, true));
        assert_eq!(core.diamond(&q).unwrap().unwrap(), item(w.o, false));
        assert_eq!(core.diamond(&u).unwrap(), None);
        for (a, names) in [(w.o, &recipient), (w.p, &sender)] {
            let list = core.diamond_owned(&a).unwrap().unwrap_or_default();
            assert_eq!(list.names.as_ref(), names);
            assert_eq!(
                core.balance(&a).unwrap().unwrap().diamond.uint(),
                (names.len() / 6) as u64
            );
        }
        for (serial, name) in [(1, p), (2, q)] {
            assert_eq!(
                core.diamond_name(&DiamondNumber::from(serial)).unwrap(),
                Some(name)
            );
            assert_eq!(
                snapshot.get(&diamond_smelt_key(&name)).unwrap(),
                parent.get(&diamond_smelt_key(&name)).unwrap()
            );
        }
    }
}
#[test]
fn obs_all_competing_failures() {
    let rows = cases("OBS");
    assert_eq!(rows.len(), 64);
    for row in &rows {
        verify(row[0], "BLOCK", || title(row));
    }
    finish();
}
