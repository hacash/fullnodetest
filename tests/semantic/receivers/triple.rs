//! TRI. Reentrant reservation using the delegated and external price sites.
use super::*;
use paths::Model;
use vmwire::rt::Bytecode::*;
const K: u8 = b'k';
fn method(id: u8, code: Vec<u8>) -> ContractUserFunc {
    user(id, vec![], Some(ValueTy::U8), code)
}
fn reservation(code: Vec<u8>) -> ContractUserFunc {
    user(3, vec![ValueTy::U8], Some(ValueTy::U8), code)
}
fn sample(revised: bool) -> ContractUserFunc {
    method(
        2,
        if revised {
            bc![PNIL, CALL, 8, 0, 0, 0, 0, 1, RET]
        } else {
            bc![PNIL, CALLSELFVIEW, 0, 0, 0, 1, RET]
        },
    )
}
fn outer(saved: bool) -> Vec<u8> {
    let inner = bc![
        DUP, P1, SUB, PU8, K, SGET, ADD, PU8, K, SWAP, SPUT, PNIL, NTCTL, 2, POP, RET
    ];
    let mut b = when(bc![DUP, P0, GT], inner);
    b.extend(bc![
        ALLOC, 1, PU8, K, SGET, PUT, 0, PNIL, CALL, 5, 0, 0, 0, 0, 4
    ]);
    b.extend(if saved { bc![GET0] } else { bc![PU8, K, SGET] });
    b.extend(bc![
        P1, ADD, DUP, PU8, K, SWAP, SPUT, PU8, K, SWAP, MPUT, RET
    ]);
    b
}
fn hooks(w: &World, scripts: &[(Address, Act); 3], profile: &str) -> ContractSto {
    let mut p = main_is(w.p);
    p.extend(bc![AST]);
    p.extend(require_item(1, literal(&zhu(HAC).encode())));
    p.extend(bc![
        PNIL, ACTVIEW, 0x22, DUP, NTCTL, 29, AST, ALLOC, 1, PUT, 0
    ]);
    for (index, (s, _)) in scripts.iter().enumerate() {
        let tag = b'X' + index as u8;
        let mut body = require_item(0, address_literal(*s));
        body.extend(bc![
            PU8,
            tag + 32,
            SGET,
            P0,
            EQ,
            AST,
            PU8,
            tag + 32,
            P0,
            CALLTHIS,
            0,
            0,
            0,
            3,
            SPUT
        ]);
        if profile == "EARLY" {
            body.extend(bc![PU8, K, MGET, PU8, 4, LE, BRS, 2, PTRUE, RET]);
        }
        body.extend(bc![END]);
        p.extend(when(bc![GET0, PBUF, 1, tag, EQ], body));
    }
    p.extend(bc![P1, RET]);
    let mut d = bc![
        PNIL, ACTVIEW, 0x22, NTCTL, 29, AST, PU8, b'x', SGET, PU8, b'y', SGET, ADD, PU8, b'z',
        SGET, ADD, PU8, K, SGET
    ];
    match profile {
        "AUDIT" => d.extend(bc![
            DUP, PU8, 4, GT, ALLOC, 1, PUT, 0, NEQ, GET0, OR, NOT, BRS, 2, PTRUE, RET
        ]),
        "LATE" | "SAVED" => d.extend(bc![PU8, 4, LE, BRS, 2, PTRUE, RET]),
        _ => (),
    }
    d.extend(bc![END]);
    functions(
        image(vec![(50, d), (65, p)]),
        vec![reservation(bc![PU8, 72, RET])],
    )
}

