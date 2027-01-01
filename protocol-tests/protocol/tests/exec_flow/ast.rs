use super::*;

#[test]
fn negative_persisted_hac_cannot_select_a_fallback() {
    let (main, other, to) = (addr_of(&acc(1)), addr_of(&acc(2)), addr_of(&acc(3)));
    let mut ctx = flow_ctx(&main, 1_000);
    ctx.gas = GasMeter::new(100_000);
    ctx.sign = Some(field::Sign::default());
    let corrupt = field::Balance::hac(Amount::from("-1:240").unwrap());
    ctx.layer()
        .set(&base::corestate::balance_key(&other), corrupt.encode());
    let floor = Action::BalanceFloor(protocol::guard::BalanceFloor::new(
        AddrOrPtr::Addr(other),
        Amount::zhu(1),
        field::Satoshi::from(0),
        field::DiamondNumber::default(),
    ));
    let debit =
        Action::TransferHacFrom(TransferHacFrom::new(AddrOrPtr::Addr(other), Amount::zhu(1)));
    for candidate in [floor, debit] {
        let fallback =
            Action::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), Amount::zhu(1)));
        let select = Action::AstSelect(AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![candidate, fallback],
        });
        let err = base::action_runtime::top(&mut ctx.session(), &select, &[]).unwrap_err();
        assert!(
            err.is_fatal() && err.is(sys::codes::STATE_DECODE_FAILED),
            "{err:?}"
        );
        assert_eq!(balance(&mut ctx, &to), Amount::zero());
    }
}

#[test]
fn ast_select_enum_min_max_revert_and_propagate() {
    let main = acc(1);
    let to = acc(2);
    let payer = acc(3);

    // Children: a funded transfer (succeeds), a reverting floor (skipped),
    // an invalid pointer (hard error → propagates).
    let ok_child = || {
        Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(addr_of(&to)),
            Amount::zhu(1),
        ))
    };
    let revert_child = || {
        Action::BalanceFloor(protocol::guard::BalanceFloor::new(
            AddrOrPtr::Addr(addr_of(&main)),
            Amount::zhu(u64::MAX / 2), // unreachable floor → revert
            field::Satoshi::from(0),
            field::DiamondNumber::default(),
        ))
    };
    // E-T3: an unfunded transfer is a REVERT under the mainnet legs (old
    // hac_sub reverts), so Select swallows it — the hard-error propagation
    // probe uses a pointer that cannot resolve (NOT_FOUND fault).
    let hard_child = || {
        Action::TransferHacFrom(TransferHacFrom::new(
            AddrOrPtr::from_ptr(9), // out of range: hard error at resolve
            Amount::zhu(5),
        ))
    };
    let revert_transfer_child = || {
        Action::TransferHacFrom(TransferHacFrom::new(
            AddrOrPtr::Addr(addr_of(&payer)), // never funded
            Amount::zhu(5),
        ))
    };

    let mut ctx = flow_ctx(&addr_of(&main), 1_000);
    // The container path charges snapshot gas directly: a started meter.
    ctx.gas = GasMeter::new(10_000);
    ctx.sign = Some(field::Sign::default());
    {
        let mut session = ctx.session();

        // exe_min ≤ exe_max ≤ num: revert skipped, ok counted, ret of the
        // last success (empty for a transfer).
        let sel = AstSelect {
            exe_min: 1,
            exe_max: 2,
            actions: vec![revert_child(), ok_child(), revert_child()],
        };
        let out = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap();
        assert_eq!(out.gas, 0, "container gas is 0 — the caller settles");
        assert!(out.ret.is_empty());

        // exe_max caps the successes: a third success never runs.
        let sel = AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![ok_child(), ok_child()],
        };
        let _ = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap();

        // exe_min shortfall reverts the container. Run it INSIDE a chunk
        // (its parent container would open one): the successful child's
        // transfer rolls back with the container.
        let sel = AstSelect {
            exe_min: 2,
            exe_max: 2,
            actions: vec![ok_child(), revert_child()],
        };
        let e = session
            .run_ast(|s| base::action_runtime::top(s, &Action::AstSelect(sel), &[]))
            .unwrap_err();
        assert!(
            e.is_revert() && e.msg.contains("must succeed at least 2"),
            "{}",
            e.msg
        );

        // A hard (non-revert) error propagates and fails everything.
        let sel = AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![hard_child()],
        };
        let e = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap_err();
        assert!(!e.is_revert(), "pointer resolve failure is a hard error");

        // An unfunded transfer REVERTS (mainnet legs), so Select skips it
        // (old §8.5 revert-skip law): exe_min 0 is trivially met and the
        // container succeeds having executed nothing.
        let sel = AstSelect {
            exe_min: 0,
            exe_max: 1,
            actions: vec![revert_transfer_child()],
        };
        let out = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap();
        assert_eq!(out.gas, 0, "container gas stays 0");

        // Select validation faults: min > max, max > num.
        let sel = AstSelect {
            exe_min: 2,
            exe_max: 1,
            actions: vec![ok_child()],
        };
        let e = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap_err();
        assert!(!e.is_revert());
        assert_eq!(e.msg, "action ast select max cannot be less than min");
        let sel = AstSelect {
            exe_min: 1,
            exe_max: 2,
            actions: vec![ok_child()],
        };
        let e = base::action_runtime::top(&mut session, &Action::AstSelect(sel), &[]).unwrap_err();
        assert!(!e.is_revert());
        assert_eq!(e.msg, "action ast select max cannot exceed list num");
    }
    // The two committed transfers landed; the shortfall container's child
    // rolled back with its chunk.
    assert_eq!(balance(&mut ctx, &addr_of(&to)), Amount::zhu(2));
}

