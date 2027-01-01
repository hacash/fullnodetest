//! Signed discriminators for ambiguous receiver and deferred entry bodies.
//! See tests/semantic/evidence/CLEANUP_IDENTITY.md for the separate scopes.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;

use field::{AddrOrPtr, Address, BytesW2, Encode};
use hvm::state::{self, StatusMap, StatusSto};
use protocol::transfer::{TransferHacFromTo, TransferHacTo};
use s::*;
use sys::Account;
use vmwire::{
    contract::{ContractDeploy, P2SHScriptProve},
    rt::{
        Bytecode::*, CodeConf, CodeStuff, ContractAbstCall, ContractAbstCallList,
        ContractAddrListW1, ContractAddress, ContractSto, ContractUserFunc, ContractUserFuncList,
        FuncArgvTypes, Value, ValueTy,
    },
};

const H: u64 = 900_000;
const HAC: u64 = 100_000_000;
const PRICE: u64 = 10_000;
const LIMIT: usize = 18_009;
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }

fn pay(to: Address, n: u64) -> Act {
    Act::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), zhu(n * HAC)))
}

fn direct(x: Address, y: Address) -> Act {
    Act::TransferHacFromTo(TransferHacFromTo::new(
        AddrOrPtr::Addr(x),
        AddrOrPtr::Addr(y),
        zhu(HAC),
    ))
}

fn buf(v: &[u8]) -> Vec<u8> {
    [bc![PBUF, u8::try_from(v.len()).unwrap()], v.to_vec()].concat()
}

fn send(x: Address, y: Address, n: u8) -> Vec<u8> {
    [
        buf(&[x.encode(), y.encode(), vec![248, 1, n]].concat()),
        bc![ACTION, 14],
    ]
    .concat()
}

fn image(hooks: Vec<(u8, Vec<u8>)>, view: bool) -> ContractSto {
    let mut img = ContractSto {
        abstcalls: ContractAbstCallList::from(
            hooks
                .into_iter()
                .map(|(sel, code)| ContractAbstCall {
                    sign: [sel].into(),
                    code_stuff: CodeStuff {
                        conf: Default::default(),
                        data: BytesW2::from(code).unwrap(),
                    },
                    ..Default::default()
                })
                .collect(),
        )
        .unwrap(),
        ..Default::default()
    };
    if view {
        img.userfuncs = ContractUserFuncList::from(vec![ContractUserFunc {
            sign: [0, 0, 0, 9].into(),
            fncnf: [0x80].into(),
            pmdf: FuncArgvTypes::from_types(None, vec![ValueTy::Bytes]).unwrap(),
            code_stuff: CodeStuff {
                conf: Default::default(),
                data: BytesW2::from(bc![SGET, RET]).unwrap(),
            },
            ..Default::default()
        }])
        .unwrap();
    }
    img
}

struct World {
    chain: Chain,
    signer: Account,
    funder: Account,
    p: Address,
}

