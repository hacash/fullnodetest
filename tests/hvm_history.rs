//! Conditional compositions from review/HVM-MAP.md and the list comparisons
//! from review/BASELINE.md. Each candidate has two independent signed probes.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;
use base::{CoreStateRead, corestate::HacReconciliation};
use field::{Address, Amount, BytesW2, Encode};
use hvm::state::{
    KEY_CONTRACT, KEY_CONTRACT_EDITION, KEY_CONTRACT_STATUS, StatusMap, StatusSto, VMStateRead,
    state_key,
};
use mainnet::MainnetAction as Action;
use protocol::guard::RequiredSigners;
use s::*;
use sys::Account;
use vmwire::rt::{
    Bytecode::*, CodeConf, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddrListW1,
    ContractAddress, ContractEdit, ContractSto, ContractUserFunc, ContractUserFuncList,
    FuncArgvTypes, Value, ValueTy,
};
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
#[allow(dead_code)]
#[path = "semantic/contracts/images.rs"]
mod images;
use images::*;
#[allow(dead_code)]
#[path = "semantic/contracts/harness.rs"]
mod harness;
use harness::*;
#[path = "semantic/hvm_history/lists.rs"]
mod lists;
#[path = "semantic/hvm_history/reentry.rs"]
mod reentry;

const HAC: u64 = 100_000_000;

#[derive(Clone, Copy, PartialEq)]
enum Sign {
    Omit,
    Signed,
    Missing,
}
use Sign::*;

fn signer_query(who: Address) -> Vec<u8> {
    let mut code = vec![];
    put_literal(&mut code, who.as_bytes());
    code.extend(bc![ACTVIEW, 9]);
    code
}