/// Decode-depth law through the REAL enum (spec 4.3): 64 nested AstSelects
/// decode; 65 are invalid_format. (The topology depth cap — 6 — is the
/// precheck bound and is covered by topology_rejects_all_guard_and_depth_overflow.)
#[test]
fn ast_decode_depth_64_65_through_real_enum() {
    let leaf = || AstSelect {
        exe_min: 0,
        exe_max: 0,
        actions: Vec::new(),
    };
    let nest = |inner: AstSelect| AstSelect {
        exe_min: 0,
        exe_max: 1,
        actions: vec![Action::AstSelect(inner)],
    };
    // 64 selects: the outermost sits at depth 0, the innermost at 63.
    let mut ok = leaf();
    for _ in 0..63 {
        ok = nest(ok);
    }
    let bytes = field::Encode::encode(&Action::AstSelect(ok.clone()));
    let (back, used) = Action::decode(
        &bytes,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )
    .unwrap();
    assert_eq!(used, bytes.len(), "exact consumption");
    assert!(matches!(back, Action::AstSelect(_)));

    // One more level: entering the 65th container is invalid_format.
    let too_deep = nest(ok);
    let bytes = field::Encode::encode(&Action::AstSelect(too_deep));
    let e = Action::decode(
        &bytes,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )
    .unwrap_err();
    assert!(e.is(sys::codes::INVALID_FORMAT), "{:?}", e);
}

// Pin the standalone select/branch rules against the same implementation
// that the generated containers call. A probe exposes return bytes and faults.
#[action_derive::action(kind = 0xf901, tx_min = 3, scope = AST)]
pub struct Child {
    pub outcome: Uint1,
}

impl base::ActionDispatch for Child {
    type TxExt = ();
    fn dispatch(&self, _: &mut base::ExecSession<'_, ()>) -> sys::Ret<base::ActOut> {
        match self.outcome.uint() {
            1 => Err(sys::Error::revert("child revert")),
            3 => Err(sys::errc(sys::codes::LEDGER_RULE, "hard failure")),
            n => Ok(base::ActOut {
                ret: vec![n],
                ..base::ActOut::none()
            }),
        }
    }
}
fn plan() -> [Child; 5] {
    [0u8, 1, 2, 3, 4].map(|n| Child::new(n.into()))
}

