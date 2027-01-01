//! LIF. A live script lock resolves the current price. Each venue owns its
//! bookings even when parent code and a library perform the actual writes.
use super::*;
use vmwire::rt::Bytecode::*;
const X: u8 = b'x';
const R: u8 = b'r';
const G: u8 = b'g';
const K: u8 = b'k';
const S: u8 = b's';

fn cap(v: u8) -> ContractUserFunc {
    user(1, vec![], Some(ValueTy::U8), bc![PU8, v, RET])
}
fn mark(plus: bool) -> ContractUserFunc {
    user(
        2,
        vec![ValueTy::U8],
        Some(ValueTy::U8),
        if plus {
            bc![PU8, 4, ADD, RET]
        } else {
            bc![RET]
        },
    )
}
fn deferred(change: &str) -> Vec<u8> {
    let mut b = bc![PU8, K, NTCTL, 41, DUP];
    b.extend(read_counter(X));
    b.extend(bc![ADD, PU8, X, SWAP, SPUT, PU8, G, GGET]);
    b.extend(zero_if_absent());
    // Store n and g separately so a checks the old digits. All other kinds
    // append their mark to g, leaving no durable receipt of their own.
    b.extend(bc![ALLOC, 2, PUT, 1, PUT, 0]);
    let mut receipt = bc![PU8, R, GET1, SPUT];
    let codes = if change == "X" {
        [6, 8, 36, 63]
    } else {
        [2, 4, 32, 23]
    };
    for (i, n) in codes.iter().enumerate() {
        receipt.extend(bc![GET1, PU8, *n, EQ]);
        if i > 0 {
            receipt.extend(bc![OR]);
        }
    }
    receipt.extend(bc![NOT, RET]);
    b.extend(unless_skip(bc![GET0, P1, EQ], receipt));
    b.extend(bc![PU8, G, GET1, PU8, 10, MUL]);
    match change {
        "Y" => b.extend(bc![GET0, CALLUSEVIEW, 0, 0, 0, 0, 2]),
        "Ycap" => b.extend(bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1]),
        _ => b.extend(bc![GET0]),
    }
    b.extend(bc![ADD, GPUT, END]);
    b
}
fn authorize(w: &World, venue: u8) -> Vec<u8> {
    let mut code = main_is(w.p);
    match venue {
        5 => {
            code.extend(read_counter(R));
            code.extend(bc![PU8, 32, EQ, AND]);
        }
        6 => {
            code.extend(read_counter(X));
            code.extend(bc![P2, GE, AND]);
        }
        _ => (),
    }
    code.extend(bc![NOT, RET]);
    code
}
fn check_price(w: &World, lock: bool) -> Vec<u8> {
    let mut code = bc![ALLOC, 1];
    for n in 1..=4 {
        let i = if lock { 3 } else { 1 };
        let mut test = item(i);
        test.extend(literal(&zhu(n as u64 * HAC).encode()));
        test.extend(bc![EQ]);
        let mut then = vec![];
        if lock {
            then.extend(require_item(2, address_literal(w.a(6 - n % 2))));
        }
        then.extend(bc![PU8, n, PUT, 0]);
        code.extend(unless_skip(test, then));
    }
    code.extend(bc![GET0, TNIL, NOT, AST, GET0]);
    code
}
struct Booking {
    start: Snap,
    script: Address,
    proof: Act,
    images: Vec<ContractSto>,
}
impl Booking {
    fn new(w: &World) -> Self {
        let mut lock = main_is(w.p);
        lock.extend(bc![AST]);
        lock.extend(require_item(0, literal(&[0xaa])));
        lock.extend(require_item(1, bc![PU16, 0, 14]));
        lock.extend(item(4));
        lock.extend(bc![TNIL, AST]);
        lock.extend(check_price(w, true));
        lock.extend(bc![PU8, S, MGET]);
        lock.extend(zero_if_absent());
        lock.extend(bc![
            ADD,
            DUP,
            PU8,
            S,
            SWAP,
            MPUT,
            PNIL,
            CALLEXTVIEW,
            0,
            0,
            0,
            0,
            1,
            GT,
            RET
        ]);
        assert!(lock.len() <= 1024);
        let (script, proof) = proof_with(&lock, &[w.c(2)], 0xaa);
        let q = functions(image(vec![]), vec![cap(6)]);
        let mut l = functions(image(vec![(1, authorize(w, 2))]), vec![mark(true)]);
        l.inherit = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
        let n = functions(
            image(vec![]),
            vec![user(
                3,
                vec![ValueTy::U8],
                None,
                bc![
                    DUP, CBYTES, NTCTL, 21, NTCTL, 23, POP, PU8, K, SWAP, P2, PACKTUPLE, NTCTL, 48,
                    POP, PNIL, NTCTL, 2, POP, END
                ],
            )],
        );
        let mut payable = require_item(0, address_literal(script));
        payable.extend(check_price(w, false));
        payable.extend(bc![CALL, 5, 0, 0, 0, 0, 3, POP, END]);
        let mut provider = image(vec![(50, deferred("")), (65, payable)]);
        provider.library = ContractAddrListW1::from(vec![w.c(3)]).unwrap();
        let venue = |i| {
            let read = [bc![SGET], zero_if_absent(), bc![RET]].concat();
            let mut v = functions(
                image(vec![(1, authorize(w, i))]),
                vec![user(4, vec![ValueTy::Bytes], Some(ValueTy::U8), read)],
            );
            v.inherit = ContractAddrListW1::from(vec![w.c(4), w.c(3)]).unwrap();
            v.library = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
            v
        };
        let images = vec![q, l, n, provider, venue(5), venue(6)];
        assert!(images.iter().all(|img| img.size() <= 4096));
        let start = fund(
            &w.setup(&images, &[w.setup_tx(0, vec![pay(script, 32 * HAC)])]),
            w.p,
            1000 * HAC,
        );
        Self {
            start,
            script,
            proof,
            images,
        }
    }
    fn booking(&self, w: &World, text: &str) -> Act {
        let mut code = vec![];
        for letter in text.bytes() {
            let n = (letter - b'a' + 1) as u64;
            assert!((1..=4).contains(&n));
            code.extend(send(self.script, w.a(6 - (n as u32) % 2), n * HAC));
        }
        code.extend(bc![END]);
        maincall(code)
    }
    fn itinerary(&self, w: &World, h: u64, keep: bool) -> Vec<Act> {
        let mut first = [
            send(self.script, w.a(5), 3 * HAC),
            send(self.script, w.a(6), 2 * HAC),
        ]
        .concat();
        first.extend(if keep { bc![END] } else { bc![PTRUE, RET] });
        let inner = one(vec![maincall(first), self.booking(w, "bc")]);
        vec![
            self.proof.clone(),
            self.booking(w, "a"),
            one(vec![
                all(vec![inner, floor(w.a(5), h)]),
                self.booking(w, "d"),
                self.booking(w, "b"),
            ]),
        ]
    }
    fn read(&self, w: &World, amounts: [u8; 3], strict: bool) -> Act {
        let mut code = bc![PTRUE];
        for (idx, (target, key)) in [(1, X), (2, X), (1, R)].iter().enumerate() {
            code.extend(bc![
                PBUF,
                1,
                *key,
                CALLEXTVIEW,
                *target,
                0,
                0,
                0,
                4,
                PU8,
                amounts[idx],
                EQ,
                AND
            ]);
        }
        for (index, amount) in amounts[..2].iter().enumerate() {
            code.extend(q(w.a(5 + index as u32)));
            code.extend(literal(&(*amount as u64 * HAC).to_be_bytes()));
            code.extend(bc![CU64, EQ, AND]);
        }
        if strict {
            code.extend(bc![NOT, RET]);
        } else {
            let mut yes = inline(addr(&w.i), 1);
            yes.extend(bc![END]);
            code.extend(bc![NOT, BRS, yes.len()]);
            code.extend(yes);
            code.extend(inline(w.o, 2));
            code.extend(bc![END]);
        }
        maincall(code)
    }
    fn transaction(
        &self,
        w: &World,
        request: &str,
        index: u64,
        short: bool,
        images: &mut [ContractSto],
    ) -> Tx {
        let m = |s| self.booking(w, s);
        let e = |target: usize, op: &str| {
            let (hooks, methods) = match op {
                "X" | "Y" | "Ycap" => (vec![(50, deferred(op))], vec![]),
                "Z" | "Z+" => (vec![], vec![mark(op == "Z+")]),
                _ => (vec![], vec![cap(at(op, "U") as u8)]),
            };
            edit(
                w.a(target as u32 + 1),
                images[target].metas.revision.uint() + 1,
                hooks,
                methods,
            )
        };
        let mut acts = vec![];
        for op in request.split_whitespace() {
            match op {
                "T" | "T+" | "T[5]" => {
                    acts.extend(self.itinerary(w, if op == "T[5]" { 5 } else { 4 }, op == "T+"))
                }
                "W" => acts.push(self.proof.clone()),
                "K[M(bb),M(d)]" => acts.push(one(vec![m("bb"), m("d")])),
                "K[M(bb),M(d),M(b)]" => acts.push(one(vec![m("bb"), m("d"), m("b")])),
                "K[M(b),M(c),M(a)]" => acts.push(one(vec![m("b"), m("c"), m("a")])),
                "K[M(b),M(c),V(1,2,2),M(a)]" => acts.push(one(vec![
                    m("b"),
                    m("c"),
                    self.read(w, [1, 2, 2], false),
                    m("a"),
                ])),
                "K[All[M(bc),V!(4,2,32)],M(d)]" => acts.push(one(vec![
                    all(vec![m("bc"), self.read(w, [4, 2, 32], true)]),
                    m("d"),
                ])),
                "K[M(bc),M(d)]" => acts.push(one(vec![m("bc"), m("d")])),
                "K[M(bc),U4]" => acts.push(one(vec![m("bc"), e(1, "U4")])),
                "K[M(bc),W]" => acts.push(one(vec![m("bc"), self.proof.clone()])),
                "K[All[K[K[M(ab)]],H1],M(d)]" => acts.push(one(vec![
                    all(vec![one(vec![one(vec![m("ab")])]), floor(w.a(5), 1)]),
                    m("d"),
                ])),
                _ if op.starts_with("M(") => acts.push(m(&op[2..op.len() - 1])),
                _ if op.starts_with('V') => {
                    let values = op
                        .split_once('(')
                        .unwrap()
                        .1
                        .trim_end_matches(')')
                        .split(',')
                        .map(|n| num(n) as u8)
                        .collect::<Vec<_>>();
                    acts.push(self.read(w, values.try_into().unwrap(), op.starts_with("V!")));
                }
                _ => {
                    let target = match op {
                        "X" => 4,
                        "Y" | "Ycap" => 5,
                        _ => 1,
                    };
                    acts.push(e(target, op));
                }
            }
        }
        for act in &acts {
            if let Act::ContractUpdate(u) = act {
                let i = (0..6).find(|&i| w.a(i + 1) == u.address).unwrap();
                assert!(u.edit.size() <= 2048);
                merge(&mut images[i as usize], act);
            }
        }
        let list = if request.contains('V') {
            vec![w.p, w.a(5), w.a(6)]
        } else {
            vec![]
        };
        let tx = signed(
            3,
            &[&w.sponsor],
            &list,
            zhu(FEE),
            if short { 1 } else { 99 },
            NOW - 30 + index,
            acts,
        );
        assert!(tx.bytes().len() <= 8192);
        tx
    }
}

