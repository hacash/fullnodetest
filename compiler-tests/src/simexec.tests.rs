/// T7 : multi-block advance — net-merge the per-block
/// write sets (first `before` / last `after` per key, emitted in sorted key
/// order) so the records equal the retired whole-window disk diff: a
/// 10-block advance renders ONE hac line summing the rewards, not ten
/// intermediate ones (the lock bytes are unchanged).
#[cfg(test)]
pub(crate) fn net_changes_of(receipts: &[SimReceipt]) -> Vec<ChangeRecord> {
    let mut net: NetMap = BTreeMap::new();
    for r in receipts {
        for w in &r.writes {
            net.entry(w.key.clone())
                .and_modify(|e| e.1 = w.value.clone())
                .or_insert((w.before.clone(), w.value.clone()));
        }
    }
    emit_net_changes(net)
}

#[cfg(test)]
mod simexec_tests {
    use super::*;
    use field::Hash;

    #[test]
    fn revert_classification() {
        use hvm::diag::{ExitKind, ExitObservation};
        let mut obs = ExitObservation {
            kind: ExitKind::Fault,
            code: 0,
            host: None,
            trap: None,
            returned: None,
            gas: None,
            chain: vec![],
        };
        assert!(!is_exec_revert(&obs));
        obs.kind = ExitKind::Revert;
        assert!(is_exec_revert(&obs));
        obs.kind = ExitKind::Abort;
        assert!(!is_exec_revert(&obs));
    }

    /// W1 probe: prelude k stamps + root-first after fork reset align to
    /// `DEFAULT_BASE_TIMESTAMP` absolute sequence.
    #[test]
    fn w1_timestamp_sequence_prelude_then_root_fork_reset() {
        use crate::plan::DEFAULT_BASE_TIMESTAMP;
        let mut exec =
            SimExec::from_state_json(None, &Default::default(), &crate::test_address_policy())
                .unwrap();
        // from_state_json seeds DEFAULT_BASE_TIMESTAMP.
        assert_eq!(exec.chain.next_timestamp(), DEFAULT_BASE_TIMESTAMP);
        let t0 = exec.alloc_timestamp();
        let t1 = exec.alloc_timestamp();
        assert_eq!(
            [t0, t1],
            [DEFAULT_BASE_TIMESTAMP, DEFAULT_BASE_TIMESTAMP + 1]
        );
        // Root fork resets to the pinned base (same absolute start as today).
        let mut fork = exec.fork();
        fork.set_next_timestamp(DEFAULT_BASE_TIMESTAMP);
        let root_first = fork.alloc_timestamp();
        assert_eq!(root_first, DEFAULT_BASE_TIMESTAMP);
    }

    #[test]
    fn normalize_strips_the_throw_carrier() {
        let raw = "[revert] ThrowAbort(652): VM return failed: 42u64";
        assert_eq!(normalize_error_text(raw), "VM return failed: 42u64");
        // The require carrier keeps working.
        assert_eq!(
            normalize_error_text("[revert] UserAbort(651): require failed: 401u16"),
            "require failed: 401u16"
        );
    }

    /// O3 (spec B4): `convert_receipt` carries `SimReceipt.exit_obs` through
    /// to the `Receipt` — failed transactions only; a success drops the
    /// record even when the SimReceipt somehow carries one (double guard).
    #[test]
    fn convert_receipt_carries_exit_obs_on_failures_only() {
        let obs = || crate::vm::diag::ExitObservation {
            host: None,
            kind: crate::vm::diag::ExitKind::Fault,
            code: 651,
            trap: Some(crate::vm::diag::TrapObservation {
                kind: crate::vm::diag::TrapKind::Require,
                code: 651,
                value: Some(Value::U16(404)),
                depth: 0,
                contract: None,
                code_id: [9u8; 32],
                pc: 12,
            }),
            returned: None,
            gas: None,
            chain: Vec::new(),
        };
        let sim = |success: bool, obs: Option<crate::vm::diag::ExitObservation>| SimReceipt {
            failure: None,
            tx_id: Hash::default(),
            height: 1,
            timestamp: 0,
            success,
            error: (!success).then(|| "require failed: 404u16".to_string()),
            logs: Vec::new(),
            writes: Vec::new(),
            gas_buckets: Default::default(),
            successful_call_gas: Default::default(),
            exit_obs: obs,
        };
        // Failed + observed → carried.
        let r = convert_receipt(
            &sim(false, Some(obs())),
            Vec::new(),
            false,
            &crate::test_address_policy(),
        );
        assert!(!r.ok);
        assert_eq!(r.error.as_deref(), Some("require failed: 404u16"));
        let carried = r.exit_obs.expect("failed receipt must carry the record");
        assert_eq!(carried.code, 651);
        assert_eq!(
            carried.trap.as_ref().and_then(|t| t.value.clone()),
            Some(Value::U16(404))
        );
        // Failed but unobserved (precheck / Off level) → None.
        let r = convert_receipt(
            &sim(false, None),
            Vec::new(),
            false,
            &crate::test_address_policy(),
        );
        assert!(r.exit_obs.is_none());
        // Success drops the record (adoption: success never carries).
        let r = convert_receipt(
            &sim(true, Some(obs())),
            Vec::new(),
            false,
            &crate::test_address_policy(),
        );
        assert!(r.ok);
        assert!(
            r.exit_obs.is_none(),
            "a successful receipt drops the record"
        );
    }

