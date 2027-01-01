//! ORD. The queue is stored as a base-four U8. The independent owed word
//! comes from retained enrollment, payment and refund actions.
use super::*;
use paths::Model;
use vmwire::rt::Bytecode::*;
const M: u8 = b'm';
const Q: u8 = b'q';
const DIGITS: [u8; 3] = [1, 2, 3];

fn payable(w: &World, profile: &str) -> Vec<u8> {
    let mut b = require_item(0, address_literal(w.p));
    b.extend(bc![ALLOC, 3]);
    b.extend(digit(1));
    b.extend(bc![PUT, 0]);
    for n in DIGITS {
        b.extend(when(
            bc![GET0, PU8, n, EQ],
            require_item(1, literal(&zhu(u64::from(n) * HAC).encode())),
        ));
    }
    b.extend(bc![
        P1, GET0, P1, SUB, BSHL, PUT, 1, PU8, M, SGET, PUT, 2, GET2, GET1, BAND, P0, EQ, BRS, 2,
        PTRUE, RET, PU8, M, GET2, GET1, ADD, SPUT
    ]);
    if matches!(profile, "MERGE" | "SHARED") {
        b.extend(bc![
            PU8, Q, PU8, Q, SGET, DUP, PU8, 16, LT, AST, PU8, 4, MUL, GET0, ADD, SPUT
        ]);
        if profile == "MERGE" {
            b.extend(bc![P1, NTCTL, 81, NOT, BRS, 4]);
        }
        b.extend(bc![PNIL, NTCTL, 1, POP]);
    } else {
        b.extend(bc![GET0, CBYTES, NTCTL, 21, NTCTL, 1, POP]);
    }
    b.extend(bc![END]);
    b
}
// Set local 2 to the weight of the first base-four digit.
fn leading() -> Vec<u8> {
    let mut b = bc![P1, PUT, 2];
    for n in [4, 16] {
        b.extend(when(bc![GET1, PU8, n, GE], bc![PU8, n, PUT, 2]));
    }
    b
}
fn deferred(profile: &str) -> Vec<u8> {
    let mut b = bc![ALLOC, 4];
    if matches!(profile, "MERGE" | "SHARED") {
        b.extend(bc![PU8, M, SGET, PUT, 0, PU8, Q, SGET, PUT, 1]);
        for i in [1, 4, 16] {
            b.extend(bc![GET1, PU8, i, DIV, PU8, 4, MOD, PUT, 2]);
            b.extend(when(
                bc![GET2, P0, GT],
                bc![GET0, P1, GET2, P1, SUB, BSHL, BAND, P0, GT, AST],
            ));
        }
    } else {
        b.extend(bc![
            PNIL, NTCTL, 28, P0, BYTE, PUT, 0, PU8, Q, SGET, DUP, PU8, 16, LT, AST, PUT, 1, PU8, Q
        ]);
        match profile {
            "APPEND" => b.extend(bc![GET1, PU8, 4, MUL, GET0, ADD]),
            "FRONT" => {
                // Insertion weight is 1, 4, or 16 before the older word.
                b.extend(bc![P1, PUT, 2]);
                for n in [1, 4] {
                    b.extend(when(bc![GET1, PU8, n, GE], bc![PU8, n * 4, PUT, 2]));
                }
                b.extend(bc![GET0, GET2, MUL, GET1, ADD]);
            }
            "SUFFIX" => {
                b.extend(bc![P1, MGET]);
                b.extend(zero_if_absent());
                b.extend(bc![
                    PUT, 2, P1, GET2, P1, ADD, MPUT, GET2, P2, MUL, PUT, 2, P1, GET2, BSHL, PUT, 3
                ]);
                // q = prefix * 4^n + suffix. Insert before the last n digits.
                b.extend(bc![
                    GET1, GET3, DIV, PU8, 4, MUL, GET0, ADD, GET3, MUL, GET1, GET3, MOD, ADD
                ]);
            }
            _ => unreachable!(),
        }
        b.extend(bc![SPUT]);
    }
    b.extend(bc![
        PNIL, ACTVIEW, 0x22, PUT, 3, GET3, P0, BYTE, PU8, b'L', EQ
    ]);
    if !matches!(profile, "MERGE" | "SHARED") {
        b.extend(bc![GET3, P1, BYTE, GET0, EQ, AND]);
    }
    b.extend(bc![NOT, BRS, 2, PTRUE, RET, END]);
    b
}
fn permit(w: &World, people: &[Address; 3]) -> Vec<u8> {
    let mut b = main_is(w.p);
    b.extend(bc![
        AST, ALLOC, 4, PNIL, ACTVIEW, 0x22, PUT, 3, GET3, P1, BYTE, PUT, 0
    ]);
    for n in DIGITS {
        let mut validate = require_item(1, literal(&zhu(u64::from(n) * HAC).encode()));
        validate.extend(when(
            bc![GET3, P0, BYTE, PU8, b'P', EQ],
            require_item(0, address_literal(people[usize::from(n - 1)])),
        ));
        validate.extend(when(
            bc![GET3, P0, BYTE, PU8, b'C', EQ],
            require_item(0, address_literal(w.p)),
        ));
        b.extend(when(bc![GET0, PU8, n, EQ], validate));
    }
    b.extend(bc![PU8, M, SGET, PU8, Q, SGET, PUT, 1]);
    let mut serve = leading();
    serve.extend(bc![
        GET1, GET2, DIV, GET0, EQ, BRS, 2, PTRUE, RET, PU8, Q, GET1, GET2, MOD, SPUT, END
    ]);
    b.extend(when(bc![GET3, P0, BYTE, PU8, b'P', EQ], serve));
    b.extend(bc![GET3, P0, BYTE, PU8, b'C', EQ, AST, PUT, 3]);
    for unit in [1, 4, 16] {
        let test = bc![GET1, PU8, unit, DIV, PU8, 4, MOD, GET0, EQ];
        let remove = bc![
            PU8,
            Q,
            GET1,
            PU8,
            unit * 4,
            DIV,
            PU8,
            unit,
            MUL,
            GET1,
            PU8,
            unit,
            MOD,
            ADD,
            SPUT,
            PU8,
            M,
            GET3,
            P1,
            GET0,
            P1,
            SUB,
            BSHL,
            SUB,
            SPUT,
            END
        ];
        b.extend(when(test, remove));
    }
    b.extend(bc![PTRUE, RET]);
    b
}