fn reject(id: u64) -> &'static str {
    match id {
        18 | 49 => "S11.short",
        19 => "lock.true",
        20 | 22 => "IntentAlreadyOpen",
        26..=28 | 51 | 52 => "M.true",
        31..=34 | 41 | 42 => "Change.true",
        53 => "W.lookup",
        54 => "W.duplicate",
        55 => "top.guard",
        56..=57 => "precheck",
        58 => "TX",
        60 => "Ycap",
        4..=6 | 9 | 35 | 36 | 43 | 47 | 48 | 50 => "D.true",
        _ => panic!("unmapped stop {id}"),
    }
}
fn verify_cost(text: &str, t: &Report) {
    if text.contains("precheck") || text.contains("static admission") {
        assert!(t.frames.is_empty());
        return;
    }
    if text == "G" {
        assert_eq!(sites(t, ACTENV as u8).count(), 1);
        return;
    }
    let cost = text.split('+').next().unwrap();
    let [m, w, p, d, j] = match cost {
        "T6" => [3, 5, 5, 3, 5],
        "T5" => [4, 6, 4, 2, 6],
        "T4" => [5, 7, 4, 2, 7],
        "T3" => [5, 6, 3, 2, 7],
        "T2" => [5, 5, 1, 0, 7],
        "V" | "V!" => [0; 5],
        _ => {
            let mut it = cost
                .split_once("E(")
                .unwrap()
                .1
                .split(')')
                .next()
                .unwrap()
                .split(',');
            std::array::from_fn(|_| num(it.next().unwrap()))
        }
    };
    let books = t
        .frames
        .iter()
        .filter(|f| f.code.starts_with(&bc![PBUF, 45]))
        .count() as u64;
    let n = |width| {
        t.frames
            .iter()
            .filter(|f| matches!(f.initial.as_slice(),[Value::Tuple(v)] if v.len()==width))
            .count() as u64
    };
    let drains = ctl(t, 41).count() as u64;
    let dispatched = sites(t, ACTION as u8)
        .filter(|(f, s)| f.code[s.pc + 1] == 14)
        .count();
    assert_eq!(
        [books, n(5), n(2), drains, t.cost[3] as u64 / 40],
        [m, w, p, d, j],
        "{text}"
    );
    assert_eq!(t.cost[3], (40 * j) as i64);
    assert_eq!(dispatched as u64, w + u64::from(text.contains("plus one")));
    assert_eq!(ctl(t, 21).count() as u64, p);
    if text.contains('V') {
        assert_eq!(
            sites(t, CALLEXTVIEW as u8)
                .filter(|(f, s)| f.code[s.pc + 1] != 0)
                .count(),
            3
        );
        assert_eq!(sites(t, ACTVIEW as u8).count(), 2);
    }
    let reads = sites(t, SGET as u8)
        .filter(|(_, s)| reply(s) != Some(&Value::Nil))
        .count();
    assert_eq!(t.cost[2], (puts(t).len() * 64 + reads * 8) as i64);
    assert!(t.cost[0] >= (48 * m + 64 * w + 80 * (p + d) + 49 * dispatched as u64) as i64);
}
fn run(w: &World, b: &Booking, r: &Row) {
    let id = at(r[0], "LIF-");
    let mut head = b.start.clone();
    let mut models = b.images.clone();
    let mut serial = 0;
    let mut edits = vec![];
    let mut blocks = r[7].split(" // ");
    for raw_cost in r[12].split(" // ") {
        let requests = blocks.next().unwrap();
        let reject_block = raw_cost.starts_with("!(");
        let cost = if reject_block {
            &raw_cost[2..raw_cost.len() - 1]
        } else {
            raw_cost
        };
        let mut staged = models.clone();
        let mut names = vec![];
        let mut txs = vec![];
        for request in requests.split(" / ") {
            txs.push(b.transaction(
                w,
                request,
                serial,
                id == 58 && request.starts_with("W "),
                &mut staged,
            ));
            names.push(request);
            serial += 1;
        }
        let terms: Vec<_> = cost.split(" / ").collect();
        let bills: Vec<_> = terms
            .iter()
            .enumerate()
            .map(|(i, term)| {
                let last = reject_block && i + 1 == terms.len();
                let delta = if term.contains('V') && !term.contains("V!") {
                    if term.contains('+') { -2 } else { -1 }
                } else {
                    0
                };
                Bill::subtotal(if last { reject(id) } else { "-" }, delta)
            })
            .collect();
        let (after, reports) = w.run(&head, &txs, &bills);
        for (t, term) in reports.iter().zip(terms) {
            verify_cost(term, t);
        }
        if !reject_block {
            for (name, tx) in names.iter().zip(&txs) {
                if let [Act::ContractUpdate(_)] = tx.tx().actions() {
                    edits.push(*name);
                }
            }
            models = staged;
        }
        head = after;
        for (i, image) in models.iter().enumerate() {
            check_image(&head, w.c(i as u32 + 1), image);
        }
    }
    assert!(blocks.next().is_none());
    assert_eq!(r[8] == "REJECT", r[12].contains("!("));
    let mut words = r[10].split_whitespace();
    let mut amounts = words.next().unwrap().trim_matches(['[', ']']).split(',');
    let (a, bb, receipt) = (
        num(amounts.next().unwrap()),
        num(amounts.next().unwrap()),
        amounts.next().unwrap(),
    );
    assert_eq!(zbal(&head, w.a(5)), a * HAC);
    assert_eq!(zbal(&head, w.a(6)), bb * HAC);
    assert_eq!(zbal(&head, b.script), (32 - a - bb) * HAC);
    let mut keys = vec![];
    if a > 0 {
        keys.push((X, Value::U8(a as u8)));
    }
    let r_val = if receipt == "Ø" {
        0
    } else {
        num(receipt) as u8
    };
    if receipt != "Ø" {
        keys.push((R, Value::U8(r_val)));
    }
    state_is(&head, w.c(5), &keys);
    keys.clear();
    if bb > 0 {
        keys.push((X, Value::U8(bb as u8)));
    }
    state_is(&head, w.c(6), &keys);
    let (mut c, mut f) = (0, 0);
    let mut expected = vec![];
    for token in words {
        match token {
            "C" => c += 1,
            "F" => f += 2,
            s => expected.push(s),
        }
    }
    assert_eq!(edits, expected);
    assert_eq!(zbal(&head, addr(&w.i)), c);
    assert_eq!(zbal(&head, w.o), f);
    let probe = signed(
        3,
        &[&w.sponsor],
        &[w.p, w.a(5), w.a(6)],
        zhu(FEE),
        99,
        NOW - 1,
        vec![b.read(w, [a as u8, bb as u8, r_val], true)],
    );
    let (after, _) = w.run(&head, &[probe], &[Bill::subtotal("-", 0)]);
    assert_eq!(zbal(&after, b.script), zbal(&head, b.script));
}
#[test]
fn lif_bookings() {
    let w = World::new("lif");
    let b = Booking::new(&w);
    for r in cases("LIF") {
        verify(r[0], "BLOCK", || run(&w, &b, &r));
    }
    finish();
}

#[test]
fn signed_origin_booking() {
    let w = World::new("lif");
    verify("ORIGIN.LIF", "BLOCK", || {
        let booking = Booking::new(&w);
        super::signed_origin_receivers::root(&booking.start);
    });
    finish();
}

#[path = "signed_origin_lif.rs"]
mod signed_origin_lif;