#[test]
fn validate_ast_select_rules() {
    let mut ctx = TestContext::new(
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap(),
    );
    ctx.env.tx.ty = 3;
    let mut session = ctx.session();
    let actions = plan();
    for (min, max, limit, message) in [
        (4, 3, 200, "action ast select max cannot be less than min"),
        (1, 6, 200, "action ast select max cannot exceed list num"),
        (1, 5, 4, "action ast select num cannot exceed 4"),
    ] {
        let e =
            base::action_runtime::select(&mut session, &actions, min, max, limit, 1).unwrap_err();
        assert!(!e.is_revert());
        assert_eq!(e.msg, message);
    }
}

#[test]
fn run_ast_select_semantics() {
    let mut ctx = TestContext::new(
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap(),
    );
    ctx.env.tx.ty = 3;
    let mut session = ctx.session();
    let actions = plan();
    let out = base::action_runtime::select(&mut session, &actions[..3], 1, 3, 200, 1).unwrap();
    assert_eq!(out.ret, vec![2]);
    let e = base::action_runtime::select(&mut session, &actions[..3], 3, 3, 200, 1).unwrap_err();
    assert!(e.is_revert());
    assert_eq!(
        e.msg,
        "action ast select must succeed at least 3 but only 2"
    );
    let before = session.gas().used();
    let e = base::action_runtime::select(&mut session, &actions, 1, 4, 200, 1).unwrap_err();
    assert!(!e.is_revert());
    assert_eq!(e.msg, "hard failure");
    assert_eq!(session.gas().used() - before, 4);
}

#[test]
fn run_ast_if_branch_selection() {
    let mut ctx = TestContext::new(
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap(),
    );
    ctx.env.tx.ty = 3;
    let mut session = ctx.session();
    let children = plan();
    for (condition, expected) in [(1, 4), (0, 2)] {
        let out = base::action_runtime::branch(
            &mut session,
            &children[condition],
            &children[2],
            &children[4],
            1,
        )
        .unwrap();
        assert_eq!(out.ret, vec![expected]);
    }
}