    #[test]
    fn edition_changes_are_recorded() {
        use crate::vm::contract::ContractEdition;
        use field::Encode as _;
        let addr = Address::from({
            let mut b = [0u8; Address::SIZE];
            b[0] = 1u8;
            b
        });
        let mut key = vec![0xca];
        key.extend_from_slice(addr.as_bytes());
        let ed = |rev: u16| {
            ContractEdition {
                revision: field::Uint2::from(rev),
                raw_size: field::Uint4::from(1568u32),
                hash: Hash::default(),
            }
            .encode()
        };
        let before = vec![(key.clone(), ed(0))];
        let after = vec![(key.clone(), ed(3))];
        let changes = diff_changes(&before, &after);
        match changes.as_slice() {
            [ChangeRecord::Edition { contract, from, to }] => {
                assert_eq!(*contract, addr);
                assert_eq!((*from, *to), (0, 3));
            }
            other => panic!("expected one edition change, got {other:?}"),
        }
        // Same revision → no line.
        let same = diff_changes(&before, &vec![(key, ed(0))]);
        assert!(same.is_empty(), "{same:?}");
    }

    #[test]
    fn value_text_forms() {
        assert_eq!(value_text(&Value::U64(7)), "7");
        assert_eq!(value_text(&Value::Nil), "nil");
    }

    #[test]
    fn hacd_changes_carry_real_names() {
        use field::Encode as _;
        let addr = Address::from([7u8; Address::SIZE]);
        let owned = |names: &[&str]| {
            field::DiamondOwnedForm {
                names: field::BytesW4::from(
                    names
                        .iter()
                        .map(|n| n.as_bytes().to_vec())
                        .collect::<Vec<Vec<u8>>>()
                        .concat(),
                )
                .unwrap_or_default(),
            }
            .encode()
        };
        let mut key = vec![0x10];
        key.extend_from_slice(addr.as_bytes());
        let before = vec![(key.clone(), owned(&["WTYUIA"]))];
        let after = vec![(key.clone(), owned(&["WTYUIA", "MEKBSZ"]))];
        let changes = diff_changes(&before, &after);
        match changes.as_slice() {
            [ChangeRecord::Hacd { who, from, to }] => {
                assert_eq!(*who, addr);
                assert_eq!(from, &["WTYUIA".to_string()]);
                assert_eq!(to, &["WTYUIA".to_string(), "MEKBSZ".to_string()]);
            }
            other => panic!("expected one hacd change, got {other:?}"),
        }
        // Balance-count changes alone no longer emit placeholder lines.
        let mut bal = field::Balance::default();
        bal.hacash = Amount::mei(1);
        let mut bkey = vec![0x0b];
        bkey.extend_from_slice(addr.as_bytes());
        let before = vec![(bkey.clone(), bal.encode())];
        bal.diamond = field::DiamondNumberAuto::from_diamond(&field::Uint3::from(3u32));
        let after = vec![(bkey.clone(), bal.encode())];
        let changes = diff_changes(&before, &after);
        assert!(
            changes
                .iter()
                .all(|c| !matches!(c, ChangeRecord::Hacd { .. })),
            "no hacd line from the count alone: {changes:?}"
        );
    }