impl World {
    fn new(profile: &str) -> Self {
        let role = |s: &str| account(&format!("receivers/{profile}/{s}"));
        let signer = role("P");
        Self {
            p: addr(&signer),
            signer,
            funder: role("N"),
            chain: Chain::new(addr(&role("M"))),
        }
    }
    fn c(&self, i: usize) -> ContractAddress {
        ContractAddress::calculate(
            &self.p,
            &(i as u32).into(),
            &mainnet::params::address_policy(),
        )
        .unwrap()
    }
    fn a(&self, i: usize) -> Address {
        self.c(i).to_addr()
    }
    fn tx(&self, serial: u64, list: &[Address], actions: Vec<Act>) -> Tx {
        signed(
            3,
            &[&self.signer],
            list,
            zhu(PRICE),
            99,
            NOW - 30 + serial,
            actions,
        )
    }
    fn deploy(&self, images: Vec<ContractSto>, payments: Vec<Act>) -> Snap {
        let issuer = Chain::new(addr(&account("receivers/setup miner")));
        let parent = fund(
            &fund(&issuer.parent(H - 1), self.p, 1_000_000 * HAC),
            addr(&self.funder),
            1_000_000 * HAC,
        );
        let mut transactions = vec![];
        for (i, contract) in images.into_iter().enumerate() {
            let nonce = i as u32 + 1;
            let act = Act::ContractDeploy(ContractDeploy {
                protocol_cost: zhu((contract.size() as u64 + 64) * 5_000_000),
                nonce: nonce.into(),
                contract,
                marks: Default::default(),
                construct_argv: Default::default(),
            });
            transactions.push(signed(
                3,
                &[&self.signer],
                &[],
                zhu(PRICE),
                99,
                NOW - 1_000 + nonce as u64,
                vec![act],
            ));
        }
        transactions.push(signed(
            3,
            &[&self.funder],
            &[],
            zhu(PRICE),
            99,
            NOW - 400,
            payments,
        ));
        issuer
            .block(&parent, &transactions)
            .expect("signed deployments and deposits")
    }
    fn compare(&self, head: &Snap, i: usize, expected: &[(u8, u8)]) {
        let mut map = StatusMap::default();
        for &(k, v) in expected {
            map.set_or_remove(vec![k], Value::U8(v)).unwrap();
        }
        let packet = (!map.is_empty()).then(|| StatusSto::from_status_map(&map).unwrap().encode());
        assert_eq!(
            head.get(&state::state_key(state::KEY_CONTRACT_STATUS, &self.c(i)))
                .unwrap(),
            packet,
            "status map at deployment {i}"
        );
    }
    fn denied(&self, parent: &Snap, tx: Tx, cause: &str) {
        let id = parent.id();
        let message = self.chain.block(parent, &[tx]).err().expect("must reject");
        assert!(message.contains(cause), "{message} (expected {cause})");
        assert_eq!(parent.id(), id);
    }
}

#[derive(Clone, Copy)]
struct Schedule {
    id: usize,
    p: usize,
    n: usize,
    batch: bool,
}
const ALL: [Schedule; 8] = [
    Schedule {
        id: 57,
        p: 1,
        n: 128,
        batch: true,
    },
    Schedule {
        id: 58,
        p: 8,
        n: 127,
        batch: true,
    },
    Schedule {
        id: 59,
        p: 8,
        n: 128,
        batch: true,
    },
    Schedule {
        id: 60,
        p: 8,
        n: 128,
        batch: false,
    },
    Schedule {
        id: 61,
        p: 9,
        n: 128,
        batch: false,
    },
    Schedule {
        id: 62,
        p: 10,
        n: 128,
        batch: false,
    },
    Schedule {
        id: 63,
        p: 10,
        n: 120,
        batch: true,
    },
    Schedule {
        id: 64,
        p: 10,
        n: 121,
        batch: true,
    },
];

impl Schedule {
    fn base(self) -> usize {
        49 * usize::from(self.batch) * (1 + self.p) + 198 * self.p + 34 * self.n
    }
    fn observed(self) -> usize {
        (self.p * 2 + self.n).min(1 + (LIMIT - self.base()) / 81)
    }
    fn bad(self) -> bool {
        self.base() + 81 * (self.p * 2 + self.n) > LIMIT
    }
    fn deployment(self, w: &World, lo: usize, hi: usize, checking: bool) -> Snap {
        let mut images = vec![];
        let mut funding = vec![];
        let d = if checking {
            checking_cleanup()
        } else {
            bc![END]
        };
        for i in 1..=self.p {
            let mut permit = bc![PNIL, NTCTL, 1, POP];
            if i == 1 {
                for k in lo..=hi {
                    permit.extend(bc![PBUF, 1, k, NTCTL, 21, NTCTL, 1, POP]);
                }
            }
            permit.push(END as u8);
            images.push(image(
                vec![(50, d.clone()), (55, permit), (65, bc![END])],
                checking,
            ));
            images.push(image(
                vec![(50, d.clone()), (65, bc![PNIL, NTCTL, 1, POP, END])],
                checking,
            ));
            funding.push(pay(w.a(2 * i - 1), 1));
        }
        let setup = w.deploy(images, funding);
        // Exact archival siblings use the original detached principal reset.
        if checking {
            setup
        } else {
            fund(&setup, w.p, 100 * HAC)
        }
    }
    fn actions(self, w: &World, mut prefix: Vec<u8>) -> Vec<Act> {
        if self.batch {
            for i in 1..=self.p {
                prefix.extend(send(w.a(2 * i - 1), w.a(2 * i), 1));
            }
            prefix.push(END as u8);
            vec![maincall(prefix)]
        } else {
            let mut txs = vec![];
            if !prefix.is_empty() {
                prefix.push(END as u8);
                txs.push(maincall(prefix));
            }
            txs.extend((1..=self.p).map(|i| direct(w.a(2 * i - 1), w.a(2 * i))));
            txs
        }
    }
}

