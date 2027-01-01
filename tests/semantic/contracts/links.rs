//! LNK bindings. The planner below works on the proposed records and the
//! signed request sequence before any focal execution. It predicts the
//! resolver path, ordered key accesses, reached opcodes and cold entries.
use super::*;
use Value::{U8, U16};
use protocol::transfer::TransferHacTo;
use std::collections::BTreeMap;

const Q: usize = 0;
const P: usize = 1;
const L: usize = 2;
const K: usize = 3;
const A: usize = 4;
const B: usize = 5;
const C: usize = 6;
const NAMES: &[u8; 7] = b"QPLKABC";
fn pos(c: u8) -> usize {
    NAMES.iter().position(|&n| n == c).unwrap()
}
fn ask(i: usize) -> ContractUserFunc {
    no_args(
        3,
        bc![
            PU8,
            match i {
                Q => 11,
                L => 21,
                K => 31,
                _ => unreachable!(),
            },
            RET
        ],
    )
}
fn forward(n: u8, mode: &str) -> ContractUserFunc {
    let mut body = bc![
        if mode == "use" {
            CALLUSEVIEW
        } else {
            CALLEXTVIEW
        },
        if mode == "e" { 1 } else { 0 },
        0,
        0,
        0,
        2
    ];
    body.push(RET as u8);
    typed(
        n,
        !mode.contains('i'),
        &[if matches!(mode, "u" | "iu") {
            ValueTy::U8
        } else {
            ValueTy::U16
        }],
        Some(ValueTy::U8),
        body,
    )
}
fn t() -> ContractUserFunc {
    typed(
        2,
        true,
        &[ValueTy::U16],
        Some(ValueTy::U8),
        bc![PU8, b's', SGET, RET],
    )
}
fn tag(v: u8) -> ContractUserFunc {
    typed(9, false, &[], Some(ValueTy::U8), bc![PU8, v, RET])
}
fn wrapper(n: u8, view: bool) -> ContractUserFunc {
    let mut body = match n {
        5 | 7 | 8 => bc![
            CALL,
            match n {
                5 => 8,
                7 => 10,
                _ => 11,
            },
            0,
            0,
            0,
            0,
            4
        ],
        6 => bc![CALLSELFVIEW, 0, 0, 0, 4],
        10 | 11 => bc![if view { CALLEXTVIEW } else { CALLEXT }, 0, 0, 0, 0, 4],
        _ => unreachable!(),
    };
    body.extend(bc![DUP, PU8, b'k', SWAP, SPUT, RET]);
    typed(n, true, &[ValueTy::U16], Some(ValueTy::U8), body)
}
fn write_hook(name: &str) -> ContractAbstCall {
    let append = name.starts_with('J');
    let mut body = bc![
        PU8,
        if append { b'j' } else { b'h' },
        PNIL,
        CALLSELFVIEW,
        0,
        0,
        0,
        9,
        SPUT
    ];
    if !append {
        body.extend(bc![PU8, b'p', PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3, SPUT]);
    }
    body.extend(match name {
        "gate" => bc![PU8, b'p', SGET, PU8, 31, EQ, RET],
        "gv" => bc![PU16, 0, 255, CALL, 8, 0, 0, 0, 0, 4, POP, END],
        "Gtrue" | "Jtrue" => bc![PTRUE, RET],
        _ => bc![END],
    });
    hook(if append { 2 } else { 1 }, body)
}
fn payable(name: &str) -> ContractAbstCall {
    let mut body = bc![PU8, b'y'];
    if name == "Yv" {
        body.extend(bc![PU16, 0, 255, CALL, 8, 0, 0, 0, 0, 4]);
    } else {
        body.extend(bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3]);
    }
    body.extend(if name == "Ytrue" {
        bc![SPUT, PTRUE, RET]
    } else {
        bc![SPUT, END]
    });
    hook(65, body)
}
fn cut(chain: bool, wide: bool) -> ContractUserFunc {
    let body = bc![
        ALLOC,
        1,
        P3,
        PUT,
        0,
        HGROW,
        1,
        PU8,
        4,
        HWRITEX,
        0,
        P2,
        SWAP,
        CODE_CALL,
        0,
        0,
        0,
        0,
        if chain { 16 } else { 15 },
        PU8,
        99,
        RET
    ];
    typed(
        14,
        true,
        &[ValueTy::U16],
        Some(if wide { ValueTy::U16 } else { ValueTy::U8 }),
        body,
    )
}
fn take(chain: bool, mode: &str) -> ContractUserFunc {
    let mut body = vec![];
    if !chain {
        body.extend(bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3, CU16, ADD]);
    }
    body.extend(bc![
        GET0, CU16, ADD, HREADU, 0, CU16, ADD, DUP, PU8, b'z', SWAP, SPUT, RET
    ]);
    typed(
        if chain { 17 } else { 15 },
        false,
        &[if mode == "narrow" {
            ValueTy::U8
        } else {
            ValueTy::U16
        }],
        Some(if mode == "small" {
            ValueTy::U8
        } else {
            ValueTy::U16
        }),
        body,
    )
}
fn setup_image(id: usize, addr: &[ContractAddress; 7], i: usize) -> ContractSto {
    let mut fun = vec![typed(
        1,
        true,
        &[ValueTy::U8],
        None,
        bc![PU8, b's', SWAP, SPUT, END],
    )];
    let mut hh = vec![];
    let mut parents = vec![];
    let mut libs = vec![];
    match i {
        Q | L | K => {
            fun.extend([t(), ask(i)]);
            if i != Q {
                hh.extend([hook(1, bc![END]), hook(2, bc![END])]);
                libs.push(addr[if i == L { Q } else { L }]);
            } else if id < 3 {
                hh.push(hook(2, bc![END]));
            }
            if (49..=53).contains(&id) && i != Q {
                fun.push(take(false, ""));
            }
            if matches!(id, 54 | 55) {
                if i == Q {
                    fun.push(take(true, ""));
                } else {
                    fun.push(typed(
                        16,
                        false,
                        &[ValueTy::U16],
                        Some(ValueTy::U8),
                        bc![CODE_CALL, 0, 0, 0, 0, if i == K { 16 } else { 17 }],
                    ));
                }
            }
        }
        P => {
            hh.push(payable("Y"));
            libs.push(addr[Q]);
            fun.push(forward(4, if id == 12 { "use" } else { "a" }));
            for n in 5..=7 {
                fun.push(wrapper(n, true));
            }
        }
        A => {
            hh.extend([
                write_hook(if id == 14 { "Gtrue" } else { "G" }),
                write_hook(if matches!(id, 7 | 15) { "Jtrue" } else { "J" }),
            ]);
            parents.push(addr[P]);
            libs.push(addr[L]);
            if id == 2 {
                libs.push(addr[Q]);
            } else {
                parents.push(addr[Q]);
            }
            fun.extend([wrapper(8, true), tag(1)]);
            if (49..=55).contains(&id) {
                fun.push(cut(id >= 54, false));
            }
        }
        B | C => {
            if i == B && id == 39 {
                hh.push(hook(1, bc![END]));
            }
            hh.push(hook(2, bc![END]));
            libs.push(addr[A]);
            fun.push(wrapper(if i == B { 10 } else { 11 }, i == C));
        }
        _ => unreachable!(),
    }
    image(&parents, &libs, hh, fun)
}

