#[cfg(test)]
use crate::vm::contract::ContractUserFuncList;

#[cfg(test)]
use vmwire::contract::ContractUpdate;

#[cfg(test)]
mod txbuild_tests {
    use super::*;
    use base::{ActionConf, types::TxProtocol};

    fn names() -> Names {
        let mut n = Names::with_caller(&crate::test_address_policy()).unwrap();
        n.add_account("alice", b"alice-pass".to_vec(), 1).unwrap();
        n.add_account("bob", b"bob-pass".to_vec(), 2).unwrap();
        let mut bytes = [1u8; Address::SIZE];
        bytes[3] = 1;
        n.set_contract("Pool", Address::from(bytes), 3).unwrap();
        n
    }

    #[test]
    fn addrlist_order_is_by_contracts_signers() {
        let n = names();
        let (addrs, libs) = call_addrlist(&n, "alice", &["bob".into()], &["Pool".into()])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(addrs.len(), 3);
        assert_eq!(addrs[0], n.addr_of("alice").unwrap());
        assert_eq!(addrs[1], n.addr_of("Pool").unwrap());
        assert_eq!(addrs[2], n.addr_of("bob").unwrap());
        // Lib table mirrors the addrlist.
        assert_eq!(libs.len(), 3);
        assert_eq!(libs[0].name, "__main__");
        assert_eq!(libs[1].name, "Pool");
        assert_eq!(libs[1].addr, Some(addrs[1]));
        // Dedup: signer already present does not repeat.
        let (addrs2, _) = call_addrlist(&n, "alice", &["alice".into()], &["Pool".into()])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(addrs2.len(), 2);
    }