// Cost 16 per arithmetic group. The finite loop adds 5 for DEC,
// DUP and BRS per iteration, plus 2 for initial PU16 and final POP.
// Group the arithmetic so the back-edge resource charge stays small.
fn pad(cost: usize) -> Vec<u8> {
    let group = bc![P1, P1, P1, MULDIV, POP];
    let mut v = vec![];
    let mut left = cost;
    if cost >= 135 {
        let loops = (cost - 2) / 133;
        v.extend(bc![PU16, loops >> 8, loops & 255]);
        v.extend(group.repeat(8));
        v.extend(bc![DEC, 1, DUP, BRS, 211, POP]);
        left = (cost - 2) % 133;
    }
    v.extend(group.repeat(left / 16));
    v.extend(vec![NOP as u8; left % 16]);
    v
}

#[test]
fn owner_at_every_reached_cleanup() {
    let w = World::new("cbk-capacity");
    for q in ALL {
        let mut start = None;
        verify(&format!("CONTROL.CI.BASE.{:03}", q.id), "BLOCK", || {
            let parent = q.deployment(&w, 1, q.n, false);
            let tx = w.tx(0, &[], q.actions(&w, vec![]));
            if q.bad() {
                w.denied(&parent, tx, "compute gas limit")
            } else {
                let after = w.chain.block(&parent, &[tx]).unwrap();
                for i in 1..=q.p {
                    assert_eq!(zbal(&after, w.a(2 * i)), HAC);
                    assert_eq!(zbal(&after, w.a(2 * i - 1)), 0);
                }
            }
            start = Some(parent);
        });
        let parent = start.unwrap();
        for first in (0..q.observed()).step_by(16) {
            verify(
                &format!("CONTROL.CI.STOP.{:03}.{:03}", q.id, first),
                "BLOCK",
                || {
                    for i in first..(first + 16).min(q.observed()) {
                        let slack = LIMIT - 1 - q.base() - 81 * i;
                        let prefix = if q.batch {
                            pad(slack)
                        } else if slack > 49 {
                            pad(slack - 49)
                        } else {
                            vec![]
                        };
                        let tx = w.tx(1, &[], q.actions(&w, prefix));
                        let mut report =
                            meter::trace(&w.chain, &parent, std::slice::from_ref(&tx), 0);
                        let owner = (q.p * 2).saturating_sub(i).max(1);
                        let cost =
                            q.base() + 81 * i + 1 + if q.batch || slack > 49 { slack } else { 0 };
                        w.denied(
                            &parent,
                            tx,
                            &format!(
                                "compute gas limit exceeded: used {} > limit {LIMIT}",
                                cost + 80
                            ),
                        );
                        let exit = report.exit.take().expect("diagnostic gas failure");
                        assert_eq!(exit.chain[0].contract, Some(w.a(owner)));
                        assert_eq!(report.cost[0], cost as i64);
                        assert_eq!(
                            report.frames.iter().filter(|f| f.code == bc![END]).count(),
                            i + 1
                        );
                        note(format!("STOP {i} {owner} {cost}"));
                    }
                },
            );
        }
    }
    finish();
}

