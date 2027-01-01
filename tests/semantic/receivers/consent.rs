//! SIG. Compare complete-tree obligations and dynamic custody at three gates.
use super::*;
use base::types::TxSign;
use protocol::guard::RequiredSigners;
use vmwire::rt::Bytecode::*;

struct Binding {
    start: Snap,
    proof: Act,
    s: Address,
    program: Vec<u8>,
    lock: Vec<u8>,
    payable: Vec<u8>,
}
fn query(u: Address, v: Address, t: u8, write: bool, require: bool) -> Vec<u8> {
    let mut program = vec![];
    let mut keys = vec![2];
    for a in [u, v] {
        keys.extend(a.encode());
        program.extend(literal(&a.encode()));
        program.extend(bc![ACTVIEW, 9, POP]);
    }
    program.extend(literal(&keys));
    program.extend(bc![ACTVIEW, 10]);
    if write {
        program.extend(bc![PU8, b'k', SWAP, SPUT]);
    } else {
        program.extend(bc![POP]);
    }
    keys.push(t);
    program.extend(literal(&keys));
    program.extend(bc![ACTVIEW, 11]);
    if require {
        program.extend(bc![BRS, 2, PTRUE, RET]);
    } else {
        program.extend(bc![POP]);
    }
    program
}
impl Binding {
    fn new(w: &World, r: &Row) -> Self {
        let (u, v, t, site) = (addr(&w.i), addr(&w.n), num(r[6]) as u8, r[7]);
        let mut lock = verify_lock(w.v, 3 * HAC);
        if site == "LOCK" {
            lock.extend(query(u, v, t, false, true));
        }
        lock.extend(bc![END]);
        let (s, proof) = proof_with(&lock, &[], 0xaa);
        let mut payable = query(u, v, t, true, site == "PAY");
        payable.extend(bc![END]);
        let mut program = vec![];
        if site == "MAIN" {
            program.extend(query(u, v, t, false, true));
        }
        program.extend(send(if site == "LOCK" { s } else { u }, w.v, 3 * HAC));
        program.extend(bc![END]);
        let initial = w.setup(
            &[image(vec![(65, payable.clone())])],
            &[w.setup_tx(0, vec![pay(s, 9 * HAC), pay(u, 9 * HAC)])],
        );
        let start = fund(&fund(&initial, w.p, 100 * HAC), v, 9 * HAC);
        Self {
            start,
            proof,
            s,
            program,
            lock,
            payable,
        }
    }
    fn run(&self, w: &World, r: &Row) {
        let mut signs = vec![&w.sponsor];
        let mut required = vec![];
        let mut hidden = vec![];
        let mut h = String::new();
        let mut e = String::new();
        for (tag, mode, who) in [('U', r[1], &w.i), ('V', r[2], &w.n)] {
            if matches!(mode, "X" | "E") {
                required.push(addr(who));
                e.push(tag);
            }
            if matches!(mode, "X" | "I") {
                hidden.push(income(addr(who), HAC));
                h.push(tag);
            }
            if r[5].contains(tag) {
                signs.push(who);
            }
        }
        assert_eq!(r[3].trim_matches('∅'), h);
        assert_eq!(r[4].trim_matches('∅'), e);
        let mut actions = vec![];
        if !required.is_empty() {
            actions.push(Act::RequiredSigners(
                RequiredSigners::create_by_addrs(required).unwrap(),
            ));
        }
        if !hidden.is_empty() {
            actions.push(select(0, 0, hidden));
        }
        if r[7] == "LOCK" {
            actions.push(self.proof.clone());
        }
        actions.push(one(vec![maincall(self.program.clone()), pay(w.o, 1)]));
        let tx = signed(3, &signs, &[], zhu(FEE), 99, NOW - 30, actions);
        let policy = mainnet::params::address_policy();
        let signature = tx.tx().verify_signature(&policy);
        let head = if r[11] == "static" {
            assert_eq!(r[12], "REJECT");
            let e = signature.unwrap_err();
            let msg = w
                .chain
                .block(&self.start, std::slice::from_ref(&tx))
                .err()
                .expect("static rejection");
            note(format!("H={h} E={e:?} supplied {}. {msg}", r[5]));
            let key = if r[10] == "overlap" {
                "overlaps intrinsic"
            } else {
                "Type3"
            };
            assert!(e.msg.contains(key) && msg.contains(key), "{e:?}, {msg}");
            assert_eq!(
                CoreStateRead::wrap(&reader(&self.start))
                    .tx_exist(&tx.id())
                    .unwrap(),
                None
            );
            assert_eq!(&r[19..], &["0", "0", "0"]);
            self.start.clone()
        } else {
            signature.unwrap();
            let stop = if r[11] == "dynamic" {
                "payer missing"
            } else {
                "-"
            };
            assert_eq!(r[12] == "ACCEPT", stop == "-");
            let mut bill = Bill::subtotal(stop, -(num(r[17]) as i64));
            bill.cost[3] = num(r[20]) as i64;
            bill.cost[2] = num(r[21]) as i64 * 64;
            let (after, t) = w.run(&self.start, &[tx], &[bill]);
            let report = &t[0];
            let calls =
                |code: &[u8]| report.frames.iter().filter(|f| f.code == code).count() as u64;
            assert_eq!(calls(&self.program), 1);
            assert_eq!(
                48 + 64 * calls(&self.lock) + 80 * calls(&self.payable),
                num(r[19])
            );
            let c = (signs.len() - 1) as u8;
            assert_eq!(c as u64, num(r[8]));
            let results: Vec<_> = sites(report, ACTVIEW as u8)
                .map(|(f, s)| (f.code[s.pc + 1], reply(s).cloned()))
                .collect();
            if r[9] == "-" {
                assert!(results.is_empty());
            } else {
                assert_eq!(c as u64, num(r[9]));
                assert!(!results.is_empty());
                for batch in results.chunks(4) {
                    assert_eq!(
                        batch,
                        [
                            (9, Some(Value::Bool(r[5].contains('U')))),
                            (9, Some(Value::Bool(r[5].contains('V')))),
                            (10, Some(Value::U8(c))),
                            (11, Some(Value::Bool(c as u64 >= num(r[6]))))
                        ]
                    );
                }
            }
            assert_eq!(
                puts(report),
                vec![(b'k', Value::U8(c)); num(r[21]) as usize]
            );
            after
        };
        for (a, amount) in [
            (addr(&w.i), num(r[14]) * HAC),
            (self.s, num(r[15]) * HAC),
            (w.v, num(r[16]) * HAC),
            (w.o, num(r[17])),
            (addr(&w.n), 9 * HAC),
        ] {
            assert_eq!(zbal(&head, a), amount);
        }
        if r[18] == "∅" {
            w.status(&head, &[]);
        } else {
            w.status(&head, &[(b'k', Value::U8(num(r[18]) as u8))]);
        }
    }
}
#[test]
fn sig_mandates() {
    let w = World::new("consent");
    let mut bindings = std::collections::HashMap::new();
    placements(
        "SIG",
        table(include_str!("../../../semantics/hvm/consent.tsv")),
        |r, _| {
            bindings
                .entry((r[6], r[7]))
                .or_insert_with(|| Binding::new(&w, r))
                .run(&w, r)
        },
    );
}