    #[test]
    fn call_tx_signs_and_verifies() {
        let n = names();
        let codes = vec![0x00]; // minimal payload; execution is not run here
        let (addrs, _) = call_addrlist(&n, "alice", &["bob".into()], &["Pool".into()]).unwrap();
        let tx = build_call_tx(
            &n,
            "alice",
            &["bob".into()],
            17,
            &Amount::mei(1),
            &[b"Hello".to_vec()],
            &[],
            &[],
            &[],
            &[],
            codes,
            addrs,
            1000,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        tx.verify_signature(&crate::test_address_policy()).unwrap();
        assert_eq!(tx.addrs().len(), 3);
        assert_eq!(tx.actions().len(), 3); // RequiredSigners + Message + main call
    }

    /// attached transfers are real top actions, keep their declaration
    /// order, and sit on the declared side of the main call.
    #[test]
    fn call_tx_orders_attached_transfers_around_the_main_call() {
        let n = names();
        let alice = n.addr_of("alice").unwrap();
        let bob = n.addr_of("bob").unwrap();
        let before = vec![
            TransferSpec::Hac {
                to: alice,
                amount: Amount::mei(2),
            },
            TransferSpec::Sat {
                to: bob,
                satoshi: 7,
            },
        ];
        let after = vec![TransferSpec::Asset {
            to: bob,
            serial: 36,
            atoms: 5,
        }];
        let (addrs, _) = call_addrlist(&n, "alice", &[], &["Pool".into()]).unwrap();
        let tx = build_call_tx(
            &n,
            "alice",
            &[],
            17,
            &Amount::mei(1),
            &[],
            &[],
            &[],
            &before,
            &after,
            vec![0x00],
            addrs,
            1000,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        tx.verify_signature(&crate::test_address_policy()).unwrap();
        let kinds: Vec<u16> = tx.actions().iter().map(|a| a.kind()).collect();
        assert_eq!(
            kinds,
            vec![
                TransferHacTo::KIND,
                TransferSatTo::KIND,
                ContractMainCall::KIND,
                TransferAssetTo::KIND
            ],
            "declaration order, transfers on the declared side of the main call"
        );
    }

    /// a transfer action is exactly the production wire shape its
    /// `.to` address carries (absolute address, no addrlist dependency).
    #[test]
    fn attached_transfer_actions_carry_the_destination_address() {
        let n = names();
        let bob = n.addr_of("bob").unwrap();
        let spec = TransferSpec::Sat {
            to: bob,
            satoshi: 9,
        };
        let act = spec.to_action().unwrap();
        assert_eq!(act.kind(), TransferSatTo::KIND);
        assert_eq!(spec.to(), &bob);
        let err = TransferSpec::Asset {
            to: bob,
            serial: 1,
            atoms: u64::MAX,
        }
        .to_action();
        assert!(err.is_err(), "Fold64 overflow must be refused");
    }

    /// one update transaction = exactly one top action (scope
    /// `TOP_ONLY_CAN_WITH_GUARD` forbids combining with transfers).
    #[test]
    fn update_tx_carries_a_single_top_action_and_signs() {
        let n = names();
        let target = n.addr_of("Pool").unwrap();
        let mut edit = ContractEdit::default();
        edit.new_revision = field::Uint2::from(1u16);
        let mut cb = [1u8; Address::SIZE];
        cb[3] = 3;
        edit.library_add = crate::vm::contract::ContractAddrListW1::from(vec![
            crate::vm::ContractAddress::from_addr(Address::from(cb), &crate::test_address_policy())
                .unwrap(),
        ])
        .unwrap();
        let tx = build_update_tx(
            &n,
            "alice",
            17,
            &Amount::mei(1),
            Amount::mei(2),
            target,
            edit,
            1000,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        tx.verify_signature(&crate::test_address_policy()).unwrap();
        assert_eq!(tx.actions().len(), 1);
        assert_eq!(tx.actions()[0].kind(), ContractUpdate::KIND);
    }

    #[test]
    fn deploy_tx_signs_and_verifies() {
        use crate::vm::contract::Contract;
        let n = names();
        let sto = Contract::new().into_sto();
        let tx = build_deploy_tx(
            &n,
            "alice",
            17,
            &Amount::mei(1),
            Amount::mei(1),
            1,
            vec![0x01],
            sto,
            1000,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        tx.verify_signature(&crate::test_address_policy()).unwrap();
    }

    #[test]
    fn duplicate_names_rejected() {
        let mut n = Names::with_caller(&crate::test_address_policy()).unwrap();
        n.add_account("dup", b"a".to_vec(), 1).unwrap();
        let err = n.add_account("dup", b"b".to_vec(), 2).unwrap_err();
        assert!(err.contains("duplicate name"), "{err}");
        let err = n.set_contract("dup", Address::default(), 3).unwrap_err();
        assert!(err.contains("collides"), "{err}");
    }

    /// passless world anchors resolve everywhere
    /// but can never sign (decision 5 = signing-time fault, no compile-time check).
    #[test]
    fn passless_anchor_resolves_but_cannot_sign() {
        let mut n = Names::with_caller(&crate::test_address_policy()).unwrap();
        let mut bytes = [0u8; Address::SIZE]; // account-version anchor
        bytes[9] = 5;
        let anchor = Address::from(bytes);
        n.add_passless("vault", anchor, 4).unwrap();
        assert_eq!(n.addr_of("vault"), Some(anchor));
        let err = match n.account("vault") {
            Ok(_) => panic!("passless anchor must not yield a signing account"),
            Err(e) => e,
        };
        assert!(
            err.contains("fixed world-layer anchor") && err.contains("cannot sign"),
            "{err}"
        );
        // namespace collisions across all three tables
        let err = n.add_account("vault", b"p".to_vec(), 5).unwrap_err();
        assert!(err.contains("duplicate name"), "{err}");
        let err = n.set_contract("vault", anchor, 6).unwrap_err();
        assert!(err.contains("collides"), "{err}");
    }

    /// declaration-layer same-name override —
    /// clear every table, rebind per the declared form.
    #[test]
    fn declaration_overrides_world_binding_in_place() {
        let mut n = Names::with_caller(&crate::test_address_policy()).unwrap();
        let mut cbytes = [1u8; Address::SIZE]; // contract-version anchor
        cbytes[1] = 7;
        let canchor = Address::from(cbytes);
        n.set_contract("whub", canchor, 1).unwrap(); // world contract anchor
        n.add_passless("wacct", Address::default(), 2).unwrap();
        // section redeclares both names with its own forms
        n.override_account("wacct", b"declared-pass".to_vec(), 3)
            .unwrap();
        n.override_contract("whub", Address::from([1u8; Address::SIZE]), 4)
            .unwrap();
        assert!(n.accounts.contains_key("wacct") && n.passless.is_empty());
        assert_eq!(
            n.contracts.get("whub").copied(),
            Some(Address::from([1u8; Address::SIZE]))
        );
        assert_eq!(
            n.addr_of("wacct"),
            Some(Address::from(*n.accounts["wacct"].address()))
        );
    }
}

/// the update payload is a **delta derived from two real
/// compiled contract objects** — the exact classification the on-chain
/// executor performs (structural replacement vs purely additive append).
///
/// These tests compile the checked-in fixtures through the same path
/// `test.deploy` uses, so the diff is exercised on wire objects, not stubs.
#[cfg(test)]
mod wp10_payload_tests {
    use super::*;
    use crate::testrt_front::{BackfillScope, DeployCounters, compile_deploy_source};
    use std::path::PathBuf;

    /// Temporary loading face after fixture inlining: contract sources come
    /// from `crate::testdata` constants (formerly tests/wp10_fixtures; the
    /// directory moved to the corpus repo), written to disk under (pid,seq)
    /// with **a brand-new directory per call**. Parallel-race law (same as
    /// r1_draft_entry): when test threads share a (pid,name) path, another
    /// thread's `read_to_string` can land inside `fs::write`'s `O_TRUNC`
    /// window — compiling a "successful but truncated" contract (userfuncs
    /// missing), which is exactly why the wp10 family intermittently went red
    /// under default parallelism; the unique directory gives concurrent
    /// write/read zero sharing, and fixed contents need no idempotency.
    fn fixture(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let src = match name {
            "UpdCounter" => crate::testdata::UPDATE_COUNTER,
            "UpdCounterAppend" => crate::testdata::UPDATE_APPEND,
            _ => crate::testdata::UPDATE_CHANGE,
        };
        let dir = std::env::temp_dir().join(format!(
            "fitshc-txbuild-{}-{}-{name}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{name}.fitsh"));
        std::fs::write(&p, src).unwrap();
        p
    }

    fn names() -> Names {
        let mut n = Names::with_caller(&crate::test_address_policy()).unwrap();
        n.add_account("alice", b"wp10-alice-pass".to_vec(), 1)
            .unwrap();
        n
    }

    fn compile(n: &Names, name: &str) -> ContractSto {
        let by = n.addr_of("alice").unwrap();
        let mut counters = DeployCounters::default();
        let empty_bound = std::collections::BTreeSet::new();
        let empty_rt = std::collections::BTreeMap::new();
        let empty_cli = std::collections::BTreeMap::new();
        let empty_world = std::collections::HashMap::new();
        let scope = BackfillScope {
            prelude_bound: &empty_bound,
            names: n,
            runtime_deploys: &empty_rt,
            addr_cli: &empty_cli,
            world_forms: &empty_world,
        };
        compile_deploy_source(
            &fixture(name),
            &by,
            &mut counters,
            &scope,
            false,
            None,
            false,
            false,
            crate::vm::lang::syntax::GuardLevel::L2,
            Vec::new(),
            Vec::new(),
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("compile {name}: {e}"))
    }

    #[test]
    fn identical_sources_yield_no_payload() {
        let n = names();
        let original = compile(&n, "UpdCounter");
        let err = build_update_payload(&original, &original, 1).unwrap_err();
        assert!(err.contains("no differences"), "{err}");
    }

    #[test]
    fn replaced_functions_form_the_structural_edit() {
        let n = names();
        let original = compile(&n, "UpdCounter");
        let updated = compile(&n, "UpdCounterChange");
        let edit = build_update_payload(&original, &updated, 1).unwrap();
        assert_eq!(edit.new_revision.uint(), 1);
        assert!(edit.library_add.as_list().is_empty());
        assert!(edit.library_replace_at.as_list().is_empty());
        assert!(edit.inherit_add.as_list().is_empty());
        assert!(
            edit.abstcalls.as_list().is_empty(),
            "the hooks are unchanged: {:?}",
            edit.abstcalls.as_list().len()
        );
        // `add` + `version` were replaced; every other function is byte-identical
        // and therefore omitted (a replacement marks the edit structural).
        let signs: Vec<[u8; 4]> = edit
            .userfuncs
            .as_list()
            .iter()
            .map(|f| f.sign.into_array())
            .collect();
        assert_eq!(signs.len(), 2, "expected add + version only");
        for f in updated.userfuncs.as_list() {
            let changed = !original
                .userfuncs
                .as_list()
                .iter()
                .any(|o| o.sign == f.sign && o == f);
            assert_eq!(
                signs.contains(&f.sign.into_array()),
                changed,
                "the edit must carry exactly the differing functions"
            );
        }
    }

    #[test]
    fn an_appended_function_is_the_only_edit_entry() {
        let n = names();
        let original = compile(&n, "UpdCounter");
        let updated = compile(&n, "UpdCounterAppend");
        let edit = build_update_payload(&original, &updated, 1).unwrap();
        let new_signs: Vec<[u8; 4]> = updated
            .userfuncs
            .as_list()
            .iter()
            .filter(|f| {
                !original
                    .userfuncs
                    .as_list()
                    .iter()
                    .any(|o| o.sign == f.sign)
            })
            .map(|f| f.sign.into_array())
            .collect();
        assert_eq!(
            new_signs.len(),
            1,
            "the fixture appends exactly one function"
        );
        assert_eq!(edit.userfuncs.as_list().len(), 1);
        assert_eq!(
            edit.userfuncs.as_list()[0].sign.into_array(),
            new_signs[0],
            "the payload must be the appended function alone"
        );
        assert!(edit.abstcalls.as_list().is_empty());
        assert!(edit.library_add.as_list().is_empty());
    }

    #[test]
    fn inherit_or_removal_differences_are_refused() {
        let n = names();
        let original = compile(&n, "UpdCounter");
        let updated = compile(&n, "UpdCounterAppend");
        // Removing a user function has no wire form.
        let mut shrunk = updated.clone();
        let first = shrunk.userfuncs.as_list()[0].clone();
        let kept: Vec<_> = shrunk
            .userfuncs
            .as_list()
            .iter()
            .filter(|f| f.sign != first.sign)
            .cloned()
            .collect();
        shrunk.userfuncs = ContractUserFuncList::from(kept).unwrap();
        let err = build_update_payload(&original, &shrunk, 1).unwrap_err();
        assert!(err.contains("cannot remove"), "{err}");
        // Inherit is fixed after deployment.
        let mut inherited = updated.clone();
        let mut ib = [1u8; Address::SIZE];
        ib[3] = 7;
        inherited.inherit = crate::vm::contract::ContractAddrListW1::from(vec![
            crate::vm::ContractAddress::from_addr(Address::from(ib), &crate::test_address_policy())
                .unwrap(),
        ])
        .unwrap();
        let err = build_update_payload(&original, &inherited, 1).unwrap_err();
        assert!(err.contains("inherit cannot be changed"), "{err}");
    }

    /// FLAKE REGRESSION PIN (the wp10 parallel-flake fix): `fixture()` must
    /// hand every caller its own file. The old (pid,name)-shared path let one
    /// thread's `fs::write` `O_TRUNC` window fall into another thread's
    /// `read_to_string`, compiling a truncated source into a "successful" but
    /// function-less contract — the flake's exact shape (txbuild.rs:1143
    /// `index out of bounds: len 0` and friends). Concurrent writers + readers
    /// here must never observe anything but the full constant bytes.
    #[test]
    fn fixture_publication_is_race_free_under_concurrency() {
        let src = crate::testdata::UPDATE_COUNTER;
        let (tx, rx) = std::sync::mpsc::channel::<PathBuf>();
        std::thread::scope(|s| {
            for _ in 0..4 {
                let tx = tx.clone();
                s.spawn(move || {
                    for _ in 0..25 {
                        let p = fixture("UpdCounter");
                        let got = std::fs::read_to_string(&p).unwrap();
                        assert_eq!(
                            got, src,
                            "a concurrent fixture publication truncated the read"
                        );
                        tx.send(p).unwrap();
                    }
                });
            }
        });
        drop(tx);
        // every publication lives in its own directory: no two paths repeat
        let mut dirs: Vec<PathBuf> = rx
            .iter()
            .map(|p| p.parent().unwrap().to_path_buf())
            .collect();
        dirs.sort();
        dirs.dedup();
        assert_eq!(
            dirs.len(),
            100,
            "each fixture() call must get a fresh directory"
        );
    }
}
