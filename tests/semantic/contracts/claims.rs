use super::*;
use field::{AssetAmt, AssetSmelt, BytesW1, Fold64};
use protocol::{guard::Message, mainnet::asset::AssetCreate, transfer::TransferAssetTo};

fn atom(n: u64) -> AssetAmt {
    AssetAmt {
        serial: Fold64::from(1025).unwrap(),
        amount: Fold64::from(n).unwrap(),
    }
}
fn quantity(p: &Snap, who: Address) -> u64 {
    CoreStateRead::wrap(&reader(p))
        .balance(&who)
        .unwrap()
        .unwrap_or_default()
        .asset(atom(1).serial)
        .map_or(0, |v| v.amount.uint())
}
fn earned(p: Address) -> Vec<u8> {
    let mut body = Vec::new();
    assert_item(&mut body, P0, p.as_bytes());
    body.extend(bc![
        DUP, P1, ITEMGET, PU16, 4, 1, CU64, EQ, AST, P2, ITEMGET, DUP, P0, GT, AST, PU8, 5, LE,
        AST, PBUF, 1, b'k', NTENV, 1
    ]);
    put_literal(&mut body, &atom(1).serial.encode());
    body.extend(bc![CAT, ACTVIEW, 3, P1, CU64, P2, CU64, FIN3, 1, SPUT, END]);
    body
}
fn quote(p: Address, policy: &str) -> Vec<u8> {
    let mut get = guard_payer(p);
    get.extend(bc![PBUF, 1, b'k', SGET]);
    if policy == "READ" {
        get.push(RET as u8);
        return get;
    }
    get.extend(bc![ALLOC, 1, PUT, 0, PBUF, 1, b'g', SGET, DUP, TNIL]);
    let pay = bc![PBUF, 1, b'g', GET0, SPUT, RET];
    let absent = branch(bc![POP, GET0, DUP, P0, EQ], bc![RET], pay.clone());
    let hit = if policy == "FLAG" {
        bc![P0, CU64, RET]
    } else {
        branch(bc![GET0, SWAP, SUB, DUP, P0, EQ], bc![RET], pay)
    };
    branch(get, absent, hit)
}
fn withdraw(c: Address, policy: &str) -> Vec<u8> {
    let begin = bc![
        PNIL,
        if policy == "READ" {
            CALLEXTVIEW
        } else {
            CALLEXT
        },
        1,
        0,
        0,
        0,
        1,
        DUP,
        P0,
        EQ
    ];
    let mut action = Vec::new();
    let mut packet = c.as_bytes().to_vec();
    packet.extend([0xf0, 1]);
    put_literal(&mut action, &packet);
    action.extend(bc![
        SWAP, CU8, CAT, ACTION, 1, PNIL, ACTVIEW, 0x22, PBUF, 1, 2, EQ
    ]);
    branch(
        begin,
        bc![PTRUE, RET],
        branch(action, bc![PTRUE, RET], bc![END]),
    )
}
fn receive(p: Address) -> Vec<u8> {
    let mut code = Vec::new();
    assert_item(&mut code, P0, p.as_bytes());
    code.extend(bc![
        P1, ITEMGET, ALLOC, 1, PUT, 0, GET0, PBUF, 3, 0xf0, 1, 1, EQ, GET0, PBUF, 3, 0xf0, 1, 2,
        EQ, OR, GET0, PBUF, 3, 0xf0, 1, 3, EQ, OR, AST, PBUF, 1, b's', DUP, SGET, DUP, TNIL
    ]);
    let finish = branch(
        bc![
            GET0, P2, BYTE, CU64, ADD, SPUT, PNIL, NTCTL, 1, POP, PNIL, ACTVIEW, 0x22, DUP, PBUF,
            1, 1, EQ
        ],
        bc![PTRUE, RET],
        branch(bc![PBUF, 1, 3, EQ], bc![P1, RET], bc![END]),
    );
    let absent = [bc![POP, P0, CU64], finish.clone()].concat();
    branch(code, absent, finish)
}