    #[test]
    fn balance_change_diffing() {
        // Build two disk snapshots differing in one balance key.
        let addr = Address::from([0u8; Address::SIZE]);
        let mut bal = field::Balance::default();
        bal.hacash = Amount::mei(5);
        let mut key = vec![0x0b];
        key.extend_from_slice(addr.as_bytes());
        let before = vec![(key.clone(), field::Encode::encode(&bal))];
        bal.hacash = Amount::mei(4);
        let after = vec![(key, field::Encode::encode(&bal))];
        let changes = diff_changes(&before, &after);
        assert_eq!(changes.len(), 1);
        match &changes[0] {
            ChangeRecord::Hac { who, from, to } => {
                assert_eq!(*who, addr);
                assert_eq!(from.to_mei_u64().unwrap(), 5);
                assert_eq!(to.to_mei_u64().unwrap(), 4);
            }
            other => panic!("expected hac change, got {other:?}"),
        }
    }

    // ---------------------------------------- F2.1 /  (test.set_asset)

    fn holder(seed: u8) -> Address {
        let mut bytes = [0u8; Address::SIZE];
        bytes[0] = 0;
        bytes[1] = seed;
        Address::from(bytes)
    }

    fn empty_exec() -> SimExec {
        SimExec::from_state_json(
            None,
            &std::collections::HashMap::new(),
            &crate::test_address_policy(),
        )
        .unwrap()
    }

    /// F2.1 through the ExecChain hook: a second `set_asset` on one address
    /// must keep the first serial (the cpmm double-reserve prelude law).
    #[test]
    fn set_asset_upserts_per_serial_through_exec_chain() {
        let mut ex = empty_exec();
        let who = holder(0x31);
        ex.set_asset(&who, 11, &Amount::from("10:248").unwrap())
            .unwrap();
        ex.set_asset(&who, 12, &Amount::from("20:248").unwrap())
            .unwrap();
        let bal = ex.chain.balance(&who).unwrap().unwrap_or_default();
        let atoms = |serial: u64| {
            bal.asset(field::Fold64::from(serial).unwrap())
                .map(|a| a.amount.uint())
        };
        assert_eq!(atoms(11), Some(1_000_000_000), "serial 11 must survive");
        assert_eq!(atoms(12), Some(2_000_000_000));
    }

    /// an undecodable HVM log entry survives as a record
    /// carrying the raw hex (with a stderr warning) instead of vanishing
    /// silently.
    #[test]
    fn undecodable_vm_log_keeps_raw_hex() {
        let entry = base::tx_view::LogEntry {
            topic: LOG_TOPIC.to_string(),
            data: vec![0xde, 0xad],
        };
        let records = decode_logs(&[entry], false, &crate::test_address_policy());
        assert_eq!(records.len(), 1, "the undecodable entry must not vanish");
        assert_eq!(records[0].parts, vec!["undecodable", "0xdead"]);
    }

    /// a sub-zhu amount and an over-u64 amount must fail the setting
    /// with a readable error and write nothing (the old code silently wrote
    /// 0 atoms for both).
    #[test]
    fn set_asset_amount_failures_propagate() {
        let mut ex = empty_exec();
        let who = holder(0x32);

        // 1:239 = 0.1 zhu — sub-zhu precision (the old code silently wrote
        // the truncated 0 atoms).
        let err = ex
            .set_asset(&who, 11, &Amount::from("1:239").unwrap())
            .unwrap_err();
        assert!(
            err.contains("precision below unit"),
            "sub-zhu amount must be refused, got: {err}"
        );

        // 2^64 zhu-scale atoms overflow the u64 storage width.
        let wide = Amount::from("18446744073709551616:244").unwrap();
        let err = ex.set_asset(&who, 12, &wide).unwrap_err();
        assert!(
            err.contains("overflow zhu u64"),
            "over-wide amount must be refused, got: {err}"
        );

        // Nothing may have been written by the failed settings.
        let bal = ex.chain.balance(&who).unwrap().unwrap_or_default();
        assert!(
            bal.assets.0.is_empty(),
            "failed settings must not write, got {bal:?}"
        );

        // Integral amounts still land.
        ex.set_asset(&who, 11, &Amount::from("1:248").unwrap())
            .unwrap();
        let bal = ex.chain.balance(&who).unwrap().unwrap_or_default();
        assert_eq!(
            bal.asset(field::Fold64::from(11).unwrap())
                .map(|a| a.amount.uint()),
            Some(100_000_000)
        );
    }