const COUNTER: u8 = 220;
fn position() -> Vec<u8> {
    // Fetch the next 1-based slot and increment it. Leave the old slot and
    // the expected bytes on the stack. Never use the expected bytes as inputs
    // to the operation that actually discovers the context or intent.
    bc![
        PU8, COUNTER, GGET, DUP, INC, 1, PU8, COUNTER, SWAP, GPUT, DUP, GGET
    ]
}
fn checking_cleanup() -> Vec<u8> {
    [
        bc![TNIL, AST],
        position(),
        bc![
            NTENV, 1, CBYTES, PNIL, NTCTL, 26, BRS, 5, PBUF, 1, 0, JMPS, 3, PNIL, NTCTL, 28, CAT,
            EQ, BRS, 2, PTRUE, RET, DUP, SPUT, END
        ],
    ]
    .concat()
}
fn tape(items: &[Vec<u8>]) -> Vec<u8> {
    let mut code = bc![PU8, COUNTER, P1, GPUT];
    for (i, item) in items.iter().enumerate() {
        code.extend(bc![PU8, i + 1]);
        code.extend(buf(item));
        code.push(GPUT as u8);
    }
    code
}
fn record(w: &World, i: usize, kind: usize) -> Vec<u8> {
    [w.a(i).encode(), bc![kind]].concat()
}

// Signed reads use the same child for the expected list and a list with
// the last expectation reversed. An absent or zero entry is distinguished.
fn probe(w: &World, head: &Snap, owners: usize, checks: &[(usize, u8, Option<u8>)]) {
    let table: Vec<_> = std::iter::once(w.p)
        .chain((1..=owners).map(|i| w.a(i)))
        .collect();
    for bad in [true, false] {
        let mut code = vec![];
        for (j, &(owner, k, n)) in checks.iter().enumerate() {
            code.extend(bc![PBUF, 1, k, CALLEXTVIEW, owner, 0, 0, 0, 9]);
            match n {
                Some(d) => code.extend(bc![PU8, d, EQ]),
                None => code.push(TNIL as u8),
            }
            if j == checks.len() - 1 {
                if !bad {
                    code.push(NOT as u8);
                }
                code.push(RET as u8);
            } else {
                code.push(AST as u8);
            }
        }
        let tx = w.tx(9, &table, vec![maincall(code)]);
        if bad {
            w.denied(head, tx, "main call return error code")
        } else {
            let result = w.chain.block(head, &[tx]).expect("signed read");
            for i in 1..=owners {
                assert_eq!(zbal(&result, w.a(i)), zbal(head, w.a(i)));
            }
        }
    }
}

#[test]
fn owner_and_intent_order() {
    let w = World::new("cbk-capacity");
    for q in ALL {
        for lo in (1..=q.n).step_by(16) {
            let hi = (lo + 15).min(q.n);
            verify(
                &format!("CONTROL.CI.ORDER.{:03}.{:03}", q.id, lo),
                "BLOCK",
                || {
                    let parent = q.deployment(&w, lo, hi, true);
                    let owners = (2..=q.p * 2)
                        .rev()
                        .map(|i| (i, 0))
                        .chain((lo..=hi).rev().map(|k| (1, k)))
                        .chain(std::iter::once((1, 0)))
                        .collect::<Vec<_>>();
                    let entries: Vec<_> = owners.iter().map(|&(i, k)| record(&w, i, k)).collect();
                    let run = |expected: &[Vec<u8>]| w.tx(1, &[], q.actions(&w, tape(expected)));
                    let mut wrong = entries.clone();
                    wrong[0][0..21].copy_from_slice(&w.a(1).encode());
                    w.denied(&parent, run(&wrong), ".Deferred return error code");
                    let mut wrong = entries.clone();
                    let j = 2 * q.p - 1;
                    wrong[j][21] = if hi == lo { 0 } else { (hi - 1) as u8 };
                    w.denied(&parent, run(&wrong), ".Deferred return error code");
                    let mut wrong = entries.clone();
                    wrong.last_mut().unwrap()[21] = lo as u8;
                    w.denied(&parent, run(&wrong), ".Deferred return error code");
                    let head = w
                        .chain
                        .block(&parent, &[run(&entries)])
                        .expect("signed ordered cleanup");
                    let mut reads = vec![];
                    for i in 1..=q.p * 2 {
                        let mut collect = vec![];
                        for (j, &(owner, _)) in owners.iter().enumerate() {
                            if owner == i {
                                let pos = (j + 1) as u8;
                                collect.push((pos, pos));
                                reads.push((owner, pos, Some(pos)));
                            }
                        }
                        w.compare(&head, i, &collect);
                        assert_eq!(zbal(&head, w.a(i)), if i % 2 == 0 { HAC } else { 0 });
                    }
                    probe(&w, &head, 2 * q.p, &reads);
                },
            );
        }
    }
    finish();
}

