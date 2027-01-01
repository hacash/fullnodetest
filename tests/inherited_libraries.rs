//! Admission and dispatch of libraries reachable only through a parent.
#![allow(dead_code)]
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
use s::*;
use sys::Account;
use vmwire::rt::{
    Bytecode::*, CodeConf, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddrListW1,
    ContractAddress, ContractEdit, ContractSto, ContractUserFunc, ContractUserFuncList,
    FuncArgvTypes, Value, ValueTy,
};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
#[path = "semantic/contracts/images.rs"]
mod images;
use images::*;
#[path = "semantic/contracts/harness.rs"]
mod harness;
use harness::*;

fn bare(parents: &[ContractAddress], links: &[ContractAddress]) -> ContractSto {
    image(parents, links, vec![], vec![])
}
fn reject(f: &Fixture, base: &Snap, n: u32, candidate: &ContractSto, cause: &str) {
    let tx = f.deployment(n, candidate);
    let msg = f
        .chain
        .block(base, std::slice::from_ref(&tx))
        .err()
        .expect("deployment must fail");
    assert!(msg.contains(cause), "{msg}");
    assert!(indexed(base, &tx).is_none());
    assert!(
        VMStateRead::wrap(&reader(base))
            .contract(&f.c(n))
            .unwrap()
            .is_none()
    );
}

#[test]
fn only_explicit_parents_supply_functions_and_constructors() {
    let f = Fixture::new();
    // Child -> P -> L -> K. K's constructor writes only K. P can use L's
    // implementation and L's table, but neither library is a parent.
    let k = image(
        &[],
        &[],
        vec![hook(0, bc![P1, P1, SPUT, END])],
        vec![no_args(3, bc![PU8, 7, RET])],
    );
    let l = image(
        &[],
        &[f.c(1)],
        vec![hook(0, bc![P1, P2, SPUT, END])],
        vec![no_args(2, bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3, RET])],
    );
    let p = image(
        &[],
        &[f.c(2)],
        vec![],
        vec![no_args(1, bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 2, RET])],
    );
    let child = bare(&[f.c(3)], &[]);
    let head = f.setup(&[k.clone(), l.clone(), p, child.clone()], &[]);
    let call = |id: u8, v: u8| {
        f.tx(
            77,
            99,
            f.c(4),
            vec![main_raw(bc![
                PNIL, CALLEXT, 1, 0, 0, 0, id, PU8, v, EQ, AST, END
            ])],
        )
    };
    let after = f.chain.block(&head, &[call(1, 7)]).unwrap();
    check_record(&after, f.c(1), &k, &slots(&[1]), 0);
    check_record(&after, f.c(2), &l, &slots(&[2]), 0);
    check_record(&after, f.c(4), &child, &[], 0);
    for (id, expected, reason) in [
        (1, 8, "ThrowAbort"),
        (2, 7, "CallNotExist"),
        (3, 7, "CallNotExist"),
    ] {
        let msg = f
            .chain
            .block(&head, &[call(id, expected)])
            .err()
            .expect("refusal");
        assert!(msg.contains(reason), "{msg}");
    }
}

#[test]
fn indirect_mutable_libraries_are_refused_even_when_linked_locally() {
    let f = Fixture::new();
    for sign in [1, 2] {
        let mutable = image(&[], &[], vec![hook(sign, bc![END])], vec![]);
        let head = f.setup(&[mutable, bare(&[], &[f.c(1)]), bare(&[], &[f.c(2)])], &[]);
        for n in [2, 3] {
            reject(
                &f,
                &head,
                4,
                &bare(&[f.c(n)], &[f.c(1)]),
                &format!(
                    "inherited dependency {} must be update-locked",
                    f.c(1).to_readable()
                ),
            );
        }
        reject(&f, &head, 4, &bare(&[f.c(1)], &[]), "inherit parent");
    }
}