// The distinct deployer pays every setup cost. No direct changes to the
// deployed snapshot are necessary, even to reach P's exact opening amount.
fn issuer() -> Account {
    account("HVM pair deployer")
}
fn contract(n: u32) -> ContractAddress {
    ContractAddress::calculate(
        &addr(&issuer()),
        &n.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap()
}
fn setup(f: &Fixture, images: &[ContractSto], payment: Option<(Address, u64)>) -> Snap {
    let owner = issuer();
    let setup = Chain::new(addr(&account("HVM pair opening miner")));
    let start = fund(
        &fund(&setup.parent(899_999), addr(&owner), 1000 * HAC),
        f.p,
        100 * HAC,
    );
    let mut txs = Vec::new();
    for (i, im) in images.iter().enumerate() {
        let n = i as u32 + 1;
        txs.push(signed(
            3,
            &[&owner],
            &[],
            zhu(10_000),
            99,
            NOW - 2000 + u64::from(n),
            vec![install(n, im, vec![])],
        ));
    }
    if let Some((to, n)) = payment {
        txs.push(signed(
            3,
            &[&owner],
            &[],
            zhu(10_000),
            99,
            NOW - 1900,
            vec![pay(addr(&owner), to, n)],
        ));
    }
    let head = setup.block(&start, &txs).expect("all signed prerequisites");
    for t in &txs {
        assert_eq!(indexed(&head, t), Some(899_999));
    }
    assert_eq!(zbal(&head, f.p), 100 * HAC);
    assert_eq!(zbal(&head, f.chain.miner), 0);
    head
}

fn candidate(
    f: &Fixture,
    base: &Snap,
    mode: Sign,
    targets: &[ContractAddress],
    business: Action,
    predicted: Prediction<'_>,
) -> (Snap, Option<meter::Report>) {
    let mut acts = vec![];
    if mode != Omit {
        acts.push(Action::RequiredSigners(
            RequiredSigners::create_by_addrs(vec![addr(&f.other)]).unwrap(),
        ));
    }
    acts.push(business);
    let tx = f.multi(901, 99, targets, acts, mode == Signed);
    note(format!(
        "M={} V={} tx={}",
        hex::encode(f.p.as_bytes()),
        hex::encode(addr(&f.other).as_bytes()),
        hex::encode(tx.id().as_ref())
    ));
    if mode == Missing {
        let reason = f
            .chain
            .block(base, std::slice::from_ref(&tx))
            .err()
            .expect("guard without signer");
        assert!(
            reason.contains("SignW2 length 1 != deterministic signer count 2"),
            "{reason}"
        );
        assert_eq!(indexed(base, &tx), None);
        focal_block();
        return (base.clone(), None);
    }
    let mut result = run(f, base, &[tx], "", &[predicted], true);
    focal_block();
    let report = result.reports.pop().unwrap();
    assert!(result.reports.is_empty());
    (result.snap, Some(report))
}

// Each read and its contrary assertion run on separate siblings. Both
// execute the same external View before the answer is compared in Main.
fn probes(f: &Fixture, head: &Snap, targets: &[ContractAddress], read: impl Fn(bool) -> Vec<u8>) {
    for pass in [true, false] {
        let tx = f.multi(970, 99, targets, vec![main_raw(read(pass))], false);
        let result = f.chain.block(head, std::slice::from_ref(&tx));
        if pass {
            let after = result.expect("probe");
            assert_eq!(indexed(&after, &tx), Some(head.bind().height + 1));
        } else {
            let error = result.err().expect("contrary assertion must fail");
            assert!(error.contains("ThrowAbort"), "{error}");
        }
        assert_eq!(indexed(head, &tx), None);
    }
}

fn approval(f: &Fixture, mode: Sign) {
    let a = contract(1);
    let mut vote = bc![PU8, b'k', P1, SPUT];
    vote.extend(signer_query(addr(&f.other)));
    vote.extend(bc![NOT, RET]);
    let quote = |n: u8| no_args(1, bc![PU8, n, RET]);
    let old = image(&[], &[], vec![hook(1, vote.clone())], vec![quote(2)]);
    let edit = packet(1, vec![hook(1, bc![PTRUE, RET])], vec![quote(3)]);
    let new = edited(&old, &edit);
    let base = setup(f, std::slice::from_ref(&old), None);
    check_record(&base, a, &old, &[], 0);
    let mut bill = Bill(80, load(&old));
    bill.add(&vote);
    let ok = mode == Signed;
    let prediction = Prediction::new(bill.price(64, 0), if ok { "-" } else { "Change" })
        .priced(edit.size() as u64);
    let (head, report) = candidate(f, &base, mode, &[a], update(a, edit), prediction);
    if let Some(r) = report {
        assert_eq!(r.frames.len(), 1);
        assert_eq!(r.frames[0].code, vote);
        assert_eq!(r.frames[0].returned, Some(Value::Bool(!ok)));
        assert_eq!(key_trace(&r), ["k=1"]);
        assert!(sites(&r, SPUT)[0].ordinal < sites(&r, ACTVIEW)[0].ordinal);
    }
    if ok {
        check_record(&head, a, &new, &[(b'k', Value::U8(1))], 0);
    } else {
        check_record(&head, a, &old, &[], 0);
    }
    probes(f, &head, &[a], |pass| {
        bc![
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            1,
            PU8,
            if pass == ok { 3 } else { 2 },
            EQ,
            AST,
            END
        ]
    });
}

fn inherited(f: &Fixture, mode: Sign) {
    let [l, p, b] = [1, 2, 3].map(contract);
    let u = addr(&f.other);
    let mut helper = bc![NTENV, 1];
    put_literal(&mut helper, b.to_addr().as_bytes());
    helper.extend(bc![EQ, AST, PU8, b'k', PU8, 7, SPUT, END]);
    let lib = image(
        &[],
        &[],
        vec![],
        vec![typed(1, true, &[], None, helper.clone())],
    );
    let mut require = bc![DUP, P0, ITEMGET];
    put_literal(&mut require, u.as_bytes());
    require.extend(bc![
        EQ, SWAP, P1, ITEMGET, PBUF, 3, 0xf8, 1, 3, EQ, AND, ACTENV, 2
    ]);
    put_literal(&mut require, f.p.as_bytes());
    require.extend(bc![EQ, AND]);
    require.extend(signer_query(u));
    require.push(AND as u8);
    let receive = branch(
        require,
        bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, POP, END],
        bc![P1, RET],
    );
    let parent = image(&[], &[l], vec![hook(65, receive.clone())], vec![]);
    let reader = user(4, true, false, true, bc![PU8, b'k', SGET, TNIL, RET]);
    let child = image(&[p, l], &[], vec![], vec![reader]);
    let images = [lib, parent, child];
    let base = setup(f, &images, Some((u, 9)));
    let ok = mode == Signed;
    let main = payment_body(Some(u), b.to_addr(), 3);
    let mut bill = Bill(48, 0);
    if ok {
        bill.0 += 80;
        // The three comparisons of full addresses each span two resource units.
        bill.1 += images.iter().map(load).sum::<i64>() + 3;
        bill.add(&main);
        bill.path(&receive, &[true]);
        bill.add(&helper);
    } else {
        bill.add(through(&main, ACTION));
    }
    let pred = Prediction::new(
        bill.price(if ok { 64 } else { 0 }, 0),
        if ok { "-" } else { "error:ActCallError(604)" },
    );
    let (head, report) = candidate(f, &base, mode, &[], main_raw(main), pred);
    if let Some(r) = report {
        assert_eq!(r.frames.len(), if ok { 3 } else { 1 });
        if ok {
            assert_eq!(r.frames[1].code, receive);
            assert_eq!(r.frames[2].code, helper);
            assert_eq!(key_trace(&r), ["k=7"]);
            assert_eq!(r.frames[1].returned, Some(Value::Nil));
        } else {
            assert!(
                r.error
                    .unwrap()
                    .msg
                    .contains("signature verification failed")
            );
        }
    }
    assert_eq!(zbal(&head, u), if ok { 6 * HAC } else { 9 * HAC });
    for (i, who) in [l, p, b].into_iter().enumerate() {
        check_record(&base, who, &images[i], &[], 0);
        if who == b && ok {
            check_record(&head, b, &images[i], &[(b'k', Value::U8(7))], 3 * HAC);
        } else {
            check_record(&head, who, &images[i], &[], 0);
        }
    }
    probes(f, &head, &[b], |pass| {
        bc![
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            4,
            if pass == ok { PFALSE } else { PTRUE },
            EQ,
            AST,
            END
        ]
    });
}

#[test]
fn conditional_hvm_pairs() {
    let f = Fixture::new();
    for (id, body) in [
        (26, approval as fn(&Fixture, Sign)),
        (27, inherited),
        (29, reentry::recursive),
    ] {
        for (label, mode) in [("omitted", Omit), ("signed", Signed), ("missing", Missing)] {
            verify(&format!("PAIRH-{id:03}.{label}"), "BLOCK", || {
                body(&f, mode)
            });
        }
    }
    finish()
}