    // ------------------------ T7 : writes-path equivalence

    /// `ChangeRecord` carries no `PartialEq` (runner.rs is outside this
    /// task's files), so equivalence compares canonical rendered forms.
    fn change_sig(cs: &[ChangeRecord]) -> Vec<String> {
        cs.iter()
            .map(|c| match c {
                ChangeRecord::Hac { who, from, to } => format!(
                    "hac {} {} -> {}",
                    who.to_readable(),
                    crate::runner::render_amount(from),
                    crate::runner::render_amount(to)
                ),
                ChangeRecord::Sat { who, from, to } => {
                    format!("sat {} {} -> {}", who.to_readable(), from, to)
                }
                ChangeRecord::Asset {
                    who,
                    serial,
                    from,
                    to,
                } => format!(
                    "asset {} {} {} -> {}",
                    who.to_readable(),
                    serial,
                    crate::runner::render_amount(from),
                    crate::runner::render_amount(to)
                ),
                ChangeRecord::Hacd { who, from, to } => {
                    format!("hacd {} {:?} -> {:?}", who.to_readable(), from, to)
                }
                ChangeRecord::Edition { contract, from, to } => {
                    format!("edition {} {} -> {}", contract.to_readable(), from, to)
                }
                ChangeRecord::Storage {
                    contract,
                    key,
                    from,
                    to,
                } => format!(
                    "storage {} {} {} -> {}",
                    contract.to_readable(),
                    crate::runner::render_key(key),
                    crate::runner::render_value(from),
                    crate::runner::render_value(to)
                ),
            })
            .collect()
    }

    /// The storage contract of `testkit-tests/tests/simchain_core.rs` (proven to
    /// compile and to SNEW key 0x01 with 1000 rent periods).
    fn t7_contract() -> String {
        r#"
pragma fitsh 1.0.0
contract SimStore {
    function load_u64(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil { return 0 }
        return v
    }
    function save_u64(key: bytes, val: u64) {
        var st = storage_stat(key)
        if st is nil {
            storage_new(key, val, 1000)
        } else {
            storage_edit(key, val)
        }
    }
    function external entry(n: u64) -> u64 {
        var old = self.load_u64(0x01)
        self.save_u64(0x01, old + n)
        return old
    }
}
"#
        .to_string()
    }

    fn t7_sto() -> crate::vm::contract::ContractSto {
        let (contract, _, _) =
            crate::vm::fitshc::compiler::compile(&t7_contract(), &crate::test_address_policy())
                .expect("sim contract compiles");
        contract.into_sto()
    }

    fn t7_deploy(
        chain: &mut SimChain,
        names: &crate::txbuild::Names,
    ) -> (crate::vm::ContractAddress, SimReceipt) {
        let sto = t7_sto();
        let main = names.addr_of("alice").unwrap();
        let nonce = 1;
        let caddr = ContractAddress::calculate(
            &main,
            &field::Uint4::from(nonce),
            &crate::test_address_policy(),
        )
        .unwrap();
        let fee = Amount::from("1:244").unwrap();
        let cost = crate::plan::estimate_deploy_cost(
            &sto,
            &fee,
            nonce,
            &[],
            &crate::test_address_policy(),
        );
        let tx =
            crate::txbuild::build_deploy_tx(names, "alice", 99, &fee, cost, nonce, vec![], sto, 0)
                .unwrap();
        let receipt = chain.execute_standard(tx);
        assert!(receipt.success, "{:?}", receipt.error);
        (caddr, receipt)
    }