#[test]
fn direct_mutable_library_and_child_edits_remain_legal() {
    let f = Fixture::new();
    let editable = |parents: &[ContractAddress], libs: &[ContractAddress]| {
        image(parents, libs, vec![hook(2, bc![END])], vec![])
    };
    let mutable = editable(&[], &[]);
    let child = editable(&[f.c(3)], &[f.c(1)]);
    let head = f.setup(
        &[
            mutable.clone(),
            bare(&[], &[]),
            bare(&[], &[f.c(2)]),
            child.clone(),
        ],
        &[],
    );
    let change = packet(1, vec![], vec![no_args(8, bc![PU8, 9, RET])]);
    let tx = |n| f.tx(n as u64, 99, f.c(n), vec![update(f.c(n), change.clone())]);
    let after = f.chain.block(&head, &[tx(1), tx(4)]).unwrap();
    check_record(&after, f.c(1), &edited(&mutable, &change), &[], 0);
    check_record(&after, f.c(4), &edited(&child, &change), &[], 0);
    // The new child still has a parent and cannot become a direct parent.
    reject(
        &f,
        &after,
        5,
        &bare(&[f.c(4)], &[]),
        "cannot have parent inherit",
    );
}

#[test]
fn library_with_its_own_parent_stays_out_of_the_child_namespace() {
    let f = Fixture::new();
    let linked = bare(&[], &[f.c(2)]);
    let base = f.setup(&[bare(&[], &[]), bare(&[f.c(1)], &[]), linked], &[]);
    let child = bare(&[f.c(3)], &[]);
    let end = f.chain.block(&base, &[f.deployment(4, &child)]).unwrap();
    check_record(&end, f.c(4), &child, &[], 0);
    reject(
        &f,
        &base,
        4,
        &bare(&[f.c(2)], &[]),
        "cannot have parent inherit",
    );
}

#[test]
fn shared_dependencies_count_once_and_the_limit_is_inclusive() {
    let f = Fixture::new();
    let mut records = vec![bare(&[], &[])];
    for i in 1..=65 {
        records.push(bare(&[], &[f.c(i)]));
    }
    let head = f.setup(&records, &[]);
    let child = bare(&[f.c(65), f.c(64)], &[]);
    let end = f.chain.block(&head, &[f.deployment(67, &child)]).unwrap();
    check_record(&end, f.c(67), &child, &[], 0);
    let exact = bare(&[f.c(65)], &[]);
    let end = f.chain.block(&head, &[f.deployment(67, &exact)]).unwrap();
    check_record(&end, f.c(67), &exact, &[], 0);
    reject(
        &f,
        &head,
        67,
        &bare(&[f.c(66)], &[]),
        "inherited dependency count exceeds 64",
    );
}

#[test]
fn overlapping_library_and_parent_roles_keep_the_stricter_rule() {
    let f = Fixture::new();
    let shared = image(&[], &[], vec![hook(0, bc![END])], vec![]);
    let parent = image(&[], &[f.c(1)], vec![hook(0, bc![END])], vec![]);
    let head = f.setup(&[shared, parent], &[]);
    // CODE-017 shape. The linked constructor does not enter the parent set.
    let child = bare(&[f.c(2)], &[f.c(1)]);
    let end = f.chain.block(&head, &[f.deployment(3, &child)]).unwrap();
    check_record(&end, f.c(3), &child, &[], 0);
    reject(
        &f,
        &head,
        3,
        &bare(&[f.c(2), f.c(1)], &[]),
        "is declared by inherit parents",
    );
}

