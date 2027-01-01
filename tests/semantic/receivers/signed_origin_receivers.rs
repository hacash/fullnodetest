//! Make the setup transactions of shared roots observable inside verify.
//! For hand-placed images, build a second history on signed deployment and
//! funding, with every focal transaction re-signed at the same time and fee.
//! The offline reader compares its payloads and business state with the originals.
use super::*;

pub(super) fn root(s: &Snap) {
    let digest = publication::digest(&publication::materialize(s));
    note(format!("ROOT {digest}"));
}

pub(super) fn graph<T: paths::Model>(topic: &str, nodes: Vec<Row>) {
    let w = World::new(topic);
    for row in nodes.iter().filter(|n| n[2] == "1") {
        let profile = row[1];
        verify(&format!("ORIGIN.{topic}.{profile}"), "BLOCK", || {
            let model = T::bind(&w, profile);
            let start = model.start();
            model.check(&w, &start, row);
            root(&start);
        });
    }
    finish();
}

#[test]
fn signed_origin_hfl() {
    let w = World::new("float");
    for (tag, check) in [("PASS", false), ("CHECK", true)] {
        verify(&format!("ORIGIN.HFL.{tag}"), "BLOCK", || {
            root(&floats::start(&w, check));
        });
    }
    finish();
}

type Plan = (ContractSto, Vec<Act>, Vec<Vec<Tx>>);

fn signed_parent(w: &World, img: ContractSto, x: u64, grants: Vec<Act>) -> Snap {
    let issuer = Chain::new(addr(&account("receivers/setup miner")));
    let donor = account("receivers/origin grants");
    let burn = (img.size() as u64 + 64) * 5_000_000;
    let start = fund(&issuer.parent(H - 1), w.p, x + burn + 2 * FEE + HAC);
    let start = fund(&start, addr(&donor), 100 * HAC);
    let deploy = vmwire::contract::ContractDeploy {
        protocol_cost: zhu(burn),
        nonce: 1u32.into(),
        contract: img.clone(),
        marks: Default::default(),
        construct_argv: Default::default(),
    };
    // Return the unused deployment reserve with a signed transfer. The next
    // block must use exactly the frozen payer balance, including its last zhu.
    let mut setup = vec![
        signed(
            3,
            &[&w.sponsor],
            &[],
            zhu(FEE),
            99,
            NOW - 999,
            vec![Act::ContractDeploy(deploy)],
        ),
        signed(
            2,
            &[&w.sponsor],
            &[],
            zhu(FEE),
            0,
            NOW - 998,
            vec![pay(addr(&donor), HAC)],
        ),
    ];
    if !grants.is_empty() {
        setup.push(signed(2, &[&donor], &[], zhu(FEE), 0, NOW - 997, grants));
    }
    let snapshot = issuer.block(&start, &setup).expect("signed opening");
    assert_eq!(zbal(&snapshot, w.p), x);
    assert_eq!(
        snapshot
            .get(&state::state_key(state::KEY_CONTRACT, &w.contract))
            .unwrap(),
        Some(img.encode())
    );
    assert_eq!(
        snapshot
            .get(&state::state_key(state::KEY_CONTRACT_EDITION, &w.contract))
            .unwrap(),
        Some(img.calc_edition().encode())
    );
    w.status(&snapshot, &[]);
    snapshot
}

fn retry(w: &World, profile: &str, r: &Row) -> Plan {
    let m = at(r[6], "m=") as u8;
    let n = at(r[15], "n=");

    let (stamp, x, y, d, veto) = match profile {
        "LOCK" => (true, 1, 3, 6, false),
        "PAY" => (true, 3, 1, 6, false),
        "GROUP" => (true, 3, 3, 6, false),
        "BARE" => (false, 3, 3, 6, false),
        "LATE" => (true, 3, 3, 6, true),
        "WIDE" => (true, 3, 3, 7, false),
        "RESCUE" => (true, 3, 2, 6, false),
        "UNUSED" => (true, 3, 2, 7, false),
        _ => unreachable!(),
    };
    let label = if d == 6 {
        b"PAID02".to_vec()
    } else {
        b"PAID002".to_vec()
    };
    let lock = [
        raw(if stamp { "252674" } else { "" }),
        raw("27622203f801"),
        vec![x, 0xa2, 0xee],
    ]
    .concat();
    let payable = [raw("2809014225622203f801"), vec![y, 0xa2, 0xee]].concat();
    let deferred = [
        vec![0x25, 0x22, d],
        label.clone(),
        vec![0x96, if veto { 0x2a } else { 0x2b }, 0xee],
    ]
    .concat();
    assert_eq!(39 + payable.len() + deferred.len(), 58 + d as usize);
    let (script, witness) = proof(&lock, 0xaa);
    let burn = maincall([vec![0xfd], (n as u16).to_be_bytes().to_vec(), vec![0xef]].concat());
    let t1 = transfer(script, w.v, HAC);
    let t2 = transfer(script, w.v, 2 * HAC);
    let tx = w.tx(
        m,
        0,
        None,
        vec![
            burn,
            witness,
            one(vec![all(vec![t1, guard(H + 1, 0)]), t2, pay(w.o, 1)]),
        ],
    );
    (
        image(vec![(50, deferred), (65, payable)]),
        vec![pay(script, 9 * HAC)],
        vec![vec![tx]],
    )
}