#[test]
fn hacd_batch_order_cannot_change_select_or_if_fallback() {
    use base::corestate::{
        diamond_key, diamond_owned_push_one, hacd_add, CoreState, DIAMOND_STATUS_NORMAL,
    };
    use field::{DiamondNameListMax200 as Batch, DiamondNumber, DiamondSto};
    use protocol::transfer::TransferHacdTo;
    let (main, to, other, fallback) = (
        addr_of(&acc(1)),
        addr_of(&acc(2)),
        addr_of(&acc(3)),
        addr_of(&acc(4)),
    );
    let list = Batch::from_readable("WTYUIA,WTYUIH,HYXYHY,MEKBSZ,VMEKBS,WWWWWW").unwrap();
    let names = list.as_list();
    let select = |actions| AstSelect {
        exe_min: 1,
        exe_max: 1,
        actions,
    };
    let send = |n| {
        Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(fallback),
            Amount::zhu(n),
        ))
    };
    // 0 owned, 1 wrong owner, 2 absent, 3 unknown status, 4 undecodable, 5 wrong owner.
    for (items, soft) in [
        ([0, 1, 5], true),
        ([0, 1, 2], false),
        ([0, 1, 3], false),
        ([0, 2, 3], false),
        ([0, 1, 4], false),
        ([0, 2, 4], false),
    ] {
        for [a, b, c] in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let batch = Batch::from([a, b, c].iter().map(|&i| names[items[i]]).collect()).unwrap();
            let pay = Action::TransferHacdTo(TransferHacdTo::new(AddrOrPtr::Addr(to), batch));
            for action in [
                Action::AstSelect(select(vec![pay.clone(), send(1)])),
                Action::AstIf(AstIf::new(
                    select(vec![pay]),
                    select(vec![send(2)]),
                    select(vec![send(1)]),
                )),
            ] {
                let mut ctx = flow_ctx(&main, 1_000);
                ctx.env.flags.0 = params().diamond_form_flag;
                ctx.sign = Some(field::Sign::default());
                ctx.gas = GasMeter::new(100_000);
                for (i, owner) in [(0, main), (1, other), (3, other), (5, other)] {
                    let status = if i == 3 {
                        Uint1::from(2)
                    } else {
                        DIAMOND_STATUS_NORMAL
                    };
                    CoreState::wrap(ctx.layer()).diamond_set(
                        &names[i],
                        &DiamondSto {
                            status,
                            address: owner,
                            ..Default::default()
                        },
                    );
                }
                ctx.layer().set(&diamond_key(&names[4]), vec![1]);
                hacd_add(ctx.layer(), &main, &DiamondNumber::from(1)).unwrap();
                diamond_owned_push_one(ctx.layer(), &main, &names[0]).unwrap();
                let result = base::action_runtime::top(&mut ctx.session(), &action, &[]);
                if soft {
                    result.unwrap();
                    assert_eq!(balance(&mut ctx, &fallback), Amount::zhu(1));
                } else {
                    let e = result.unwrap_err();
                    assert!(e.is_fault(), "{e:?}");
                    if items[2] == 2 {
                        assert!(e.is(sys::codes::NOT_FOUND), "{e:?}");
                    } else if items[2] == 3 {
                        assert!(e.msg.contains("unknown status 2"), "{e:?}");
                    } else {
                        assert_eq!(e.code, sys::errc(sys::codes::STATE_DECODE_FAILED, "").code);
                    }
                    assert_eq!(balance(&mut ctx, &fallback), Amount::zero());
                }
                assert_eq!(
                    CoreState::wrap(ctx.layer())
                        .diamond(&names[0])
                        .unwrap()
                        .unwrap()
                        .address,
                    main
                );
            }
        }
    }
}

#[test]
fn empty_chain_allow_and_unissued_asset_cannot_select_a_fallback() {
    use field::{AssetAmt, ChainIDList};
    use protocol::{guard::ChainAllow, transfer::TransferAssetTo};
    let (main, to) = (addr_of(&acc(1)), addr_of(&acc(2)));
    let empty = Action::ChainAllow(ChainAllow::new(ChainIDList::default()));
    assert!(empty.chain_id_guard(0).unwrap().unwrap_err().is_fault());
    let other = Action::ChainAllow(ChainAllow::new(
        ChainIDList::from(vec![123u32.into()]).unwrap(),
    ));
    assert!(other.chain_id_guard(0).unwrap().unwrap_err().is_fault());
    assert!(
        protocol::facts::check_chain_authorization(std::slice::from_ref(&other), 0)
            .unwrap_err()
            .is_fault()
    );
    let asset = AssetAmt {
        serial: Fold64::from(123).unwrap(),
        amount: Fold64::from(1).unwrap(),
    };
    for (candidate, hard) in [
        (empty, true),
        (other, false),
        (
            Action::TransferAssetTo(TransferAssetTo::new(AddrOrPtr::Addr(to), asset)),
            true,
        ),
    ] {
        let mut ctx = flow_ctx(&main, 1_000);
        ctx.gas = GasMeter::new(100_000);
        ctx.sign = Some(field::Sign::default());
        let fallback =
            Action::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), Amount::zhu(1)));
        let select = Action::AstSelect(AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![candidate, fallback],
        });
        let result = base::action_runtime::top(&mut ctx.session(), &select, &[]);
        if hard {
            assert!(result.unwrap_err().is_fault());
            assert_eq!(balance(&mut ctx, &to), Amount::zero());
        } else {
            result.unwrap();
            assert_eq!(balance(&mut ctx, &to), Amount::zhu(1));
        }
    }
}