    fn t7_call_tx(
        names: &crate::txbuild::Names,
        caddr: crate::vm::ContractAddress,
        n: u64,
        fail: bool,
    ) -> crate::txbuild::StdTransaction {
        use crate::vm::Bytecode;
        let fname = if fail { "no_such_fn" } else { "entry" };
        let mut nodes = Vec::new();
        crate::testrt::argv_abi::value_ir_nodes(&Value::U64(n), &mut nodes).unwrap();
        let mut codes = crate::testrt::argv_abi::codegen_nodes(&nodes).unwrap();
        codes.extend_from_slice(&[Bytecode::CALLEXT as u8, 1]);
        codes.extend_from_slice(&crate::vm::calc_func_sign(fname));
        codes.extend_from_slice(&[Bytecode::PNIL as u8, Bytecode::RET as u8]);
        let main = names.addr_of("alice").unwrap();
        crate::txbuild::build_call_tx(
            names,
            "alice",
            &[],
            99,
            &Amount::from("1:244").unwrap(),
            &[],
            &[],
            &[],
            &[],
            &[],
            codes,
            vec![main, caddr.to_addr()],
            0,
        )
        .unwrap()
    }

    /// acceptance: over the same batch of transactions (deploy, call,
    /// reverted call, 3-block advance) the writes path produces EXACTLY the
    /// ChangeRecords the retired full-disk diff produced — per transaction
    /// and net over the advance window.
    #[test]
    fn writes_path_matches_disk_diff() {
        let mut chain = SimChain::new(profile(&crate::test_address_policy())).unwrap();
        let mut alice = crate::txbuild::Names::new(crate::test_address_policy());
        alice
            .add_account("alice", b"t7-alice-pass".to_vec(), 0)
            .unwrap();
        // Fund the deployer (protocol cost + fee + gas need real balance).
        let alice_addr = alice.addr_of("alice").unwrap();
        chain
            .set_balance_hac(&alice_addr, Amount::mei(1_000_000))
            .unwrap();

        // Deploy: fees move balances, the contract edition and its KV land.
        let before = chain.disk_entries();
        let (caddr, deploy_receipt) = t7_deploy(&mut chain, &alice);
        let after = chain.disk_entries();
        assert_eq!(
            change_sig(&changes_from_writes(&deploy_receipt.writes)),
            change_sig(&diff_changes(&before, &after)),
            "deploy tx: writes path must equal the disk diff"
        );
        // BTP-the same receipt's write set in reverse arrival order
        // renders the identical lock lines.
        let mut deploy_rev = deploy_receipt.writes.clone();
        deploy_rev.reverse();
        assert_eq!(
            change_sig(&changes_from_writes(&deploy_rev)),
            change_sig(&changes_from_writes(&deploy_receipt.writes)),
            "deploy tx: write arrival order must not change the records"
        );

        // Successful call: storage write + fee flows.
        let before = chain.disk_entries();
        let ok = chain.execute_standard(t7_call_tx(&alice, caddr, 7, false));
        assert!(ok.success, "{:?}", ok.error);
        let after = chain.disk_entries();
        assert_eq!(
            change_sig(&changes_from_writes(&ok.writes)),
            change_sig(&diff_changes(&before, &after)),
            "call tx: writes path must equal the disk diff"
        );
        assert!(
            ok.writes.iter().any(|w| w.key.first() == Some(&0xcd)),
            "the fixture must include a contract-KV write"
        );

        // Reverted call: writes discarded on both paths (empty change set).
        let before = chain.disk_entries();
        let bad = chain.execute_standard(t7_call_tx(&alice, caddr, 7, true));
        assert!(!bad.success, "the nonexistent-function call must revert");
        let after = chain.disk_entries();
        assert_eq!(before, after, "a reverted tx settles nothing");
        assert!(bad.writes.is_empty());
        assert!(changes_from_writes(&bad.writes).is_empty());

        // Multi-block advance (blocks paid to the funded deployer — the
        // default author is the burn address, whose balance write is an
        // equal-value write and rightly produces nothing): the NET of the
        // per-block write sets (first before / last after per key) equals
        // the whole-window disk diff — ONE hac reward line, not three.
        let before = chain.disk_entries();
        let receipts = chain.advance(3, Some(alice_addr)).unwrap();
        let after = chain.disk_entries();
        assert_eq!(receipts.len(), 3);
        let net = net_changes_of(&receipts);
        assert_eq!(
            change_sig(&net),
            change_sig(&diff_changes(&before, &after)),
            "advance: net writes path must equal the whole-window disk diff"
        );
        let hac_lines = net
            .iter()
            .filter(|c| matches!(c, ChangeRecord::Hac { .. }))
            .count();
        assert_eq!(
            hac_lines, 1,
            "the 3-block reward must net to ONE hac line: {net:?}"
        );
        // NOTE: block CHRONOLOGY is semantic (first `before` / last
        // `after` define the window), so only the arrival order WITHIN one
        // settled write set is free — see `changes_from_writes_is_order_
        // independent`.
    }