struct Claims {
    parent: Snap,
    b: ContractSto,
    c: ContractSto,
    claim: Vec<u8>,
    receive: Vec<u8>,
    defer: Vec<u8>,
    main: Vec<u8>,
    deposit: Cost,
}
impl Claims {
    fn new(f: &Fixture, policy: &str) -> Self {
        let deposit = earned(f.p);
        let claim = quote(f.p, policy);
        let mut query = no_args(1, claim.clone());
        query.pmdf = FuncArgvTypes::from_types(Some(ValueTy::U64), vec![]).unwrap();
        let b = image(&[], &[], vec![hook(68, deposit.clone())], vec![query]);
        let receive = receive(f.p);
        let defer = branch(
            bc![
                PBUF, 1, b'd', PBUF, 1, b's', SGET, SPUT, PNIL, ACTVIEW, 0x22, PBUF, 1, 4, EQ
            ],
            bc![PTRUE, RET],
            bc![END],
        );
        let c = image(
            &[],
            &[],
            vec![hook(50, defer.clone()), hook(65, receive.clone())],
            vec![],
        );
        let main = withdraw(f.c(2).to_addr(), policy);
        let metadata = AssetSmelt {
            serial: atom(6).serial,
            supply: atom(6).amount,
            issuer: f.p,
            decimal: 0.into(),
            ticket: BytesW1::from(b"X".to_vec()).unwrap(),
            name: BytesW1::from(b"TokenX".to_vec()).unwrap(),
        };
        let issue = f.tx(
            280,
            99,
            f.c(1),
            vec![Action::AssetCreate(AssetCreate {
                metadata,
                protocol_cost: Amount::mei(8),
            })],
        );
        let parent = fund(
            &f.setup(&[b.clone(), c.clone()], &[issue]),
            f.p,
            10_000_000_000,
        );
        assert_eq!(quantity(&parent, f.p), 6);
        let mut price = Bill(80, load(&b) + 1);
        price.add(&deposit);
        Self {
            parent,
            b,
            c,
            claim,
            receive,
            defer,
            main,
            deposit: price.price(288, 234),
        }
    }
    fn orders(&self, f: &Fixture, r: &Row) -> (Vec<Tx>, Vec<Prediction<'static>>) {
        let first = num::<u64>(r[1]);
        let mut txs = Vec::new();
        let mut pred = Vec::new();
        let mut paid = 0;
        let mut marker = None;
        let mut outcomes = Vec::new();
        for (i, j) in [0, 1, 0, 2, 3].into_iter().enumerate() {
            let serial = 300 + i as u64;
            if j == 0 {
                let leg = Action::TransferAssetTo(TransferAssetTo::new(
                    f.c(1).to_addr().into(),
                    atom(if i == 0 { first } else { 6 - first }),
                ));
                assert_eq!(leg.size(), 26);
                txs.push(f.tx(serial, 99, f.c(1), vec![leg]));
                if pred.last().is_none_or(|p: &Prediction| p.success()) {
                    pred.push(Prediction::new(self.deposit, "-"));
                }
                continue;
            }
            let signal = if r[3].starts_with(&j.to_string()) {
                r[3].as_bytes()[1] as char
            } else {
                'o'
            };
            let msg = match signal {
                'o' => 0,
                's' => 1,
                'm' => 2,
                'h' => 3,
                'l' => 4,
                _ => unreachable!(),
            };
            let actions = vec![
                Action::Message(Message::new(BytesW1::from(vec![msg]).unwrap())),
                s11(vec![main_raw(self.main.clone()), fallback(f)]),
            ];
            txs.push(f.tx(serial, 99, f.c(1), actions));
            if pred.last().is_some_and(|p| !p.success()) {
                continue;
            }
            let k = if j == 1 { first / 2 } else { 3 };
            let v = match r[2] {
                "READ" => k,
                "FLAG" if marker.is_some() => 0,
                "FLAG" => k,
                "DELTA" => k - marker.unwrap_or(0),
                _ => unreachable!(),
            };
            let mut bill = Bill(48, load(&self.b) + 1);
            let mut s = 64;
            let mut decisions = Vec::new();
            if r[2] != "READ" {
                decisions.push(marker.is_none());
                if marker.is_some() {
                    s += 64;
                } else {
                    bill.1 -= 1;
                }
                if marker.is_none() || r[2] == "DELTA" {
                    decisions.push(v == 0);
                }
                if v > 0 {
                    s += 288;
                }
            }
            bill.path(&self.claim, &decisions);
            let outcome = if v == 0 { 'F' } else { signal };
            outcomes.push(format!("{j}{outcome}{v}"));
            if v == 0 {
                bill.path(&self.main, &[true]);
            } else {
                if matches!(signal, 's' | 'h') {
                    bill.add(through(&self.main, ACTION));
                } else {
                    bill.path(&self.main, &[false, signal == 'm']);
                }
                bill.0 += 80;
                bill.1 += load(&self.c) + 1;
                if paid == 0 {
                    bill.1 -= 1;
                } else {
                    s += 64;
                }
                let mut flags = vec![paid == 0, signal == 's'];
                if signal != 's' {
                    flags.push(signal == 'h');
                }
                bill.path(&self.receive, &flags);
                s += 288;
                if matches!(signal, 'o' | 'l') {
                    bill.0 += 80;
                    bill.path(&self.defer, &[signal == 'l']);
                    s += 64 + 288;
                }
            }
            let stop = match outcome {
                'h' => "Payable",
                'l' => "Deferred",
                _ => "-",
            };
            let soft = matches!(outcome, 'F' | 's' | 'm');
            if outcome == 'o' {
                paid += v;
                if r[2] != "READ" {
                    marker = Some(k);
                }
            }
            pred.push(
                Prediction::new(bill.price(s, if soft { 80 } else { 40 }), stop)
                    .movement(if soft { -1 } else { -(v as i64) }),
            );
        }
        assert_eq!(outcomes.join(","), r[5]);
        (txs, pred)
    }
    fn check(&self, f: &Fixture, r: &Row, txs: &[Tx], pred: &[Prediction]) {
        let out = run(f, &self.parent, txs, r[4], pred, true);
        assert_eq!(out.blocks, num::<u64>(r[9]));
        assert_eq!(
            if out.kept == 0 {
                "∅"
            } else {
                &"I1J23"[..out.kept]
            },
            r[8]
        );
        assert_eq!(
            pred.iter().map(|p| p.cost[2]).sum::<i64>(),
            num::<i64>(r[25])
        );
        assert_eq!(
            pred[..out.kept].iter().map(|p| p.cost[2]).sum::<i64>(),
            num::<i64>(r[26])
        );
        assert_eq!(
            pred.iter().map(|p| p.cost[3]).sum::<i64>(),
            num::<i64>(r[23]) + num::<i64>(r[24])
        );
        let kv = |keys: &[u8], vals: &[&str]| {
            keys.iter()
                .zip(vals)
                .filter(|v| *v.1 != "∅")
                .map(|(&key, &n)| (key, Value::U64(num(n))))
                .collect::<Vec<_>>()
        };
        check_record(&out.snap, f.c(1), &self.b, &kv(b"kg", &r[12..=13]), 0);
        check_record(
            &out.snap,
            f.c(2),
            &self.c,
            &kv(b"sd", &r[15..=16]),
            num(r[14]),
        );
        assert_eq!(quantity(&out.snap, f.p), num::<u64>(r[10]));
        assert_eq!(quantity(&out.snap, f.c(1).to_addr()), num::<u64>(r[11]));
        assert_eq!(zbal(&out.snap, addr(&f.other)), num::<u64>(r[17]));
        assert_eq!(zbal(&out.snap, f.chain.miner), num::<u64>(r[27]));
        for (step, token) in [1, 3, 4].into_iter().zip(r[5].split(',')) {
            let report = &out.reports[step];
            assert_eq!(
                report.frames[1].returned,
                Some(Value::U64(num(&token[2..])))
            );
            let expected = match token.as_bytes()[1] {
                b's' => Some(Value::Bool(true)),
                b'h' => Some(Value::U8(1)),
                _ => None,
            };
            if let Some(expect) = expected {
                assert_eq!(report.frames[2].returned, Some(expect));
            }
        }
    }
}
#[test]
fn claim_read() {
    settlement("READ")
}
#[test]
fn claim_delta() {
    settlement("DELTA")
}
#[test]
fn claim_flag() {
    settlement("FLAG")
}
fn settlement(policy: &str) {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/claims.tsv"));
    let main = cases("CLM");
    assert_eq!((table.len(), main.len()), (3120, 84));
    {
        let club = Claims::new(&f, policy);
        for layouts in table.chunks(16).filter(|l| l[0][2] == policy) {
            let (txs, pred) = club.orders(&f, &layouts[0]);
            for r in layouts {
                let c = main.iter().find(|c| c[15].starts_with(r[0]));
                projection(c, r[0], || {
                    if let Some(c) = c {
                        assert_eq!(c[8], r[7]);
                    }
                    assert_eq!(r[5], layouts[0][5]);
                    club.check(&f, r, &txs, &pred)
                });
            }
        }
    }
    finish();
}

// Run each reused signed setup inside an active recorder. The ordinary
// history starts after the fixture resets only P's HAC balance.
#[test]
fn signed_origin_claims() {
    let f = Fixture::new();
    for policy in ["READ", "FLAG", "DELTA"] {
        verify(&format!("ORIGIN.CLM.{policy}"), "BLOCK", || {
            let model = Claims::new(&f, policy);
            assert_eq!(quantity(&model.parent, f.p), 6);
            assert_eq!(zbal(&model.parent, f.p), 10_000_000_000);
            check_record(&model.parent, f.c(1), &model.b, &[], 0);
            check_record(&model.parent, f.c(2), &model.c, &[], 0);
            let root = publication::digest(&publication::materialize(&model.parent));
            note(format!("ROOT {root}"));
        });
    }
    finish();
}