struct Order {
    people: [Address; 3],
    start: Snap,
    d: Vec<u8>,
}
impl Model for Order {
    fn bind(w: &World, profile: &str) -> Self {
        let people = ["ORD X", "ORD Y", "ORD Z"].map(|label| addr(&account(label)));
        let d = deferred(profile);
        let img = image(vec![
            (0, bc![PU8, M, P0, SPUT, PU8, Q, P0, SPUT, END]),
            (50, d.clone()),
            (55, permit(w, &people)),
            (65, payable(w, profile)),
        ]);
        let start = fund(&w.setup(&[img], &[]), w.p, 100 * HAC);
        Self { people, start, d }
    }
    fn start(&self) -> Snap {
        self.start.clone()
    }
    fn check(&self, w: &World, head: &Snap, r: &Row) {
        let word = r[7].trim_matches('-');
        let packed = word.bytes().fold(0, |acc, n| acc * 4 + n - b'0');
        assert_eq!(u64::from(packed), num(r[8]));
        w.status(
            head,
            &[(M, Value::U8(num(r[6]) as u8)), (Q, Value::U8(packed))],
        );
        assert_eq!(zbal(head, w.v), num(r[10]) * HAC);
        for (i, a) in self.people.iter().enumerate() {
            assert_eq!(zbal(head, *a), num(r[11 + i]) * HAC);
        }
        let sum = r[14]
            .trim_matches('-')
            .bytes()
            .map(|n| u64::from(n - b'0'))
            .sum::<u64>();
        assert_eq!(sum, num(r[10]));
    }
    fn run(&self, w: &World, head: &Snap, r: &Row, serial: u64) -> Snap {
        let op = r[2].as_bytes();
        let mode = op[0];
        let i = op[1] - b'0';
        let j = if op.len() == 3 { op[2] - b'0' } else { 0 };
        let book = |n| pay(w.v, u64::from(n) * HAC);
        let fallback = pay(w.o, 1);
        let actions = match mode {
            b'P' | b'C' => {
                let recipient = if mode == b'P' {
                    self.people[usize::from(i - 1)]
                } else {
                    w.p
                };
                let amount = u64::from(i) * HAC;
                let body = [
                    q(w.v),
                    u64_literal(amount),
                    bc![GE, BRS, 2, PTRUE, RET],
                    send(w.v, recipient, amount),
                    bc![END],
                ]
                .concat();
                vec![maincall(body), fallback]
            }
            b'R' => vec![
                all(vec![book(i), book(j), maincall(bc![PTRUE, RET])]),
                all(vec![book(j), book(i)]),
                fallback,
            ],
            b'J' if j == 0 => vec![book(i), fallback],
            _ => vec![all(vec![book(i), book(j)]), fallback],
        };
        let tx = w.tx(99, serial, None, vec![message([mode, i, j]), one(actions)]);
        let delta = match r[11] {
            "book" => -(i64::from(i + j) * HAC as i64),
            "refund" => i64::from(i) * HAC as i64,
            "fallback" => -1,
            _ => 0,
        };
        let stop = match r[11] {
            "late" => "D.true",
            "duplicate" => "DeferredError",
            _ => "-",
        };
        let bitmap = if r[11] == "book" && j != 0 {
            if mode == b'R' { "03+02" } else { "03+01" }
        } else {
            r[8]
        };
        let mut bill = Bill::subtotal(stop, delta).selected(bitmap);
        bill.cost[2] = num(r[17]) as i64;
        bill.cost[3] = num(r[13]) as i64 * 40;
        let (after, reps) = w.run(head, &[tx], &[bill]);
        let t = &reps[0];
        let n = |width| {
            t.frames
                .iter()
                .filter(|f| matches!(f.initial.as_slice(),[Value::Tuple(v)] if v.len()==width))
                .count() as u64
        };
        let mains = t.frames.iter().filter(|f| f.initial.is_empty()).count() as u64;
        let d = t.frames.iter().filter(|f| f.code == self.d).count() as u64;
        assert_eq!(48 * mains + 80 * (d + n(2)), num(r[14]));
        assert_eq!(d, r[9].trim_matches('-').len() as u64);
        let kinds = ctl(t, 28)
            .map(|s| match reply(s) {
                Some(Value::Bytes(k)) => char::from(b'0' + k[0]),
                _ => panic!("expected captured kind"),
            })
            .collect::<String>();
        if !kinds.is_empty() {
            assert_eq!(kinds, r[9]);
        }
        assert_eq!(ctl(t, 1).count(), r[7].replace(['/', '-'], "").len());
        assert_eq!(reads(t).len() as u64, num(r[15]));
        assert_eq!(puts(t).len() as u64, num(r[16]));
        let writes = puts(t)
            .into_iter()
            .filter_map(|(k, v)| match (k, v) {
                (Q, Value::U8(n)) => Some(n),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            writes,
            r[10]
                .split('>')
                .filter(|s| *s != "-")
                .map(|n| num(n) as u8)
                .collect::<Vec<_>>()
        );
        assert_eq!(zbal(&after, w.o), zbal(head, w.o) + num(r[12]));
        after
    }
}
#[test]
fn ord_owed_queue() {
    paths::paths::<Order>(
        "ORD",
        table(include_str!("../../../semantics/hvm/order-nodes.tsv")),
        table(include_str!("../../../semantics/hvm/order-edges.tsv")),
    );
}

#[test]
fn signed_origin_order() {
    super::signed_origin_receivers::graph::<Order>(
        "ORD",
        table(include_str!("../../../semantics/hvm/order-nodes.tsv")),
    );
}
