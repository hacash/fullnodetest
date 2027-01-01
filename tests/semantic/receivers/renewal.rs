//! GRT. The lock asks the merchant through a library on each attempted debit.
use super::*;
use paths::Model;
use vmwire::rt::Bytecode::*;
pub(super) const E: u8 = b'e';
const S: u8 = b's';
pub(super) fn merchant_methods(
    w: &World,
    key: u8,
    first: u8,
    allow_three: bool,
) -> Vec<ContractUserFunc> {
    let mut init = sign_check(addr(&w.i));
    init.extend(bc![
        AST, PU8, key, SGET, TNIL, AST, PU8, key, SWAP, SPUT, PU8, E, PU8, first, SPUT, END
    ]);
    let mut change = main_is(w.p);
    change.extend(sign_check(addr(&w.i)));
    change.extend(bc![
        AND, AST, ALLOC, 2, PUT, 0, PU8, E, SGET, PUT, 1, GET0, P0, EQ, GET1, P1, EQ
    ]);
    if allow_three {
        change.extend(bc![GET1, P3, EQ, OR]);
    }
    change.extend(bc![
        AND, GET0, P2, EQ, GET1, P0, EQ, AND, OR, BRS, 2, PTRUE, RET, PU8, E, GET0, SPUT, PFALSE,
        RET
    ]);
    vec![
        user(1, vec![ValueTy::Address], None, init),
        user(2, vec![ValueTy::U8], Some(ValueTy::Bool), change),
        user(3, vec![], Some(ValueTy::U8), bc![PU8, E, SGET, RET]),
    ]
}
pub(super) fn lock_header(w: &World) -> Vec<u8> {
    [
        main_is(w.p),
        bc![AST],
        require_item(0, literal(&[0xaa])),
        require_item(1, bc![PU16, 0, 14]),
        require_item(2, address_literal(w.v)),
        singles(item(3)),
        item(4),
        bc![TNIL, AST],
        digit(3),
        bc![CALLUSEVIEW, 0, 0, 0, 0, 1, RET],
    ]
    .concat()
}
pub(super) fn init(w: &World, s: Address) -> Tx {
    extra_tx(
        w,
        w.v,
        &[&w.i],
        0,
        vec![maincall(
            [address_literal(s), bc![CALLEXT, 1, 0, 0, 0, 1, POP, END]].concat(),
        )],
    )
}
pub(super) fn admin(op: &str) -> Act {
    maincall(bc![
        PU8,
        if op == "revoke" { 0 } else { 2 },
        CALLEXT,
        1,
        0,
        0,
        0,
        2,
        RET
    ])
}
pub(super) fn library(w: &World, code: Vec<u8>) -> ContractSto {
    let mut lib = functions(
        image(vec![(0, bc![PU8, E, PU8, 7, SPUT, END])]),
        vec![user(1, vec![ValueTy::U8], Some(ValueTy::Bool), code)],
    );
    lib.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    lib
}