fn plan(w: &World, topic: &str, profile: &str, r: &Row) -> Plan {
    let img = |d, y| image(vec![(50, d), (65, y)]);
    let pair = |first, second| {
        if r[15].contains("cuts=C") {
            vec![vec![first], vec![second]]
        } else {
            vec![vec![first, second]]
        }
    };
    match topic {
        "TIL" => {
            let (tx, d, y, _) = tickets::til_program(w, profile, 57);
            (img(d, y), vec![pay(addr(&w.i), 5 * HAC)], vec![vec![tx]])
        }
        "LIV" => {
            let (tx, d, y) = live::program(w, profile, 57);
            (img(d, y), vec![], vec![vec![tx]])
        }
        "RID" => {
            let (d, y) = tickets::rid_program(w, profile);
            let tx = |step| tickets::rid_tx(w, profile, step, 57);
            (
                img(d, y),
                vec![pay(addr(&w.i), 5 * HAC), pay(addr(&w.n), 5 * HAC)],
                pair(tx(1), tx(2)),
            )
        }
        "PIV" | "RSP" => {
            let s = scripts::Script::new(w, profile, topic == "RSP");
            let (n, txs) = if topic == "RSP" {
                let tx = |step| s.rsp_tx(w, profile, step, 57);
                (30_000, pair(tx(1), tx(2)))
            } else {
                (20_000, vec![vec![s.piv_tx(w, profile, 57)]])
            };
            (img(s.d, s.y), vec![pay(s.x, n)], txs)
        }
        "LMR" => retry(w, profile, r),
        "SGX" => {
            // Extract only the program and script address from the reference
            // fixture. Its state is never passed to the new chain.
            let g = grants::Grant::new(w, profile);
            let code = state::VMStateRead::wrap(&reader(&g.parent))
                .contract(&w.contract)
                .unwrap()
                .unwrap();
            let lock = [raw("4026622215"), w.v.encode(), raw("a34624622201aaa3a1ee")].concat();
            let lock = if profile == "PIN" {
                [raw("4027622203f80102a3e424"), lock, raw("2aee")].concat()
            } else {
                lock
            };
            let script = proof(&lock, 0xaa).0;
            assert_eq!(zbal(&g.parent, script), 9 * HAC);
            let mut fields = r[7].split_ascii_whitespace();
            let order = fields.next().unwrap().as_bytes();
            let cuts = fields.next().unwrap().as_bytes();
            assert_eq!((order.len(), cuts.len()), (3, 2));
            let mut blocks = vec![vec![]];
            for (i, &op) in order.iter().enumerate() {
                if i > 0 && cuts[i - 1] == b'C' {
                    blocks.push(vec![]);
                }
                blocks.last_mut().unwrap().push(g.tx_with(op, i as u64, 57));
            }
            (
                code,
                vec![pay(script, 9 * HAC), pay(addr(&w.i), 2 * HAC)],
                blocks,
            )
        }
        _ => unreachable!(),
    }
}

#[test]
fn signed_origin_payments() {
    let mut n = 0;
    for topic in ["LIV", "TIL", "PIV", "RID", "RSP", "LMR", "SGX"] {
        for r in cases(topic) {
            n += 1;
            verify(&format!("ORIGIN.{}", r[0]), "BLOCK", || {
                let profile = r[6].split([',', ' ']).next().unwrap();
                let w = World::new(&format!("{topic}/{profile}"));
                let (img, grants, blocks) = plan(&w, topic, profile, &r);
                let x = if matches!(topic, "LMR" | "SGX") {
                    100 * HAC
                } else {
                    at(r[6], "P=")
                };
                let mut head = signed_parent(&w, img, x, grants);
                root(&head);
                let mut accepted = true;
                for block in blocks {
                    match w.chain.block(&head, &block) {
                        Ok(next) => head = next,
                        Err(msg) => {
                            note(format!("STOP {msg}"));
                            accepted = false;
                            break;
                        }
                    }
                }
                assert_eq!(accepted, r[8] == "ACCEPT", "{}", r[0]);
                if r[10].contains("P=") {
                    w.check_primary(&head, &r);
                }
            });
        }
    }
    assert_eq!(n, 577);
    finish();
}