#[test]
fn updates_recheck_transitive_dependencies_on_the_candidate_image() {
    let f = Fixture::new();
    let k = bare(&[], &[]);
    let l = bare(&[], &[f.c(1)]);
    let p = bare(&[], &[f.c(2)]);
    let a = image(&[f.c(3)], &[], vec![hook(2, bc![END])], vec![]);
    let head = f.setup(&[k, l, p, a.clone()], &[]);
    let edit = packet(1, vec![], vec![no_args(8, bc![P1, RET])]);
    let tx = f.tx(12, 99, f.c(4), vec![update(f.c(4), edit.clone())]);
    let valid = f.chain.block(&head, std::slice::from_ref(&tx)).unwrap();
    check_record(&valid, f.c(4), &edited(&a, &edit), &[], 0);
    // Diagnostic snapshot only. Ordinary admission already forbids this graph.
    let mutable = image(&[], &[], vec![hook(1, bc![END])], vec![]);
    let injected = seed_image(&head, f.c(1), &mutable);
    let msg = f
        .chain
        .block(&injected, std::slice::from_ref(&tx))
        .err()
        .unwrap();
    assert!(
        msg.contains("inherited dependency") && msg.contains("must be update-locked"),
        "{msg}"
    );
    assert!(indexed(&injected, &tx).is_none());
    check_record(&injected, f.c(4), &a, &[], 0);
}

#[test]
fn loading_a_library_includes_its_inherited_providers_in_the_budget() {
    let f = Fixture::new();
    let mut records = vec![bare(&[], &[])];
    for i in 1..=63 {
        records.push(bare(&[], &[f.c(i)]));
    }
    // #65 inherits #64 and is a library of #66. The closure of #66
    // includes #65, #64 and the remaining 63 contracts.
    records.push(bare(&[f.c(64)], &[]));
    records.push(bare(&[], &[f.c(65)]));
    let head = f.setup(&records, &[]);
    reject(
        &f,
        &head,
        67,
        &bare(&[f.c(66)], &[]),
        "inherited dependency count exceeds 64",
    );
}

#[test]
fn inherited_ext_uses_the_library_instance_but_use_needs_a_local_implementation() {
    let f = Fixture::new();
    // K implements the getter, L inherits it. The two constructors give
    // the same status key distinct values on K and L.
    let k = image(
        &[],
        &[],
        vec![hook(0, bc![P1, P1, SPUT, END])],
        vec![no_args(3, bc![P1, SGET, RET])],
    );
    let l = image(
        &[f.c(1)],
        &[],
        vec![hook(0, bc![P1, P2, SPUT, END])],
        vec![],
    );
    let parent = |op: vmwire::rt::Bytecode| {
        image(
            &[],
            &[f.c(2)],
            vec![],
            vec![no_args(1, bc![PNIL, op, 0, 0, 0, 0, 3, RET])],
        )
    };
    let child = bare(&[f.c(3)], &[]);
    let head = f.setup(
        &[k.clone(), l.clone(), parent(CALLEXTVIEW), child.clone()],
        &[],
    );
    let call = |expected: u8| {
        f.tx(
            49,
            99,
            f.c(4),
            vec![main_raw(bc![
                PNIL, CALLEXT, 1, 0, 0, 0, 1, PU8, expected, EQ, AST, END
            ])],
        )
    };
    let after = f.chain.block(&head, &[call(2)]).unwrap();
    check_record(&after, f.c(1), &k, &slots(&[1]), 0);
    check_record(&after, f.c(2), &l, &slots(&[2]), 0);
    check_record(&after, f.c(4), &child, &[], 0);
    let false_read = f.chain.block(&head, &[call(1)]).err().unwrap();
    assert!(false_read.contains("ThrowAbort"), "{false_read}");
    reject(&f, &head, 5, &parent(CALLUSEVIEW), "not found");
}

#[test]
fn every_reserved_selector_has_at_most_one_direct_parent_provider() {
    use vmwire::rt::AbstCall;
    let f = Fixture::new();
    for kind in AbstCall::ALL {
        let sign = kind as u8;
        let provider =
            |libs: &[ContractAddress]| image(&[], libs, vec![hook(sign, bc![END])], vec![]);
        let editable = matches!(kind, AbstCall::Change | AbstCall::Append);
        let head = f.setup(
            &[
                bare(&[], &[]),
                provider(&[]),
                provider(&[]),
                provider(&[f.c(1)]),
            ],
            &[],
        );
        for (a, b) in [(2, 3), (3, 2), (2, 4), (4, 2)] {
            let parents = [f.c(a), f.c(b)];
            let cause = if editable {
                format!(
                    "inherit parent {} must be update-locked",
                    f.c(a).to_readable()
                )
            } else {
                format!("hook {sign} is declared by inherit parents at indexes 0 and 1")
            };
            reject(&f, &head, 5, &bare(&parents, &[]), &cause);
            let explicit = image(&parents, &[f.c(1)], vec![hook(sign, bc![END])], vec![]);
            reject(&f, &head, 5, &explicit, &cause);
        }
    }
}

