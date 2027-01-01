//! PEN. Retire a script grant independently of earned invoice claims.
use super::renewal::{E, admin, init, library, lock_header, merchant_methods};
use super::*;
use paths::Model;
use vmwire::rt::Bytecode::*;
const X: u8 = b'x';
const Y: u8 = b'y';
const R: u8 = b'r';
const S: u8 = b's';
const B: u8 = b'b';
const P: u8 = b'p';

fn authorizer(o: Address, n: Address, wide: bool) -> Vec<u8> {
    let mut code = bc![ALLOC, 4, PUT, 0];
    code.extend(sign_check(o));
    code.extend(bc![PUT, 1]);
    code.extend(sign_check(n));
    code.extend(bc![PUT, 2]);
    code.extend(bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 3, PUT, 3]);
    code.extend(bc![GET0, P2, EQ, GET3, PU8, 5, EQ, AND, GET1, AND]);
    code.extend(bc![GET0, P1, EQ, GET3, P2, EQ, AND, GET2]);
    if wide {
        code.extend(bc![GET1, OR]);
    }
    code.extend(bc![AND, OR, NOT, RET]);
    code
}
fn payable(w: &World) -> Vec<u8> {
    let reserve = [item(0), address_literal(w.p), bc![EQ]].concat();
    let mut body = when(
        reserve,
        [
            require_item(1, literal(&zhu(2 * HAC).encode())),
            bc![PU8, E, SGET, PU8, 5, EQ, AST],
            q(w.v),
            u64_literal(2 * HAC),
            bc![EQ, AST, END],
        ]
        .concat(),
    );
    body.extend(require_item(0, bc![PU8, B, SGET]));
    body.extend(when(
        [item(1), literal(&zhu(2 * HAC).encode()), bc![EQ]].concat(),
        bc![
            PU8, E, SGET, PU8, 5, EQ, AST, PU8, X, SGET, TNIL, AST, PU8, X, P1, SPUT, PU8, E, P1,
            SPUT, END
        ],
    ));
    body.extend(require_item(1, literal(&zhu(HAC).encode())));
    body.extend(bc![
        PU8, E, SGET, P2, EQ, AST, PU8, Y, SGET, TNIL, AST, PU8, Y, P2, SPUT, PU8, E, P3, SPUT, END
    ]);
    body
}
fn vote(who: Address, proposal: u8, moving: bool) -> Vec<u8> {
    let tag = (proposal % 100) / 10;
    let (invoice, marker) = if proposal == 21 { (Y, S) } else { (X, R) };
    let mut b = sign_check(who);
    b.extend(bc![
        AST, PU8, E, SGET, PUT, 1, PU8, invoice, SGET, PUT, 2, PU8, marker, SGET, TNIL, GET2, TNIL,
        NOT, AND
    ]);
    if moving && invoice == X {
        b.extend(bc![GET1, PU8, tag, if tag == 1 { EQ } else { GE }]);
    } else {
        b.extend(bc![GET2]);
        b.extend(zero_if_absent());
        b.extend(bc![PU8, tag, EQ]);
    }
    b.extend(bc![AND]);
    b
}
fn withdraw(w: &World, o: Address, n: Address, moving: bool) -> (Vec<u8>, Vec<u8>) {
    let mut permit = main_is(w.p);
    permit.extend(bc![AST, ALLOC, 3, PNIL, ACTVIEW, 0x22, PUT, 0]);
    let mut cleanup = bc![ALLOC, 3, PU8, P, SGET, PUT, 0];
    for (who, proposal) in [(o, 12), (n, 21), (o, 112), (n, 122)] {
        let late = proposal > 100;
        let tag = proposal % 100 / 10;
        let amount = proposal % 10;
        let mut test = item(0);
        test.extend(address_literal(who));
        test.extend(bc![EQ, GET0, PBUF, 1, late as u8, EQ, AND]);
        let mut yes = require_item(1, literal(&zhu(amount as u64 * HAC).encode()));
        yes.extend(write(P, proposal));
        yes.extend(bc![PNIL, NTCTL, 1, POP]);
        if !late {
            yes.extend(vote(who, proposal, moving));
            yes.extend(bc![BRS, 2, PTRUE, RET]);
        }
        yes.extend(bc![END]);
        permit.extend(when(test, yes));
        let mut settle = vec![];
        if late {
            settle.extend(vote(who, proposal, moving));
        }
        settle.extend(write(if amount == 2 { R } else { S }, tag));
        settle.extend(bc![PU8, P, PNIL, SPUT]);
        if late {
            settle.extend(bc![BRS, 2, PTRUE, RET]);
        }
        settle.extend(bc![END]);
        cleanup.extend(when(bc![GET0, PU8, proposal, EQ], settle));
    }
    permit.extend(bc![P1, RET]);
    cleanup.extend(bc![P1, RET]);
    (permit, cleanup)
}
struct Pending {
    start: Snap,
    s: Address,
    proof: Act,
    o: Account,
    n: Account,
}
impl Model for Pending {
    fn bind(w: &World, profile: &str) -> Self {
        let (o, n) = (account("PEN old"), account("PEN new"));
        let (permit, d) = withdraw(w, addr(&o), addr(&n), matches!(profile, "MOVE" | "BOTH"));
        let venue = functions(
            image(vec![(50, d), (55, permit), (65, payable(w))]),
            merchant_methods(w, B, 5, false),
        );
        let lib = library(
            w,
            authorizer(addr(&o), addr(&n), matches!(profile, "WIDE" | "BOTH")),
        );
        let (s, proof) = proof_with(&lock_header(w), &[w.c(2)], 0xaa);
        let main = maincall([send(s, w.v, 2 * HAC), bc![END]].concat());
        let setup = [
            w.setup_tx(0, vec![pay(s, 5 * HAC)]),
            init(w, s),
            w.tx(99, 1, None, vec![pay(w.v, 2 * HAC)]),
            extra_tx(w, w.v, &[&o], 2, vec![proof.clone(), main]),
        ];
        let start = fund(&w.setup(&[venue, lib], &setup), w.p, 100 * HAC);
        Self {
            start,
            s,
            proof,
            o,
            n,
        }
    }
    fn start(&self) -> Snap {
        self.start.clone()
    }
    fn check(&self, w: &World, head: &Snap, row: &Row) {
        let mut keys = vec![(B, Value::Address(self.s))];
        for (k, v) in [E, X, Y, R, S].into_iter().zip(&row[6..11]) {
            if *v != "-" {
                keys.push((k, Value::U8(num(v) as u8)));
            }
        }
        w.status(head, &keys);
        state_is(head, w.c(2), &[(E, Value::U8(7))]);
        for (address, value) in [self.s, w.v, addr(&self.o), addr(&self.n)]
            .into_iter()
            .zip(&row[13..17])
        {
            assert_eq!(zbal(head, address), num(value) * HAC);
        }
        assert_eq!(num(row[20]) + num(row[21]) + 2, num(row[14]) + num(row[23]));
        assert_eq!(row[5] == "1", num(row[22]) + num(row[23]) == 0);
    }
    fn run(&self, w: &World, head: &Snap, r: &Row, serial: u64) -> Snap {
        let op = r[2];
        let tx = self.request(w,op,serial);
        let mut bill = Bill::subtotal(
            if r[4] == "ACCEPT" { "-" } else { "D.true" },
            -(num(r[19]) as i64),
        )
        .selected(r[16]);
        bill.cost[3] = 40 * num(r[24]) as i64;
        bill.cost[2] = num(r[26]) as i64;
        let (after, t) = w.run(head, &[tx], &[bill]);
        let t = &t[0];
        let expected = |text: &str| {
            text.split('/')
                .filter(|v| *v != "-")
                .map(|v| {
                    let value = match &v[1..] {
                        "-" => Value::Nil,
                        "S" => Value::Address(self.s),
                        n => Value::U8(num(n) as u8),
                    };
                    (v.as_bytes()[0], value)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(reads(t), expected(r[6]));
        assert_eq!(puts(t), expected(r[7]));
        assert_eq!(ctl(t, 1).count() as u64, num(r[15]));
        let frames = t.frames.iter();
        let entries = frames
            .filter(|f| matches!(f.initial.as_slice(), [Value::Tuple(_)]))
            .map(|f| match &f.initial[0] {
                Value::Tuple(t) if t.len() == 5 => 64,
                _ => 80,
            })
            .sum::<u64>();
        assert_eq!(48 + entries + 80 * u64::from(r[17] != "-"), num(r[25]));
        assert_eq!(zbal(&after, w.o), zbal(head, w.o) + num(r[19]));
        after
    }
}
#[test]
fn pen_earned_invoices() {
    paths::paths::<Pending>(
        "PEN",
        table(include_str!("../../../semantics/hvm/pending-nodes.tsv")),
        table(include_str!("../../../semantics/hvm/pending-edges.tsv")),
    );
}

impl Pending {
    fn request(&self,w:&World,op:&str,serial:u64)->Tx{
        let mut acts = vec![];
        let movement = |from, to, n| maincall([send(from, to, n * HAC), bc![END]].concat());
        let (signer, first, fallback) = match op {
            "revoke" | "renew" => (&w.i, admin(op), if op == "revoke" { 1 } else { 2 }),
            "old" | "fresh" => {
                acts.push(self.proof.clone());
                (
                    if op == "old" { &self.o } else { &self.n },
                    movement(self.s, w.v, 1),
                    if op == "old" { 3 } else { 4 },
                )
            }
            _ => {
                acts.push(message([op.starts_with("late") as u8]));
                let signer = if op.ends_with('O') { &self.o } else { &self.n };
                (
                    signer,
                    movement(w.v, addr(signer), if op == "collect" { 1 } else { 2 }),
                    match op {
                        "takeO" => 5,
                        "lateO" => 6,
                        "lateN" => 7,
                        "collect" => 8,
                        _ => unreachable!(),
                    },
                )
            }
        };
        acts.push(one(vec![first, pay(w.o, fallback)]));
        extra_tx(w, w.v, &[signer], serial, acts)
    }
}
fn layout_matrix(all:crate::s::layouts::Mode){
    let w=World::new("PEN");
    for profile in ["BOTH", "MOVE", "PIN", "WIDE"] {
        let setup=Pending::bind(&w,profile);
        crate::s::layouts::survey("PEN", profile,&w.chain,&setup.start(),w.p,Some(w.o),
            |op,serial|setup.request(&w,op,serial),
            |head,node|setup.check(&w,head,node),all);
    }
}
#[test]
fn sample_pending_cuts(){layout_matrix(crate::s::layouts::Mode::Triples(false))}
#[test]
#[cfg_attr(debug_assertions,ignore="Run every PEN layout in release")]
fn signed_pending_cuts(){layout_matrix(crate::s::layouts::Mode::Triples(true))}

#[test]
fn sample_pending_width(){layout_matrix(crate::s::layouts::Mode::Widths{sample:true,lane:0,lanes:1})}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_pending_width_0(){layout_matrix(crate::s::layouts::Mode::Widths{sample:false,lane:0,lanes:1})}

#[test]
fn signed_origin_pending() {
    super::signed_origin_receivers::graph::<Pending>(
        "PEN",
        table(include_str!("../../../semantics/hvm/pending-nodes.tsv")),
    );
}