struct Renewal {
    start: Snap,
    s: Address,
    proof: Act,
    o: Account,
    n: Account,
    lock: Vec<u8>,
}
impl Model for Renewal {
    fn bind(w: &World, profile: &str) -> Self {
        let (o, n) = (account("GRT old"), account("GRT new"));
        let mut code = bc![ALLOC, 2, PUT, 0];
        for (a, amount) in [(&o, 1), (&n, 2)] {
            code.extend(unless_skip(
                bc![GET0, PU8, amount, EQ],
                [sign_check(addr(a)), bc![AST]].concat(),
            ));
        }
        code.extend(bc![
            PNIL,
            CALLEXTVIEW,
            0,
            0,
            0,
            0,
            3,
            PUT,
            1,
            GET0,
            GET1,
            EQ
        ]);
        if profile == "UNION" {
            code.extend(bc![GET0, P1, EQ, GET1, P2, EQ, AND, OR]);
        }
        code.extend(bc![NOT, RET]);
        let lib = library(w, code);
        let lock = lock_header(w);
        let (s, proof) = proof_with(&lock, &[w.c(2)], 0xaa);
        let mut pay_code = require_item(0, bc![PU8, S, SGET]);
        pay_code.extend(singles(item(1)));
        pay_code.extend(bc![
            PU8, E, SGET, DUP, P1, GE, AST, DUP, P2, LE, AST, P2, ADD, PU8, E, SWAP, SPUT
        ]);
        pay_code.extend(when_amount(1, 2, bc![PNIL, NTCTL, 1, POP]));
        pay_code.extend(bc![END]);
        let d = bc![
            PU8, E, SGET, PU8, 4, EQ, AST, PNIL, ACTVIEW, 0x22, PBUF, 1, 1, EQ, RET
        ];
        let merchant = functions(
            image(vec![(50, d), (65, pay_code)]),
            merchant_methods(w, S, 1, true),
        );
        let start = fund(
            &w.setup(
                &[merchant, lib],
                &[w.setup_tx(0, vec![pay(s, 5 * HAC)]), init(w, s)],
            ),
            w.p,
            100 * HAC,
        );
        Self {
            start,
            s,
            proof,
            o,
            n,
            lock,
        }
    }
    fn start(&self) -> Snap {
        self.start.clone()
    }
    fn check(&self, w: &World, head: &Snap, node: &Row) {
        w.status(
            head,
            &[
                (E, Value::U8(num(node[6]) as u8)),
                (S, Value::Address(self.s)),
            ],
        );
        state_is(head, w.c(2), &[(E, Value::U8(7))]);
        assert_eq!(zbal(head, self.s), num(node[7]) * HAC);
        assert_eq!(zbal(head, w.v), num(node[8]) * HAC);
        assert_eq!(num(node[8]), num(node[14]) + num(node[15]) + num(node[16]));
        assert_eq!(node[5] == "1", node[16] == "0");
    }
    fn run(&self, w: &World, head: &Snap, r: &Row, serial: u64) -> Snap {
        let op = r[2];
        let spend = |n| {
            one(vec![
                maincall([send(self.s, w.v, n * HAC), bc![END]].concat()),
                pay(w.o, n),
            ])
        };
        let (extra, acts) = match op {
            "revoke" | "renew" => (
                vec![&w.i],
                vec![one(vec![
                    admin(op),
                    pay(w.o, if op == "revoke" { 4 } else { 5 }),
                ])],
            ),
            "old" => (
                vec![&self.o],
                vec![message([0]), self.proof.clone(), spend(1)],
            ),
            "fresh" => (
                vec![&self.n],
                vec![message([0]), self.proof.clone(), spend(2)],
            ),
            "batch" => (
                vec![&self.o, &self.n],
                vec![message([1]), self.proof.clone(), spend(1), spend(2)],
            ),
            _ => unreachable!(),
        };
        let tx = extra_tx(w, w.v, &extra, serial, acts);
        let bitmap = match r[11] {
            "01/02" => "01+02",
            "02/01" => "02+01",
            "02/02" => "02+02",
            s => s,
        };
        let mut bill = Bill::subtotal(
            if r[4] == "ACCEPT" { "-" } else { "D.true" },
            -(num(r[14]) as i64),
        )
        .selected(bitmap);
        bill.cost[3] = 40 * num(r[17]) as i64;
        bill.cost[2] = num(r[19]) as i64;
        let (after, reps) = w.run(head, &[tx], &[bill]);
        let t = &reps[0];
        let reads = sites(t, CALLEXTVIEW as u8)
            .map(|(_, s)| reply(s).cloned())
            .collect::<Vec<_>>();
        let values = r[7]
            .split('/')
            .filter(|s| *s != "-")
            .map(|s| Some(Value::U8(num(s) as u8)))
            .collect::<Vec<_>>();
        assert_eq!(reads, values);
        let locks: Vec<_> = t
            .frames
            .iter()
            .filter(|f| f.code == self.lock)
            .map(|f| f.returned.clone())
            .collect();
        assert_eq!(
            locks,
            r[8].split('/')
                .filter(|s| *s != "-")
                .map(|s| Some(Value::Bool(s == "true")))
                .collect::<Vec<_>>()
        );
        let d = ctl(t, 1).count() as u64;
        assert_eq!(d, u64::from(r[12] != "-"));
        assert_eq!(
            48 * if op == "batch" { 2 } else { 1 }
                + 64 * locks.len() as u64
                + 80 * (d + u64::from(num(r[9]) > 0)),
            num(r[18])
        );
        assert_eq!(zbal(&after, w.o) - zbal(head, w.o), num(r[14]));
        assert_eq!(zbal(&after, w.v) - zbal(head, w.v), num(r[15]) * HAC);
        if r[10] == "-" {
            assert!(puts(t).is_empty());
        } else {
            assert_eq!(puts(t), vec![(E, Value::U8(num(r[10]) as u8))]);
        }
        after
    }
}
#[test]
fn grt_grant_renewal() {
    paths::paths::<Renewal>(
        "GRT",
        table(include_str!("../../../semantics/hvm/grant-nodes.tsv")),
        table(include_str!("../../../semantics/hvm/grant-edges.tsv")),
    );
}

#[test]
fn signed_origin_renewal() {
    super::signed_origin_receivers::graph::<Renewal>(
        "GRT",
        table(include_str!("../../../semantics/hvm/grant-nodes.tsv")),
    );
}