    /// BTP- (literally: "same ChangeRecord"): the write set's ARRIVAL
    /// order is an implementation detail. The same batch handed over in any
    /// order renders the same records, in `diff_changes` order — present keys
    /// by key (byte order), deletions last by key. This is the regression the
    /// corpus saw as two `hacd`/`hac` lines swapping when replaced the
    /// full-disk diff with the receipt's write set.
    #[test]
    fn changes_from_writes_is_order_independent() {
        use field::Encode as _;
        let addr_a = Address::from([7u8; Address::SIZE]);
        let addr_b = Address::from([8u8; Address::SIZE]);
        let bal_key = |addr: &Address| {
            let mut k = vec![0x0b];
            k.extend_from_slice(addr.as_bytes());
            k
        };
        let bal = |mei: u64| {
            let mut b = field::Balance::default();
            b.hacash = Amount::mei(mei);
            b.encode()
        };
        let (ka, kb) = (bal_key(&addr_a), bal_key(&addr_b));
        let mut kv_del = vec![0xcd, 0x00];
        kv_del.extend_from_slice(addr_a.as_bytes());
        kv_del.push(0x09);

        // b (0x0b..08) sorts after a (0x0b..07); the fixture lists them in
        // the OPPOSITE order on purpose.
        let writes = vec![
            SimWrite {
                key: kb.clone(),
                before: Some(bal(5)),
                value: Some(bal(6)),
            },
            SimWrite {
                key: kv_del.clone(),
                before: Some(b"gone".to_vec()),
                value: None,
            },
            SimWrite {
                key: ka.clone(),
                before: Some(bal(9)),
                value: Some(bal(8)),
            },
        ];
        // The equivalent whole-disk snapshot pair (sorted, the disk_entries
        // law): the write set must render EXACTLY the retired diff — same
        // records, same order.
        let mut before = vec![
            (ka.clone(), bal(9)),
            (kb.clone(), bal(5)),
            (kv_del.clone(), b"gone".to_vec()),
        ];
        let mut after = vec![(ka.clone(), bal(8)), (kb.clone(), bal(6))];
        before.sort();
        after.sort();
        let want = diff_changes(&before, &after);
        assert!(
            matches!(
                want.as_slice(),
                [
                    ChangeRecord::Hac { .. },
                    ChangeRecord::Hac { .. },
                    ChangeRecord::Storage { .. }
                ]
            ),
            "this fixture must produce two hac lines (key order) then the deletion: {want:?}"
        );
        assert_eq!(
            change_sig(&changes_from_writes(&writes)),
            change_sig(&want),
            "the writes path must equal the full-disk diff, order included"
        );
        // Every arrival order renders the identical sequence.
        let mut rev = writes.clone();
        rev.reverse();
        let mut rot = writes.clone();
        rot.rotate_left(1);
        let sorted = {
            let mut s = writes.clone();
            s.sort_by(|x, y| x.key.cmp(&y.key));
            s
        };
        for variant in [&rev, &rot, &sorted] {
            assert_eq!(
                change_sig(&changes_from_writes(variant)),
                change_sig(&want),
                "arrival order must not change the records"
            );
        }
    }

