use super::*;

#[test]
fn placement_adapter_reads_per_instance_facts() {
    let hac_to = Action::TransferHacTo(TransferHacTo::new(
        AddrOrPtr::Addr(addr_of(&acc(2))),
        Amount::zhu(1),
    ));
    let env_h = Action::CallOnlyProbe(CallOnlyProbe {});
    assert_eq!(Action::kind(&hac_to), crate_kind_of(&hac_to));
    assert_eq!(Action::scope(&hac_to), base::ActScope::CALL);
    assert_eq!(Action::min_tx_type(&hac_to), 1);
    assert_eq!(Action::scope(&env_h), base::ActScope::CALL_ONLY);
    assert_eq!(Action::min_tx_type(&env_h), 3);
    assert_eq!(Action::kind(&env_h), 0x0701);
    // The trait objects the flow uses agree with the enum inherent facts.
    // Old transfer.rs: only the From/FromTo variants declare a signer; the
    // To variants are signed by the tx main address alone.
    let req = ActionConf::req_sign(&hac_to, &[]).unwrap();
    assert!(req.is_empty(), "TransferHacTo declares no extra signer");
    let from = Action::TransferHacFrom(TransferHacFrom::new(
        AddrOrPtr::Addr(addr_of(&acc(3))),
        Amount::zhu(1),
    ));
    assert_eq!(ActionConf::req_sign(&from, &[]).unwrap().len(), 1);
}

fn crate_kind_of(a: &Action) -> u16 {
    match a {
        Action::TransferHacTo(_) => protocol::transfer::TransferHacTo::KIND,
        Action::CallOnlyProbe(_) => CallOnlyProbe::KIND,
        _ => unreachable!("test helper"),
    }
}

#[test]
fn topology_rejects_all_guard_and_depth_overflow() {
    // All-guards: a tx of only payload carriers is a finding → the flow
    // gate turns the first finding into the tx error.
    let mut ctx = flow_ctx(&addr_of(&acc(1)), 0);
    let tx = build_tx(
        3,
        &addr_of(&acc(1)),
        Amount::zhu(1),
        0,
        vec![message(b"m"), blob(b"b")],
        &[&acc(1)],
    );
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert!(e.msg.contains("cannot be all GUARD"), "{}", e.msg);

    // Depth: AstSelect nested beyond ast_tree_depth_max is a finding.
    let leaf = AstSelect {
        exe_min: 1,
        exe_max: 1,
        actions: vec![message(b"x")],
    };
    let mut deep = leaf;
    for _ in 0..params().ast_tree_depth_max as usize {
        deep = AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![Action::AstSelect(deep)],
        };
    }
    let facts = protocol::level::topology_facts(3, &[Action::AstSelect(deep)], Some(0), 6, 200);
    assert!(
        facts.findings.iter().any(|f| f.contains("depth")),
        "{:?}",
        facts.findings
    );
}

/// TEX actions must form one contiguous segment; a second TEX action after
/// the segment closed is refused (old `execute_actions` law).
#[test]
fn tex_segment_must_be_contiguous() {
    let main = acc(1);
    let bundle = acc(7);
    let sign = {
        let cells = vec![TexCell::ZhuPay {
            haczhu: Fold64::from(1).unwrap(),
        }];
        let h = protocol::tex::tex_bundle_sign_stuff(&addr_of(&bundle), &cells);
        field::Sign::create_by(&bundle, &h)
    };
    let tex = |n: u64| {
        Action::TexCellExecute(TexCellExecute {
            addr: addr_of(&bundle),
            cells: ListW1::from(vec![TexCell::ZhuPay {
                haczhu: Fold64::from(n).unwrap(),
            }])
            .unwrap(),
            sign: sign.clone(),
        })
    };
    let mut ctx = flow_ctx(&addr_of(&main), 0);
    fund(&mut ctx, &addr_of(&bundle), 10);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(2),
        1,
        vec![tex(1), message(b"break"), tex(1)],
        &[&main],
    );
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    // The §4.4 topology facts fire first: a second TEX action cannot open
    // another segment. (The "settlement can only run once" loop law stays
    // for the fast-sync path, pinned in the exec.rs unit tests.)
    assert!(
        e.msg
            .contains("TEX cell actions must form one contiguous segment"),
        "{}",
        e.msg
    );
}