struct Triple {
    start: Snap,
    scripts: [(Address, Act); 3],
    lib: ContractSto,
}
impl Triple {
    fn update(w: &World, revision: u16) -> Act {
        edit(w.v, revision, vec![], vec![sample(revision == 1)])
    }
    fn main(&self, w: &World, idx: usize, refuse: bool) -> Act {
        let source = self.scripts[idx].0;
        let mut code = q(source);
        code.extend(u64_literal(HAC));
        code.extend(bc![
            GE,
            BRS,
            2,
            PTRUE,
            RET,
            PBUF,
            1,
            b'X' + idx as u8,
            CALLEXT,
            1,
            0,
            0,
            0,
            5,
            NTCTL,
            23,
            POP
        ]);
        code.extend(send(source, w.a(3), HAC));
        code.extend(bc![PNIL, NTCTL, 25, POP]);
        code.extend(if refuse { bc![PTRUE, RET] } else { bc![END] });
        maincall(code)
    }
}
impl Model for Triple {
    fn bind(w: &World, profile: &str) -> Self {
        let scripts = [b'X', b'Y', b'Z'].map(|tag| {
            let mut lock = main_is(w.p);
            lock.extend(bc![AST, PNIL, ACTVIEW, 0x22, PBUF, 1, tag, EQ, AST]);
            lock.extend(verify_lock(w.a(3), HAC));
            lock.extend(bc![
                PNIL,
                CALLEXTVIEW,
                0,
                0,
                0,
                0,
                2,
                P1,
                EQ,
                AST,
                PU8,
                K,
                NTCTL,
                81,
                AST,
                END
            ]);
            proof_with(&lock, &[w.c(1)], 0xaa)
        });
        let lib = functions(
            image(vec![(1, bc![END])]),
            vec![
                method(1, bc![P1, RET]),
                sample(false),
                reservation(bc![PU8, 71, RET]),
                method(
                    4,
                    bc![PNIL, CALLSELFVIEW, 0, 0, 0, 2, CALLTHIS, 0, 0, 0, 3, RET],
                ),
            ],
        );
        let provider = hooks(w, &scripts, profile);
        let mut ctor = vec![];
        for key in [K, b'x', b'y', b'z'] {
            ctor.extend(write(key, 0));
        }
        ctor.extend(bc![END]);
        let mut a = functions(
            image(vec![(0, ctor)]),
            vec![
                method(1, bc![P2, RET]),
                reservation(outer(matches!(profile, "SAVED" | "AUDIT"))),
                user(
                    5,
                    vec![ValueTy::Bytes],
                    Some(ValueTy::Handle),
                    bc![NTCTL, 21, RET],
                ),
            ],
        );
        a.inherit = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
        a.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
        let deposit = w.setup_tx(0, scripts.iter().map(|(s, _)| pay(*s, HAC)).collect());
        let images = [lib.clone(), provider, a];
        assert!(images.iter().all(|img| img.size() <= 2048));
        let start = fund(&w.setup(&images, &[deposit]), w.p, 1000 * HAC);
        Self {
            start,
            scripts,
            lib,
        }
    }
    fn start(&self) -> Snap {
        self.start.clone()
    }
    fn check(&self, w: &World, head: &Snap, r: &Row) {
        let mut lib = self.lib.clone();
        for rev in 1..=num(r[6]) as u16 {
            merge(&mut lib, &Self::update(w, rev));
        }
        check_image(head, w.c(1), &lib);
        let keys: Vec<_> = [K, b'x', b'y', b'z']
            .into_iter()
            .zip(&r[7..11])
            .map(|(k, n)| (k, Value::U8(num(n) as u8)))
            .collect();
        state_is(head, w.c(3), &keys);
        for ((s, _), amt) in self.scripts.iter().zip(&r[11..14]) {
            assert_eq!(zbal(head, *s), num(amt) * HAC);
        }
        assert_eq!(zbal(head, w.a(3)), num(r[14]) * HAC);
        assert_eq!(num(r[15]), num(r[8]) + num(r[9]) + num(r[10]));
        assert_eq!(num(r[17]), num(r[15]) - num(r[7]));
        assert_eq!(r[5] == "1", num(r[15]) <= 4);
    }
    fn run(&self, w: &World, head: &Snap, r: &Row, serial: u64) -> Snap {
        let op = r[2];
        let tx = self.request(w,op,serial);
        let stop = match r[5] {
            "revision" => "revision",
            "limit" | "mismatch" => "D.true",
            _ => "-",
        };
        let mut bill = Bill::subtotal(stop, -(num(r[19]) as i64)).selected(r[14]);
        bill.cost[2] = num(r[22]) as i64;
        bill.cost[3] = num(r[20]) as i64 * 40;
        let (after, reps) = w.run(head, &[tx], &[bill]);
        let t = &reps[0];
        let count = num(r[12]) as usize;
        assert_eq!(ctl(t, 2).count(), count);
        let ids = ctl(t, 21)
            .map(|s| intent_id(reply(s).unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(ids, vec![1; count]);
        let locks = sites(t, CALLEXTVIEW as u8)
            .map(|(_, s)| reply(s).cloned())
            .collect::<Vec<_>>();
        assert_eq!(locks, vec![Some(Value::U8(1)); count]);
        let work = puts(t);
        assert_eq!(work.len(), 3 * count);
        for writes in work.chunks_exact(3) {
            assert_eq!(
                writes,
                [
                    (K, Value::U8(num(r[10]) as u8)),
                    (K, Value::U8(num(r[11]) as u8)),
                    (r[6].as_bytes()[0] + 32, Value::U8(num(r[9]) as u8))
                ]
            );
        }
        let drains = u64::from(r[15] != "-");
        if drains != 0 {
            let values = reads(t);
            let tail = &values[values.len() - 4..];
            let total = tail[..3]
                .iter()
                .map(|(_, v)| match v {
                    Value::U8(n) => u64::from(*n),
                    _ => panic!("not a digit"),
                })
                .sum::<u64>();
            assert_eq!(total, num(r[16]));
        }
        let mains = t.frames.iter().filter(|f| f.initial.is_empty()).count() as u64;
        assert_eq!(mains, num(r[7]));
        assert_eq!(
            48 * mains + 144 * count as u64 + 80 * drains + 80 * u64::from(r[5] == "update"),
            num(r[21])
        );
        assert_eq!(zbal(&after, w.a(3)), zbal(head, w.a(3)) + num(r[18]) * HAC);
        after
    }
}
#[test]
fn tri_shared_capacity() {
    paths::paths::<Triple>(
        "TRI",
        table(include_str!("../../../semantics/hvm/triple-nodes.tsv")),
        table(include_str!("../../../semantics/hvm/triple-edges.tsv")),
    );
}

impl Triple {
    fn request(&self,w:&World,op:&str,serial:u64)->Tx{
        match op {
            "U" | "Fix" => w.tx(
                99,
                serial,
                None,
                vec![Self::update(w, if op == "U" { 1 } else { 2 })],
            ),
            _ => {
                let tag = if op == "Retry" {
                    b'X'
                } else {
                    op.as_bytes()[0]
                };
                let idx = (tag - b'X') as usize;
                let mut choices = vec![];
                if op == "Retry" {
                    choices.push(self.main(w, idx, true));
                }
                choices.extend([self.main(w, idx, false), pay(w.o, 1)]);
                signed(
                    3,
                    &[&w.sponsor],
                    &[w.p, w.a(3)],
                    zhu(FEE),
                    99,
                    NOW - 30 + serial,
                    vec![message([tag]), self.scripts[idx].1.clone(), one(choices)],
                )
            }
        }
    }
}
fn layout_matrix(all:crate::s::layouts::Mode){
    let w=World::new("TRI");
    for profile in ["EARLY", "LATE", "SAVED", "AUDIT"] {
        let setup=Triple::bind(&w,profile);
        crate::s::layouts::survey("TRI", profile,&w.chain,&setup.start(),w.p,Some(w.o),
            |op,serial|setup.request(&w,op,serial),
            |head,node|setup.check(&w,head,node),all);
    }
}
#[test]
fn sample_triple_cuts(){layout_matrix(crate::s::layouts::Mode::Triples(false))}
#[test]
#[cfg_attr(debug_assertions,ignore="Run every TRI layout in release")]
fn signed_triple_cuts(){layout_matrix(crate::s::layouts::Mode::Triples(true))}

#[test]
fn sample_triple_width(){layout_matrix(crate::s::layouts::Mode::Widths{sample:true,lane:0,lanes:1})}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_triple_width_0(){layout_matrix(crate::s::layouts::Mode::Widths{sample:false,lane:0,lanes:1})}

#[test]
fn signed_origin_triple() {
    super::signed_origin_receivers::graph::<Triple>(
        "TRI",
        table(include_str!("../../../semantics/hvm/triple-nodes.tsv")),
    );
}