    /// The synthetic corner of the same law: equal-value writes produce no
    /// line, deletions render on both paths, ignored namespaces (0x0a)
    /// behave identically.
    #[test]
    fn writes_path_matches_disk_diff_synthetic() {
        use field::Encode as _;
        let addr = Address::from([4u8; Address::SIZE]);
        let mut bal = field::Balance::default();
        bal.hacash = Amount::mei(5);
        let mut bal_key = vec![0x0b];
        bal_key.extend_from_slice(addr.as_bytes());
        let enc5 = bal.encode();
        bal.hacash = Amount::mei(4);
        let enc4 = bal.encode();

        let mut sto_a = vec![0xcd, 0x00];
        sto_a.extend_from_slice(addr.as_bytes());
        sto_a.push(0x01);
        let mut sto_b = vec![0xcd, 0x00];
        sto_b.extend_from_slice(addr.as_bytes());
        sto_b.push(0x02);
        let mut tx_exist = vec![0x0a];
        tx_exist.extend_from_slice(&[9u8; 32]);

        // before disk: bal=5, sto_a=same, sto_b=old
        let before = vec![
            (bal_key.clone(), enc5.clone()),
            (sto_a.clone(), b"same".to_vec()),
            (sto_b.clone(), b"old".to_vec()),
        ];
        // after disk: bal=4, sto_a=same (REWRITTEN SAME BYTES), sto_b deleted,
        // a new KV, the tx-exist namespace entry.
        let after = vec![
            (bal_key.clone(), enc4.clone()),
            (sto_a.clone(), b"same".to_vec()),
            (tx_exist.clone(), b"x".to_vec()),
            (sto_b.clone(), b"new".to_vec()),
        ];
        // Snapshots are sorted (disk_entries law); the fixture lists keys
        // unordered, so sort explicitly.
        let mut before = before;
        let mut after = after;
        before.sort();
        after.sort();

        let mut writes = vec![
            SimWrite {
                key: bal_key.clone(),
                before: Some(enc5.clone()),
                value: Some(enc4.clone()),
            },
            SimWrite {
                key: sto_a.clone(),
                before: Some(b"same".to_vec()),
                value: Some(b"same".to_vec()),
            },
            SimWrite {
                key: tx_exist.clone(),
                before: None,
                value: Some(b"x".to_vec()),
            },
            SimWrite {
                key: sto_b.clone(),
                before: Some(b"old".to_vec()),
                value: Some(b"new".to_vec()),
            },
        ];
        // The chain guarantees a key-sorted write set (collect_writes); the
        // synthetic fixture honors the same invariant.
        writes.sort_by(|a, b| a.key.cmp(&b.key));
        assert_eq!(
            change_sig(&changes_from_writes(&writes)),
            change_sig(&diff_changes(&before, &after)),
            "synthetic batch: both paths agree"
        );
        // And the deletion corner alone: removing a KV renders on both.
        let del_writes = vec![SimWrite {
            key: sto_b.clone(),
            before: Some(b"old".to_vec()),
            value: None,
        }];
        let del_before = vec![(sto_b.clone(), b"old".to_vec())];
        let del_after: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        assert_eq!(
            change_sig(&changes_from_writes(&del_writes)),
            change_sig(&diff_changes(&del_before, &del_after))
        );
        assert!(matches!(
            changes_from_writes(&del_writes).as_slice(),
            [ChangeRecord::Storage { .. }]
        ));
    }
}

#[cfg(test)]
mod w1_sequence_tests {
    use super::*;

    /// W1 sibling of the probe in `simexec_tests`: within ONE root fork the
    /// counter keeps climbing (prelude stamps flow into the root's txs with
    /// no repeat), and every fresh fork resets to the pinned base (roots
    /// stay independent of the prelude's stamp count).
    #[test]
    fn w1_sequence_continues_within_a_fork_and_resets_per_fork() {
        use crate::plan::DEFAULT_BASE_TIMESTAMP;
        let exec =
            SimExec::from_state_json(None, &Default::default(), &crate::test_address_policy())
                .unwrap();
        let mut fork = exec.fork();
        fork.set_next_timestamp(DEFAULT_BASE_TIMESTAMP);
        let stamps: Vec<u64> = (0..4).map(|_| fork.alloc_timestamp()).collect();
        assert_eq!(
            stamps,
            vec![
                DEFAULT_BASE_TIMESTAMP,
                DEFAULT_BASE_TIMESTAMP + 1,
                DEFAULT_BASE_TIMESTAMP + 2,
                DEFAULT_BASE_TIMESTAMP + 3,
            ],
            "allocs within one fork climb with no repeat"
        );
        // A fresh fork (the next root) re-anchors at the base regardless of
        // how many stamps the previous root consumed.
        let mut fork2 = exec.fork();
        fork2.set_next_timestamp(DEFAULT_BASE_TIMESTAMP);
        assert_eq!(
            fork2.alloc_timestamp(),
            DEFAULT_BASE_TIMESTAMP,
            "each root fork restarts the sequence at the pinned base"
        );
    }
}