#[test]
fn required_signers_type3_deterministic_set() {
    let main = acc(1);
    let extra = acc(9);
    let m_addr = addr_of(&main);
    let e_addr = addr_of(&extra);

    let signers_action = || {
        Action::RequiredSigners(RequiredSigners::create_by(vec![AddrOrPtr::Addr(e_addr)]).unwrap())
    };
    // A terminal non-guard companion (RequiredSigners alone is all-GUARD).
    let companion = || {
        Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(m_addr), // self-pay: no balance effect
            Amount::zhu(1),
        ))
    };

    // The enum forwards extra_signers per instance (the §8.8 replacement).
    let probe = build_tx(
        3,
        &m_addr,
        Amount::zhu(1),
        0,
        vec![signers_action(), companion()],
        &[&main],
    );
    assert_eq!(
        probe
            .declared_extra_signers(&test_address_policy())
            .unwrap(),
        vec![e_addr],
        "declared extras resolve through the enum"
    );

    // c7's SEAM S1 is CLOSED by the merge: `intrinsic_req_sign` skips the
    // extras-declaring action per INSTANCE (the enum forwards
    // `extra_signers(&self, addrs)` per the amended trait, base 141c7b5), so
    // the action's own signers do NOT leak into R0 and the extras join E
    // (old codec/tx.rs:362 semantics). D = R0 union E = {main, extra}, sorted.
    let d = probe
        .deterministic_signers_vec(&test_address_policy())
        .unwrap();
    let mut expected = vec![m_addr, e_addr];
    expected.sort();
    assert_eq!(
        d, expected,
        "deterministic type-3 set (sorted, exact-match target) = intrinsic union extras"
    );
    // Full sign/verify of the exact set: prepare's verify_type3_signatures_exact
    // reads the same computation; the main-only type-3 path is proven e2e in
    // type3_flow_gas_roundtrip_with_tex_bundle.
}

#[test]
fn fast_sync_skips_prepare_but_keeps_signer_cap() {
    let main = acc(1);
    let to = acc(2);

    // The cap bounds the DECLARED signer set D (main + every action's
    // req_sign ∪ E) — not the signature list. A type-3 tx whose actions
    // declare more than max_type3_signers required signers fails precheck
    // even under fast sync (only the cap runs there).
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    ctx.env.mode = base::tx_view::ExecMode::Sync;
    ctx.sign = Some(field::Sign::default());
    let mut b =
        TxBuilder::<Action, PreludeNoAction>::standard(3, addr_of(&main), Amount::zhu(1)).unwrap();
    b.set_gas_max(99).unwrap();
    // main = acc(1); the loop starts at 2 so every declared signer is
    // distinct from main: main + 200 declared = 201 > 200. Only the From
    // transfers declare a signer (old transfer.rs), so use TransferHacFrom.
    for n in 2..=(params().max_type3_signers as u8 + 1) {
        b.push_action(Action::TransferHacFrom(TransferHacFrom::new(
            AddrOrPtr::Addr(addr_of(&acc(n))),
            Amount::zero(),
        )))
        .unwrap();
    }
    // main + 200 declared = 201 > 200.
    b.fill_sign_account(&main, &test_address_policy()).unwrap();
    let tx = match b.build() {
        base::types::Transaction::Standard(tx) => tx,
        _ => unreachable!(),
    };
    let mut session = ctx.session();
    let e = protocol::exec::execute_standard(&tx, &mut session).unwrap_err();
    assert!(
        e.msg.contains("signer count") && e.msg.contains("exceeds maximum"),
        "{}",
        e.msg
    );

    // Fast sync SKIPS the empty-actions prepare fact: a tx with actions ok.
    // (Contrast: under block mode the empty list faults in precheck.) The
    // plain funded transfer still lands under Sync.
    // A type-3 action settles gas to the meter, so the plain Sync tx also
    // carries a real budget.
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    ctx.env.mode = base::tx_view::ExecMode::Sync;
    ctx.sign = Some(field::Sign::default());
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(1),
        99,
        vec![Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(addr_of(&to)),
            Amount::zhu(7),
        ))],
        &[&main],
    );
    let mut session = ctx.session();
    protocol::exec::execute_standard(&tx, &mut session).unwrap();
    assert_eq!(balance(&mut ctx, &addr_of(&to)), Amount::zhu(7));
}