// One identical byte array is used for both locks and both inherited
// synchronous hook selectors. Only actual input types distinguish the arms.
const REENTER: u8 = 221;
const DECLINE: u8 = 222;
fn shared_gate(w: &World, script: bool) -> Vec<u8> {
    let mut b = vec![];
    let (peer, digit) = if script {
        b.extend(bc![
            DUP, P0, ITEMGET, PBUF, 1, 0xaa, EQ, AST, DUP, P1, ITEMGET, PU16, 0, 14, EQ, AST, DUP,
            PU8, 4, ITEMGET, TNIL, AST
        ]);
        (2, 3)
    } else {
        (0, 1)
    };
    b.extend(bc![
        DUP, PU8, peer, ITEMGET, CBYTES, SWAP, PU8, digit, ITEMGET, CAT, NTENV, 1, CBYTES, SWAP,
        CAT, PU8, COUNTER, GGET, GGET, EQ, BRS, 2, PTRUE, RET, PU8, COUNTER, GGET, DUP, INC, 1,
        PU8, COUNTER, SWAP, GPUT
    ]);
    let recursive = send(w.a(2), w.a(3), 1);
    b.extend(bc![DUP, PU8, REENTER, GGET, EQ, NOT, BRS, recursive.len()]);
    b.extend(recursive);
    if !script {
        b.extend(bc![
            DUP, DUP, SPUT, PBUF, 1, b'r', NTCTL, 81, NOT, BRS, 4, PNIL, NTCTL, 1, POP
        ]);
    }
    b.extend(bc![PU8, DECLINE, GGET, EQ, RET]);
    b
}
fn shared_body(w: &World) -> Vec<u8> {
    let abst = shared_gate(w, false);
    let script = shared_gate(w, true);
    let jump = u8::try_from(abst.len()).unwrap();
    [
        bc![DUP, P0, ITEMGET, TIS, ValueTy::Bytes, BRS, jump],
        abst,
        script,
    ]
    .concat()
}
fn proof(lock: &[u8], libs: Vec<ContractAddress>) -> (Address, Act) {
    let w = P2SHScriptProve {
        argvkey: BytesW2::from(vec![0xaa]).unwrap(),
        adrlibs: ContractAddrListW1::from(libs).unwrap(),
        codeconf: Default::default(),
        lockbox: BytesW2::from(lock.to_vec()).unwrap(),
        merkels: Default::default(),
        marks: Default::default(),
    };
    let script = vmwire::rt::calc_scriptmh_from_lockbox(
        &w.adrlibs,
        CodeConf::parse(0).unwrap(),
        lock,
        &w.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap();
    (script.address, Act::P2SHScriptProve(w))
}

struct Run {
    calls: Vec<u8>,
    expect: Vec<Vec<u8>>,
    read: Vec<(usize, u8, Option<u8>)>,
}
impl Run {
    fn new(w: &World, s: Address, z: Address, reverse: bool) -> Self {
        let (a, b) = (w.a(2), w.a(3));
        let mut legs = [(s, a, 3), (z, b, 2), (a, b, 1), (b, a, 1)];
        if reverse {
            legs.swap(0, 1);
            legs.swap(2, 3);
        }
        let mut calls = vec![];
        let mut expect = vec![];
        let mut read = vec![];
        for (src, dst, n) in legs {
            calls.extend(send(src, dst, n));
            for (this, other) in [(src, dst), (dst, src)] {
                expect.push([this.encode(), other.encode(), vec![248, 1, n]].concat());
                if this.version() == 1 {
                    let slot = expect.len() as u8;
                    read.push((if this == a { 2 } else { 3 }, slot, Some(slot)));
                }
            }
        }
        for owner in if reverse { [2, 3] } else { [3, 2] } {
            expect.push(record(w, owner, 0));
            let slot = expect.len() as u8;
            read.push((owner, slot, Some(slot)));
        }
        // Confirm absence at the provider and at the wrong children too.
        for &(owner, k, _) in &read.clone() {
            read.push((1, k, None));
            read.push((5 - owner, k, None));
        }
        Self {
            calls,
            expect,
            read,
        }
    }
    fn program(&self, decision: &str, wrong: usize, recursive: usize) -> Act {
        let mut expected = self.expect.clone();
        if wrong != 0 {
            // Replace only the context address. Preserve peer and amount.
            let slot = wrong - 1;
            let alt = expected[slot ^ 1][..21].to_vec();
            assert_ne!(&alt, &expected[slot][..21]);
            expected[slot][..21].copy_from_slice(&alt);
        }
        let decline = match decision {
            "lock" => 3,
            "payable" => 4,
            _ => 0,
        };
        let mut code = bc![PU8, COUNTER, GGET, TNIL, AST];
        code.extend(tape(&expected));
        code.extend(bc![
            PU8, REENTER, PU8, recursive, GPUT, PU8, DECLINE, PU8, decline, GPUT
        ]);
        code.extend_from_slice(&self.calls);
        if decision == "main" {
            code.extend(bc![PTRUE, RET]);
        } else {
            code.push(END as u8);
        }
        maincall(code)
    }
}

#[test]
fn shared_lock_permit_payable_and_inherited_cleanup() {
    let w = World::new("cleanup-ownership");
    for mode in ["plain", "lock", "payable", "main", "group"] {
        verify(&format!("CONTROL.CI.GATE.{mode}"), "BLOCK", || {
            let code = shared_body(&w);
            let (s, ws) = proof(&code, vec![]);
            let (z, wz) = proof(&code, vec![w.c(1)]);
            assert_ne!(s, z);
            let provider = image(
                vec![(50, checking_cleanup()), (55, code.clone()), (65, code)],
                true,
            );
            let mut child = image(vec![], false);
            child.inherit = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
            let parent = w.deploy(
                vec![provider, child.clone(), child],
                vec![pay(s, 9), pay(z, 9)],
            );
            let standard = Run::new(&w, s, z, false);
            let retained = Run::new(&w, s, z, mode != "plain");
            let build = |wrong, recursive| {
                let acts = retained.program("plain", wrong, recursive);
                let segment = if mode == "plain" {
                    acts
                } else {
                    let trial = standard.program(mode, 0, 0);
                    let lost = if mode == "group" {
                        select(2, 2, vec![trial, maincall(bc![PTRUE, RET])])
                    } else {
                        trial
                    };
                    select(1, 1, vec![lost, acts])
                };
                w.tx(2, &[], vec![ws.clone(), wz.clone(), segment])
            };
            // Three different live callback sites attempt the exact transfer
            // which succeeds when the caller resumes normally.
            for i in [1, 2, 5] {
                w.denied(&parent, build(0, i), "ActDisabled(223)");
            }
            for i in 1..=10 {
                let why = if i > 8 {
                    ".Deferred return error code"
                } else if mode == "plain" {
                    "return error code"
                } else {
                    "action ast select must succeed"
                };
                w.denied(&parent, build(i, 0), why);
            }
            let head = w
                .chain
                .block(&parent, &[build(0, 0)])
                .expect("shared hook chain");
            for (id, n) in [(s, 6), (z, 7), (w.a(2), 3), (w.a(3), 2), (w.a(1), 0)] {
                assert_eq!(zbal(&head, id), n * HAC);
            }
            for i in 1..=3 {
                let expected = retained
                    .read
                    .iter()
                    .filter_map(|&(owner, k, v)| {
                        if owner == i {
                            v.map(|val| (k, val))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                w.compare(&head, i, &expected);
            }
            probe(&w, &head, 3, &retained.read);
        });
    }
    finish();
}