#[derive(Clone)]
struct World {
    id: usize,
    addr: [ContractAddress; 7],
    records: [ContractSto; 7],
    kv: [BTreeMap<u8, Value>; 7],
    delivered: u64,
    fallback: u64,
}
impl World {
    fn setup(f: &Fixture, id: usize) -> (Self, Snap) {
        let addr = std::array::from_fn(|i| f.c(i as u32 + 1));
        let records = std::array::from_fn(|i| setup_image(id, &addr, i));
        let s = [11, 41, 21, 31, 51, 61, 71];
        let count = if id < 3 { 4 } else { 7 };
        let init = (0..count)
            .map(|i| {
                f.tx(
                    501 + i as u64,
                    99,
                    addr[i],
                    vec![main_raw(bc![PU8, s[i], CALLEXT, 1, 0, 0, 0, 1, POP, END])],
                )
            })
            .collect::<Vec<_>>();
        let mut start = f.setup(&records[..count], &init);
        for a in [f.p, super::addr(&f.other)] {
            start = fund(&start, a, 100_000_000_000);
        }
        let world = Self {
            id,
            addr,
            records,
            kv: s.map(|x| BTreeMap::from([(b's', U8(x))])),
            delivered: 0,
            fallback: 0,
        };
        if id >= 56 {
            start = fund(&start, world.lock().0, 900_000_000);
        }
        world.check(f, &start);
        (world, start)
    }
    fn lock(&self) -> (Address, Action, Vec<u8>) {
        let b = bc![
            PU16,
            0,
            255,
            if matches!(self.id, 58 | 59) {
                CALLUSEVIEW
            } else {
                CALLEXTVIEW
            },
            0,
            0,
            0,
            0,
            4,
            PU8,
            11,
            NEQ,
            RET
        ];
        let (s, w) = script(b.clone(), &[self.addr[A]], 0xaa);
        (s, w, b)
    }
    fn check(&self, f: &Fixture, snap: &Snap) {
        for i in 0..7 {
            if self.id <= 2 && i >= 4 {
                let read = reader(snap);
                let state = VMStateRead::wrap(&read);
                assert!(state.contract(&self.addr[i]).unwrap().is_none());
                assert!(state.contract_edition(&self.addr[i]).unwrap().is_none());
                continue;
            }
            let kv = self.kv[i]
                .iter()
                .map(|(k, v)| (*k, v.clone()))
                .collect::<Vec<_>>();
            check_record(
                snap,
                self.addr[i],
                &self.records[i],
                &kv,
                if i == A { self.delivered } else { 0 },
            );
        }
        if self.id >= 56 {
            assert_eq!(zbal(snap, self.lock().0), 900_000_000 - self.delivered);
            assert_eq!(zbal(snap, f.bystander()), self.fallback);
        }
    }
    fn fun(&self, who: usize, n: u8) -> Option<&ContractUserFunc> {
        self.records[who]
            .userfuncs
            .as_list()
            .iter()
            .find(|x| x.sign[3] == n)
    }
    fn implementation(&self, who: usize, n: u8) -> Vec<u8> {
        self.fun(who, n).unwrap().code_stuff.data.as_ref().to_vec()
    }
    fn library(&self, who: usize, slot: usize) -> usize {
        let addr = self.records[who].library.as_list()[slot];
        self.addr.iter().position(|x| *x == addr).unwrap()
    }
    fn hook(&self, who: usize, n: u8) -> Option<Vec<u8>> {
        self.records[who]
            .abstcalls
            .as_list()
            .iter()
            .find(|x| x.sign[0] == n)
            .map(|x| x.code_stuff.data.as_ref().to_vec())
    }
}
struct Plan {
    bill: Bill,
    s: i64,
    j: i64,
    cold: String,
    reads: Vec<Value>,
    writes: Vec<(u8, Value)>,
    stop: &'static str,
    credit: i64,
    bytes: u64,
    ret: Vec<Value>,
}
impl Plan {
    fn new() -> Self {
        Self {
            bill: Bill::default(),
            s: 0,
            j: 0,
            cold: String::new(),
            reads: vec![],
            writes: vec![],
            stop: "-",
            credit: 0,
            bytes: 0,
            ret: vec![],
        }
    }
    fn load(&mut self, w: &World, i: usize) {
        let mark = NAMES[i] as char;
        if !self.cold.contains(mark) {
            self.bill.1 += load(&w.records[i]);
            self.cold.push(mark);
        }
    }
    fn put(&mut self, w: &mut World, i: usize, k: u8, x: Value) {
        self.s += if matches!(x, U16(_)) { 96 } else { 64 };
        self.writes.push((k, x.clone()));
        w.kv[i].insert(k, x);
    }
    fn get(&mut self, w: &World, i: usize, k: u8) -> u8 {
        self.s += 8;
        let U8(v) = w.kv[i][&k] else {
            panic!("expect U8")
        };
        self.reads.push(U8(v));
        v
    }
    fn auth(&mut self, w: &mut World, i: usize, sign: u8) {
        self.bill.0 += 80;
        self.load(w, i);
        let Some(body) = w.hook(i, sign) else {
            self.stop = "miss";
            return;
        };
        if i != A {
            self.bill.add(&body);
            return;
        }
        let tag = w.implementation(A, 9);
        self.bill.add(&tag);
        self.put(w, A, if sign == 1 { b'h' } else { b'j' }, U8(tag[1]));
        if sign == 1 {
            let link = w.library(A, 0);
            self.load(w, link);
            let m = w.fun(link, 3).unwrap();
            if m.pmdf.encode()[0] & 15 != 0 {
                self.bill.add(through(&body, CALLUSEVIEW));
                self.stop = "error:CallArgvTypeFail";
                return;
            }
            let get = w.implementation(link, 3);
            self.bill.add(&get);
            self.put(w, A, b'p', U8(get[1]));
            if body == write_hook("gate").code_stuff.data.as_ref() {
                if self.get(w, A, b'p') == 31 {
                    self.stop = "Change";
                }
            } else if body == write_hook("gv").code_stuff.data.as_ref() {
                self.bill.add(through(&body, CALL));
                self.forbidden(w);
                return;
            }
        }
        self.bill.add(&body);
    }
    fn forbidden(&mut self, w: &World) {
        let index = if w.fun(A, 4).is_some() { A } else { P };
        self.load(w, index);
        self.bill
            .add(through(&w.implementation(index, 4), CALLEXTVIEW));
        self.stop = "CallInAbst";
    }
    fn revise(&mut self, w: &mut World, op: &str) -> Action {
        let (who, command) = op[2..op.len() - 1].split_once(',').unwrap();
        let i = pos(who.as_bytes()[0]);
        let mut next = w.records[i].metas.revision.uint() + 1;
        if command.contains("at revision") {
            next = 2;
        }
        let mut calls = vec![];
        let mut funcs = vec![];
        let mut slots = vec![];
        let mut more = vec![];
        let mut hook_id = 1;
        for e in command.split('+') {
            match e {
                "" => (),
                "a" | "e" | "i" | "u" | "iu" => funcs.push(forward(4, e)),
                "b" => {
                    slots.push((0, w.addr[K]));
                    funcs.push(tag(2));
                }
                "c" | "c at revision 2" => {
                    slots.push((0, w.addr[L]));
                    funcs.push(tag(3));
                }
                "d" => {
                    more.push(w.addr[K]);
                    funcs.push(forward(12, "e"));
                    if command == "d" {
                        hook_id = 2;
                    }
                }
                "swap" => slots.extend([(0, w.addr[K]), (1, w.addr[L])]),
                "gate" | "gv" => calls.push(write_hook(e)),
                "replace G with original G" => calls.push(write_hook("G")),
                "Y" | "Ytrue" | "Yv" => calls.push(payable(e)),
                "g" => {
                    funcs.push(no_args(13, bc![PU8, 7, RET]));
                    if command == "+g" {
                        hook_id = 2;
                    }
                }
                "view" => funcs.push(wrapper(10, true)),
                "bool" => calls_bool(&mut funcs),
                "plain" => funcs.push(ask(L)),
                "relay" => funcs.push(forward(2, "a")),
                "base" => funcs.push(t()),
                "slot0=K" => slots.push((0, w.addr[K])),
                "slot1=L" => slots.push((1, w.addr[L])),
                "wide" => funcs.push(cut(w.id >= 54, true)),
                "small" | "narrow" => funcs.push(take(false, e)),
                "add G returning Nil" => calls.push(hook(1, bc![END])),
                "replace parent slots with [Q,P]" => (),
                _ => panic!("unexpected edit {e}"),
            }
        }
        let mut edit = packet(next, calls, funcs);
        if command.starts_with("replace parent") {
            edit.inherit_replace_at = replace_slots(&[(0, w.addr[Q]), (1, w.addr[P])]);
        }
        edit.library_add = ContractAddrListW1::from(more.clone()).unwrap();
        edit.library_replace_at = replace_slots(&slots);
        self.stop = match (w.id, i, command) {
            (5, _, _) if command.starts_with("replace parent") => "error:inherit cannot be changed",
            (13, A, "e") => "error:CallLibIdxOverflow",
            (18, A, "slot0=K") => "error:LibraryError",
            (23, A, "c at revision 2") => "revision",
            (37, B, "+g") => "error:is not external",
            _ => "-",
        };
        if self.stop == "-" {
            self.bytes = edit.size() as u64;
            self.auth(w, i, hook_id);
            if self.stop == "-" {
                let mut record = edited(&w.records[i], &edit);
                let mut libs = w.records[i].library.as_list().to_vec();
                for (index, addr) in slots {
                    libs[index as usize] = addr;
                }
                libs.extend(more);
                record.library = ContractAddrListW1::from(libs).unwrap();
                w.records[i] = record;
            }
        }
        update(w.addr[i], edit)
    }
}
fn calls_bool(funcs: &mut Vec<ContractUserFunc>) {
    funcs.push(typed(
        3,
        true,
        &[ValueTy::Bool],
        Some(ValueTy::U8),
        bc![PU8, 21, RET],
    ));
}
impl Plan {
    fn t(&mut self, w: &World, mut current: usize, borrow: bool, mut depth: usize) -> u8 {
        loop {
            if depth == 32 {
                self.stop = "error:OutOfCallDepth";
                return 0;
            }
            self.load(w, current);
            let b = w.implementation(current, 2);
            if b[0] == PU8 as u8 {
                self.bill.add(&b);
                return self.get(w, if borrow { A } else { current }, b's');
            }
            if matches!(w.id, 46 | 47) {
                self.bill.add(through(&b, CALLEXTVIEW));
            } else {
                self.bill.add(&b);
            }
            current = w.library(current, 0);
            depth += 1;
        }
    }
    fn v(
        &mut self,
        w: &World,
        num: u16,
        external: bool,
        own: bool,
        direct: bool,
        depth: usize,
    ) -> u8 {
        self.load(w, A);
        let provider = if own || w.fun(A, 4).is_none() {
            if direct {
                self.stop = "miss";
                return 0;
            }
            self.load(w, P);
            P
        } else {
            A
        };
        let func = w.fun(provider, 4).unwrap();
        if external && func.fncnf[0] == 0 {
            self.stop = "error:CallNotExternal";
            return 0;
        }
        if num > 255 && func.pmdf.encode()[1] >> 4 == 2 {
            self.stop = "error:CallArgvTypeFail";
            return 0;
        }
        let wrap = w.implementation(provider, 4);
        let outcome = self.t(
            w,
            w.library(provider, wrap[1] as usize),
            wrap[0] == CALLUSEVIEW as u8,
            depth + 1,
        );
        self.bill.add(if self.stop == "-" {
            &wrap
        } else {
            &wrap[..wrap.len() - 1]
        });
        outcome
    }
    fn splice(&mut self, w: &mut World, num: u16, view: bool) -> Value {
        let chain = w.id >= 54;
        let origin = w.implementation(A, 14);
        self.bill.add(through(&origin, CODE_CALL));
        let mut next = w.library(A, 0);
        self.load(w, next);
        if chain {
            while next != Q {
                self.bill.add(&w.implementation(next, 16));
                next = w.library(next, 0);
                self.load(w, next);
            }
        }
        let n = if chain { 17 } else { 15 };
        let target = w.fun(next, n).unwrap();
        if target.pmdf.encode()[1] >> 4 == 2 && num > 255 {
            self.stop = "error:CallArgvTypeFail";
            return Value::Nil;
        }
        let code = w.implementation(next, n);
        let mut total = num + 7;
        if !chain {
            let child = w.library(next, 0);
            self.load(w, child);
            let constant = w.implementation(child, 3);
            self.bill.add(&constant);
            total += constant[1] as u16;
        }
        if view {
            self.bill.add(through(&code, SPUT));
            self.writes.push((b'z', U16(total)));
            self.stop = "disabled";
            return Value::Nil;
        }
        self.bill.add(&code);
        self.put(w, A, b'z', U16(total));
        if w.fun(A, 14).unwrap().pmdf.encode()[0] >> 4 == 3 {
            U16(total)
        } else if total <= 255 {
            U8(total as u8)
        } else {
            self.stop = "error:CallArgvTypeFail";
            Value::Nil
        }
    }
    fn main(&mut self, w: &mut World, op: &str) -> Action {
        self.bill.0 += 48;
        let seq = op
            .strip_prefix("Main[")
            .map_or(op, |x| x.strip_suffix(']').unwrap())
            .replace("Set(Q,", "Set(Q:")
            .replace("Set(A,", "Set(A:")
            .replace("Set(L,", "Set(L:")
            .replace("Set(K,", "Set(K:");
        let mut body = vec![];
        for word in seq.split(',') {
            let special = word.starts_with("V(");
            let word = if special {
                &word[2..word.len() - 1]
            } else {
                word
            };
            let (who, kind, num) = if word.starts_with("Set") {
                (pos(word.as_bytes()[4]), 1, number_after(word, ":") as u16)
            } else {
                let (name, param) = word.split_once('(').unwrap_or((word, "256)"));
                let num = if name == "UseView" {
                    256
                } else {
                    num::<u16>(param.strip_suffix(')').unwrap())
                };
                match name {
                    "B" | "N B" => (B, 10, num),
                    "C" => (C, 11, num),
                    "UseView" | "Main UseView" => (A, 4, 256),
                    "A.v" => (A, 4, num),
                    "B.g" => (B, 13, 0),
                    "A.th" => (A, 5, num),
                    "A.sh" => (A, 6, num),
                    "A.up" => (A, 7, num),
                    "A.su" => (A, 8, num),
                    "A.n" => (A, 12, num),
                    "A.g" => (A, 13, 0),
                    "A.cut" => (A, 14, num),
                    _ => panic!("unknown call {word}"),
                }
            };
            let [x, y] = num.to_be_bytes();
            let mut call = match kind {
                1 => bc![PU8, y],
                13 => bc![PNIL],
                _ => bc![PU16, x, y],
            };
            call.extend(bc![
                if kind == 4 && !special {
                    CALLUSEVIEW
                } else if special {
                    CALLEXTVIEW
                } else {
                    CALLEXT
                },
                who + 1,
                0,
                0,
                0,
                kind
            ]);
            self.bill.add(&call);
            body.extend(call);
            self.load(w, who);
            let expected = match kind {
                1 => {
                    self.bill.add(&w.implementation(who, 1));
                    self.put(w, who, b's', U8(y));
                    Value::Nil
                }
                4 => U8(self.v(w, num, false, false, !special, 1)),
                5..=8 | 10 | 11 => {
                    let owner = if (5..=7).contains(&kind) {
                        self.load(w, P);
                        P
                    } else {
                        who
                    };
                    let code = w.implementation(owner, kind);
                    let r = self.v(
                        w,
                        num,
                        code[0] == CALLEXT as u8,
                        matches!(kind, 6..=8),
                        false,
                        2,
                    );
                    if self.stop == "-" {
                        self.bill.add(&code);
                        self.put(w, who, b'k', U8(r));
                    } else {
                        self.bill.add(&code[..code.len() - 6]);
                    }
                    U8(r)
                }
                12 => {
                    self.bill.add(&w.implementation(A, 12));
                    U8(self.t(w, w.library(A, 1), false, 2))
                }
                13 => {
                    self.bill.add(&w.implementation(who, 13));
                    U8(7)
                }
                14 => self.splice(w, num, special),
                _ => unreachable!(),
            };
            if self.stop != "-" {
                body.push(RET as u8);
                return main_raw(body);
            }
            self.ret.push(expected);
            body.push(POP as u8);
            self.bill.0 += 1;
        }
        body.push(END as u8);
        self.bill.0 += 1;
        main_raw(body)
    }
    fn remit(&mut self, w: &mut World, f: &Fixture) -> Vec<Action> {
        let (s, proof, lock) = w.lock();
        let dst = w.addr[A].to_addr();
        let choice = s11(vec![
            pay(s, dst, 3),
            Action::TransferHacTo(TransferHacTo::new(f.bystander().into(), zhu(11))),
        ]);
        let tx = vec![proof, choice];
        self.bill.0 += 64;
        self.j = 40;
        let direct = matches!(w.id, 58 | 59);
        let v = self.v(w, 255, false, false, direct, 1);
        if self.stop != "-" {
            self.bill.add(through(&lock, CALLUSEVIEW));
            return tx;
        }
        self.bill.add(&lock);
        if v == 11 {
            self.bill.0 += 80;
            let provider = if w.hook(A, 65).is_some() { A } else { P };
            self.load(w, provider);
            let hook = w.hook(provider, 65).unwrap();
            if hook == payable("Yv").code_stuff.data.as_ref() {
                self.bill.add(through(&hook, CALL));
                self.forbidden(w);
                return tx;
            }
            self.bill.add(&hook);
            let lib = w.library(provider, 0);
            self.load(w, lib);
            let m = w.implementation(lib, 3);
            self.bill.add(&m);
            let saved = w.kv[A].clone();
            self.put(w, A, b'y', U8(m[1]));
            if hook != payable("Ytrue").code_stuff.data.as_ref() {
                w.delivered += 300_000_000;
                return tx;
            }
            w.kv[A] = saved;
        }
        self.j += 40;
        w.fallback += 11;
        self.credit = -11;
        tx
    }
}
fn history(f: &Fixture, row: &Row) {
    if row[0] == "LNK-030" {
        // The paired control explicitly fixes the first B to U16(255).
        // The unmodified topic history still uses its default B argument.
        for (sequence, pass) in [
            ("B(255) / U(A,u) / C(255) / B(256)", false),
            ("B(255) / U(A,u) / C(255) / B(255)", true),
        ] {
            note(format!("LNK-R06 paired control {sequence}"));
            link_sequence(f, row, sequence, Some(pass));
        }
    }
    link_sequence(f, row, row[7], None);
}
fn link_sequence(f: &Fixture, row: &Row, sequence: &str, control: Option<bool>) {
    let id = index(row[0]) + 1;
    let (mut w, start) = World::setup(f, id);
    let mut costs = vec![];
    let mut txs = vec![];
    let mut cuts = String::new();
    let mut plans = vec![];
    let mut published = w.clone();
    let mut rejected = false;
    for block in sequence.split(" // ") {
        costs.clear();
        for (index, op) in block.split(" / ").enumerate() {
            let mut plan = Plan::new();
            let actions = if op.starts_with("D(") {
                plan.stop = if id == 1 {
                    "error:must be update-locked"
                } else {
                    "error:inherited dependency"
                };
                vec![install(5, &w.records[A], vec![])]
            } else if op.starts_with("U(") {
                vec![plan.revise(&mut w, op)]
            } else if op == "T" {
                plan.remit(&mut w, f)
            } else if op.starts_with("AstSelect") {
                plan.j = 40;
                let main = plan.main(&mut w, "UseView(A.v)");
                vec![s11(vec![
                    main,
                    main_raw(bc![PU16, 1, 0, CALLEXT, C + 1, 0, 0, 0, 11, POP, END]),
                ])]
            } else {
                vec![plan.main(&mut w, op)]
            };
            let secondary = op.starts_with("N ") || op == "C" || op.starts_with("C(");
            let payer = if secondary { &f.other } else { &f.payer };
            let list = [addr(payer)]
                .into_iter()
                .chain(w.addr.iter().map(|c| c.to_addr()))
                .collect::<Vec<_>>();
            let tx = signed(
                3,
                &[payer],
                &list,
                zhu(10_000),
                99,
                NOW - 100 + txs.len() as u64,
                actions,
            );
            if !txs.is_empty() {
                cuts.push(if index == 0 { 'S' } else { 'J' });
            }
            txs.push(tx);
            if rejected {
                continue;
            }
            let mut p = Prediction::new(plan.bill.price(plan.s, plan.j), plan.stop)
                .priced(plan.bytes)
                .movement(plan.credit);
            p.secondary = secondary;
            costs.push(if plan.cold.is_empty() {
                "-".to_string()
            } else {
                plan.cold.clone()
            });
            rejected = !p.success();
            note(format!(
                "h-step {} {} loads={} writes={:?} reads={:?} outputs={:?} charged bytes={} payer={}",
                txs.len(),
                op,
                plan.cold,
                plan.writes,
                plan.reads,
                plan.ret,
                plan.bytes,
                if secondary { "N" } else { "M" }
            ));
            plans.push((p, plan));
        }
        if !rejected {
            published = w.clone();
        }
    }
    if let Some(pass) = control {
        assert_eq!(!rejected, pass);
        assert_eq!(
            costs,
            ["BAPQ", "AL", "CAL", if pass { "BAL" } else { "BA" }]
        );
    } else {
        assert_eq!(row[8] == "REJECT", rejected);
        assert_eq!(
            row[12],
            format!("{}({})", if rejected { "!" } else { "+" }, costs.join("/"))
        );
    }
    let pred = plans.iter().map(|(p, _)| *p).collect::<Vec<_>>();
    let out = run(f, &start, &txs, &cuts, &pred, true);
    published.check(f, &out.snap);
    if id == 30 {
        let returned = |i: usize| {
            sites(&out.reports[i], CALLEXT)[0]
                .resumed
                .as_ref()
                .and_then(|s| s.last())
                .cloned()
        };
        assert_eq!(returned(0), Some(U8(11)));
        assert_eq!(returned(2), Some(U8(21)));
        if rejected {
            assert!(
                out.reports[3]
                    .error
                    .as_ref()
                    .unwrap()
                    .msg
                    .contains("cannot cast U16(256) to U8")
            );
            assert_eq!(out.kept, 0);
            assert_eq!(out.snap.id(), start.id());
        } else {
            assert_eq!(returned(3), Some(U8(21)));
            assert_eq!(out.kept, 4);
        }
        // A fresh B on the surviving head sees either the rolled-back or
        // the installed edition. Use 255 so the read can return on both.
        let mut probe = Plan::new();
        let call = probe.main(&mut published, "B(255)");
        let tx = f.multi(839, 99, &published.addr, vec![call], false);
        let check = run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(probe.bill.price(probe.s, probe.j), "-")],
            true,
        );
        let value = if rejected { 11 } else { 21 };
        assert_eq!(
            sites(&check.reports[0], CALLEXT)[0]
                .resumed
                .as_ref()
                .unwrap()
                .last(),
            Some(&U8(value))
        );
        published.check(f, &check.snap);
        note(format!("LNK-R06 continuation B(255) reads {value}"));
    }
    for (i, ((_, plan), report)) in plans.iter().zip(&out.reports).enumerate() {
        check_plan(plan, report, i);
    }
    if control.is_none() {
        if id == 30 {
            note("CONTINUATIONS=1");
        } else {
            next_link(f, &published, &out.snap);
        }
    }
}
fn check_plan(plan: &Plan, report: &meter::Report, i: usize) {
    assert_eq!(writes(report), plan.writes, "tx {} writes", i + 1);
    let read = sites(report, SGET)
        .into_iter()
        .map(|s| s.resumed.as_ref().unwrap().last().unwrap().clone())
        .collect::<Vec<_>>();
    assert_eq!(read, plan.reads, "tx {} reads", i + 1);
    if let Some(first) = report
        .frames
        .first()
        .filter(|f| !f.code.is_empty() && !plan.ret.is_empty())
    {
        let calls = first
            .sites
            .iter()
            .filter_map(|s| s.resumed.as_ref())
            .map(|s| s.last().unwrap().clone())
            .collect::<Vec<_>>();
        assert_eq!(calls, plan.ret, "tx {} Main typed results", i + 1);
    }
}
include!("link_next.rs");
#[test]
fn linked_revisions() {
    let f = Fixture::new();
    for row in cases("LNK") {
        verify(row[0], "BLOCK", || history(&f, &row));
    }
    finish();
}
