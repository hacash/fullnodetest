//! One retained script debit per transaction. Compare delegation and replacement.
use super::*;
use vmwire::rt::Bytecode::*;
const Q: u8 = b'q';
const D: u8 = b'd';
const K: u8 = b'k';

fn guard_code(kind: &str) -> Vec<u8> {
    let mut b = bc![PBUF, 1, K];
    match kind {
        "LOCAL" => b.extend(bc![NTCTL, 81, NOT, RET]),
        "ONCE" => b.extend(bc![P1, MONCE, PFALSE, RET]),
        "GLOBAL" | "KEYED" => {
            if kind == "KEYED" {
                b.extend(bc![NTENV, 1, CBYTES, CAT]);
            }
            b.extend(bc![
                DUP, GGET, TNIL, BRS, 2, PTRUE, RET, P1, GPUT, PFALSE, RET
            ]);
        }
        _ => unreachable!(),
    }
    b
}
fn lock(w: &World, tag: u8, relay: &str) -> Vec<u8> {
    let mut b = bc![PBUF, 1, tag, POP, ACTENV, 2];
    b.extend(address_literal(w.p));
    b.extend(bc![EQ, AST]);
    for (n, value) in [literal(&[0xaa]), bc![PU16, 0, 14], address_literal(w.v)]
        .into_iter()
        .enumerate()
    {
        b.extend(item(n as u8));
        b.extend(value);
        b.extend(bc![EQ, AST]);
    }
    b.extend(item(3));
    b.extend(bc![
        DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, PBUF, 3, 0xf8, 1, 2, EQ, OR, AST
    ]);
    b.extend(item(4));
    b.extend(bc![TNIL, AST, POP, PNIL]);
    b.extend(match relay {
        "PASS" => bc![CALL, 5, 0, 0, 0, 0, 1, RET],
        "DROP" => bc![CALL, 5, 0, 0, 0, 0, 1, POP, END],
        "TAIL" => bc![CODE_CALL, 0, 0, 0, 0, 1],
        _ => unreachable!(),
    });
    b
}
struct Setup {
    start: Snap,
    scripts: [(Address, Act); 2],
    payable: Vec<u8>,
    deferred: Vec<u8>,
    helper: Vec<u8>,
}
impl Setup {
    fn new(w: &World, r: &Row) -> Self {
        let helper = guard_code(r[1]);
        let lib = functions(
            image(vec![(0, bc![PU8, Q, PU8, 77, SPUT, END])]),
            vec![user(1, vec![], Some(ValueTy::Bool), helper.clone())],
        );
        let scripts = [b'S', b'Z'].map(|tag| proof_with(&lock(w, tag, r[2]), &[w.c(2)], 0xaa));
        let [a, b] = scripts.each_ref().map(|s| s.0);
        assert_ne!(a, b);
        let mut payable = item(0);
        payable.extend(bc![DUP]);
        payable.extend(address_literal(a));
        payable.extend(bc![EQ, SWAP]);
        payable.extend(address_literal(b));
        payable.extend(bc![EQ, OR, AST]);
        payable.extend(item(1));
        payable.extend(bc![
            DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, PBUF, 3, 0xf8, 1, 2, EQ, OR, AST
        ]);
        payable.extend(digit(1));
        payable.extend(bc![DUP, PU8, Q, SGET]);
        payable.extend(zero_if_absent());
        payable.extend(bc![ADD, PU8, Q, SWAP, SPUT]);
        payable.extend(unless_skip(
            bc![PBUF, 1, K, NTCTL, 81],
            bc![PNIL, NTCTL, 1, POP],
        ));
        if r[3] == "PAY" {
            payable.extend(unless_skip(bc![DUP, P1, EQ], bc![PTRUE, RET]));
        }
        if matches!(r[6], "soft" | "hard") {
            payable.extend(unless_skip(
                bc![DUP, P2, EQ],
                if r[6] == "soft" {
                    bc![PTRUE, RET]
                } else {
                    bc![P1, RET]
                },
            ));
        }
        payable.extend(bc![END]);
        let mut deferred = bc![PU8, Q, SGET, DUP, PU8, D, SWAP, SPUT];
        if r[6] == "late" {
            deferred.extend(bc![P2, GE, RET])
        } else {
            deferred.extend(bc![END])
        }
        let recv = image(vec![(50, deferred.clone()), (65, payable.clone())]);
        let start = fund(
            &w.setup(
                &[recv, lib],
                &[w.setup_tx(0, vec![pay(a, 9 * HAC), pay(b, 9 * HAC)])],
            ),
            w.p,
            100 * HAC,
        );
        state_is(&start, w.c(2), &[(Q, Value::U8(77))]);
        Self {
            start,
            scripts,
            payable,
            deferred,
            helper,
        }
    }
    fn attempt(&self, w: &World, n: u64, source: usize, mode: &str) -> Act {
        let mut body = send(self.scripts[source].0, w.v, n * HAC);
        body.extend(if mode == "MAIN" {
            bc![PTRUE, RET]
        } else {
            bc![END]
        });
        let mut first = maincall(body);
        if mode == "GROUP" {
            first = all(vec![first, maincall(bc![PTRUE, RET])]);
        }
        one(vec![first, pay(w.o, n)])
    }
    fn run(&self, w: &World, r: &Row, probe: bool) {
        note(r[0]);
        let payer = usize::from(r[4] == "Z");
        let f1 = self.attempt(w, 1, 0, r[3]);
        let f2 = self.attempt(w, 2, payer, "KEEP");
        let stop = match r[8] {
            "memory fault" => "ONCE",
            "receiver fault" => "Payable.1",
            "cleanup refuses" => "D.true",
            "lock refuses" | "receiver refuses" | "deliver" => "-",
            _ => unreachable!(),
        };
        let first = i64::from(r[3] != "KEEP");
        let second = 2 * i64::from(matches!(r[8], "lock refuses" | "receiver refuses"));
        let wi = self.scripts[0].1.clone();
        let wj = self.scripts[payer].1.clone();
        let mut local = vec![];
        let mut survive = 0;
        let mut head = self.start.clone();
        let mut execute = |txs: &[Tx], bills: &[Bill]| {
            let (now, results) = w.run(&head, txs, bills);
            if bills.last().unwrap().accept() {
                survive += results.iter().map(|r| r.cost[2]).sum::<i64>();
            }
            local.extend(results);
            head = now;
        };
        if r[5] == "ONE" {
            let mut acts = vec![wi];
            if payer == 1 {
                acts.push(wj);
            }
            acts.extend([f1, f2]);
            execute(
                &[w.tx(99, 0, None, acts)],
                &[Bill::subtotal(stop, -first - second)],
            );
        } else {
            let txs = [
                w.tx(99, 1, None, vec![wi, f1]),
                w.tx(99, 2, None, vec![wj, f2]),
            ];
            let bills = [Bill::subtotal("-", -first), Bill::subtotal(stop, -second)];
            if r[5] == "TWO" {
                execute(&txs, &bills);
            } else {
                assert_eq!(r[5], "CUT");
                execute(&txs[..1], &bills[..1]);
                execute(&txs[1..], &bills[1..]);
            }
        }
        let calls = |b: &[u8]| {
            local
                .iter()
                .flat_map(|r| &r.frames)
                .filter(|f| f.code == b)
                .count() as u64
        };
        let (ys, ds) = (calls(&self.payable), calls(&self.deferred));
        assert_eq!((ys, ds), (num(r[18]), num(r[20])));
        let done: Vec<_> = local
            .iter()
            .flat_map(|r| &r.frames)
            .filter(|f| f.code == self.helper)
            .collect();
        assert_eq!(done.len(), 2);
        assert_eq!(done[0].returned, Some(Value::Bool(false)));
        assert_eq!(
            done[1].returned,
            (stop != "ONCE").then_some(Value::Bool(r[7] == "hit"))
        );
        let contexts: Vec<_> = local
            .iter()
            .flat_map(|r| sites(r, NTENV as u8))
            .map(|(_, s)| reply(s).cloned().unwrap())
            .collect();
        if r[1] == "KEYED" {
            assert_eq!(
                contexts,
                vec![
                    Value::Address(self.scripts[0].0),
                    Value::Address(self.scripts[payer].0)
                ]
            );
        }
        assert_eq!(
            local.iter().map(|r| ctl(r, 1).count() as u64).sum::<u64>(),
            num(r[19])
        );
        assert_eq!(
            local.iter().map(|r| r.cost[3]).sum::<i64>() as u64,
            num(r[21]) * 40
        );
        let main = local
            .iter()
            .map(|r| sites(r, ACTION as u8).count() as u64)
            .sum::<u64>()
            + calls(&bc![PTRUE, RET]);
        assert_eq!(main * 48 + 64 * 2 + (ys + ds) * 80, num(r[22]));
        assert_eq!(
            local.iter().map(|r| r.cost[2]).sum::<i64>() as u64,
            num(r[23])
        );
        assert_eq!(survive as u64, num(r[24]));
        assert_eq!(head.bind().height, H - 1 + num(r[11]));
        for (a, amount) in [
            (self.scripts[0].0, num(r[12]) * HAC),
            (self.scripts[1].0, num(r[13]) * HAC),
            (w.v, num(r[14]) * HAC),
            (w.o, num(r[15])),
        ] {
            assert_eq!(zbal(&head, a), amount);
        }
        let mut entries = vec![];
        if r[16] != "∅" {
            entries.extend([
                (Q, Value::U8(num(r[16]) as u8)),
                (D, Value::U8(num(r[17]) as u8)),
            ]);
        }
        w.status(&head, &entries);
        state_is(&head, w.c(2), &[(Q, Value::U8(77))]);
        if probe {
            let x = self.scripts[0].0;
            let tx = w.tx(
                99,
                6,
                None,
                vec![self.scripts[0].1.clone(), self.attempt(w, 1, 0, "KEEP")],
            );
            let cost = i64::from(r[3] == "PAY");
            let late = r[6] == "late" && num(r[14]) > 0 && cost == 0;
            let (after, t) = w.run(
                &head,
                &[tx],
                &[Bill::subtotal(if late { "D.true" } else { "-" }, -cost)],
            );
            assert_eq!(
                zbal(&after, x),
                zbal(&head, x) - if cost == 0 && !late { HAC } else { 0 }
            );
            assert_eq!(
                t[0].frames
                    .iter()
                    .find(|f| f.code == self.helper)
                    .unwrap()
                    .returned,
                Some(Value::Bool(false))
            );
        }
    }
}
#[test]
fn lck_context_stamps() {
    let w = World::new("stamps");
    let rows = table(include_str!("../../../semantics/hvm/stamps.tsv"));
    let cases = cases("LCK");
    let mut setups = std::collections::HashMap::new();
    let mut total = 0;
    for (i, case) in cases.iter().enumerate() {
        verify(case[0], "BLOCK", || {
            let focus = at(case[15], "STAMP-") as usize - 1;
            assert_eq!(rows[focus][9], case[8]);
            let rest = (i..rows.len())
                .step_by(cases.len())
                .filter(|&j| !cases.iter().any(|c| c[15].starts_with(rows[j][0])));
            for j in std::iter::once(focus).chain(rest) {
                let r = &rows[j];
                let key = (r[1], r[2], r[3] == "PAY", r[6]);
                setups
                    .entry(key)
                    .or_insert_with(|| Setup::new(&w, r))
                    .run(&w, r, j == focus);
                total += 1;
            }
        });
    }
    finish();
    assert_eq!(total, 1152);
}