#[test]
fn nonadjacent_collision_is_detected_even_at_the_parent_limit() {
    let f = Fixture::new();
    let mut records = vec![bare(&[], &[]); 12];
    records[0] = image(
        &[],
        &[],
        vec![hook(55, bc![END]), hook(68, bc![END])],
        vec![],
    );
    records[11] = image(
        &[],
        &[],
        vec![hook(50, bc![END]), hook(68, bc![END])],
        vec![],
    );
    let head = f.setup(&records, &[]);
    let parents: Vec<_> = (1..=12).map(|n| f.c(n)).collect();
    reject(
        &f,
        &head,
        13,
        &bare(&parents, &[]),
        "hook 68 is declared by inherit parents at indexes 0 and 11",
    );
}

#[test]
fn distinct_hooks_local_override_and_ordinary_function_order_are_independent() {
    let f = Fixture::new();
    let constructor = |v| hook(0, bc![P1, PU8, v, SPUT, END]);
    let function = |v| no_args(1, bc![PU8, v, RET]);
    let library = image(&[], &[], vec![constructor(9), hook(65, bc![END])], vec![]);
    let p = image(&[], &[f.c(1)], vec![constructor(1)], vec![function(7)]);
    let q = image(&[], &[], vec![hook(65, bc![END])], vec![function(8)]);
    let head = f.setup(&[library, p, q], &[]);
    for (a, b, v) in [(2, 3, 7), (3, 2, 8)] {
        for local in [false, true] {
            let hooks = if local { vec![constructor(2)] } else { vec![] };
            let child = image(&[f.c(a), f.c(b)], &[f.c(1)], hooks, vec![]);
            let call = f.tx(
                77,
                99,
                f.c(4),
                vec![main_raw(bc![
                    PNIL, CALLEXT, 1, 0, 0, 0, 1, PU8, v, EQ, AST, END
                ])],
            );
            let end = f
                .chain
                .block(&head, &[f.deployment(4, &child), call])
                .unwrap();
            check_record(
                &end,
                f.c(4),
                &child,
                &slots(&[if local { 2 } else { 1 }]),
                0,
            );
        }
    }
}

#[test]
fn edits_recheck_legacy_parent_conflicts_even_with_a_local_override() {
    let f = Fixture::new();
    let provider = image(&[], &[], vec![hook(65, bc![END])], vec![]);
    let child = image(
        &[f.c(1), f.c(2)],
        &[],
        vec![hook(2, bc![END]), hook(65, bc![END])],
        vec![],
    );
    let head = f.setup(&[provider.clone(), bare(&[], &[]), child.clone()], &[]);
    let edit = packet(1, vec![], vec![no_args(9, bc![P1, RET])]);
    let tx = f.tx(11, 99, f.c(3), vec![update(f.c(3), edit.clone())]);
    let valid = f.chain.block(&head, std::slice::from_ref(&tx)).unwrap();
    check_record(&valid, f.c(3), &edited(&child, &edit), &[], 0);
    // Only a pre-rule snapshot can contain this pair of direct providers.
    let legacy = seed_image(&head, f.c(2), &provider);
    let msg = f
        .chain
        .block(&legacy, std::slice::from_ref(&tx))
        .err()
        .unwrap();
    assert!(
        msg.contains("hook 65 is declared by inherit parents"),
        "{msg}"
    );
    assert!(indexed(&legacy, &tx).is_none());
    check_record(&legacy, f.c(3), &child, &[], 0);
}