/// A standard transaction cannot execute twice under the ordinary rules.
#[test]
fn replay_rejected() {
    let main = acc(1);
    let receiver = acc(2);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(1),
        0,
        vec![Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(addr_of(&receiver)),
            Amount::zhu(1),
        ))],
        &[&main],
    );
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    ctx.sign = Some(field::Sign::default());
    run_flow(&tx, &mut ctx).unwrap();
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert!(e.msg.contains("already exists"), "{}", e.msg);
}

/// Full preparation respects the configured last height for type 1.
/// Trusted replay retains its preparation bypass.
#[test]
fn type1_deprecated_gate() {
    let main = acc(1);
    let to = acc(2);
    let tx = build_tx(
        1,
        &addr_of(&main),
        Amount::zhu(1),
        0,
        vec![Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(addr_of(&to)),
            Amount::zhu(3),
        ))],
        &[&main, &to],
    );

    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert_eq!(e.msg, "Type 1 transactions are disabled");
    assert_eq!(balance(&mut ctx, &addr_of(&to)), Amount::zero());

    let historical_ctx = |height| {
        let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
        ctx.params.put_replace(protocol::params::ProtocolParams {
            type1_deprecated_after_height: 33_033,
            ..params()
        });
        ctx.env.height = height;
        ctx
    };

    let mut ctx = historical_ctx(33_033);
    run_flow(&tx, &mut ctx).unwrap();
    assert_eq!(balance(&mut ctx, &addr_of(&to)), Amount::zhu(3));

    let mut ctx = historical_ctx(33_034);
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    assert_eq!(
        e.msg,
        "Type 1 transactions have been deprecated after height 33,033"
    );

    let mut ctx = historical_ctx(33_034);
    ctx.env.mode = base::tx_view::ExecMode::Sync;
    run_flow(&tx, &mut ctx).unwrap();
    assert_eq!(balance(&mut ctx, &addr_of(&to)), Amount::zhu(3));
}

/// A non-type-3 transaction carrying an AST container is rejected in
/// prepare (old exec/tx.rs:297-302); fast sync skips the check with the
/// rest of prepare.
#[test]
fn non_type3_with_ast_container_rejected() {
    let main = acc(1);
    let tx = build_tx(
        2,
        &addr_of(&main),
        Amount::zhu(1),
        0,
        vec![Action::AstSelect(AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![Action::TransferHacTo(TransferHacTo::new(
                AddrOrPtr::Addr(addr_of(&acc(2))),
                Amount::zero(),
            ))],
        })],
        &[&main],
    );
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    ctx.env.tx.ty = 2;
    ctx.sign = Some(field::Sign::default());
    let e = run_flow(&tx, &mut ctx).unwrap_err();
    // Two gates refuse the shape; either firing rejects the tx: the 4.4
    // walk's per-node min-tx-type check (AstSelect requires type 3) fires
    // first, prepare's AST-container fact is the second net.
    assert!(
        e.msg.contains("requires tx type >= 3")
            || e.msg.contains("cannot include AST control-flow actions"),
        "{}",
        e.msg
    );
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap()
}
