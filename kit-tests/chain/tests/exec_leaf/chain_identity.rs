use crate::*;

// --- the second chain never affects other identities ------------------------

#[test]
fn store_identity_allows_parameter_changes() {
    let storage = leaf::TestStorage::new();
    engine::Engine::open(LeafEngineConfig::new(), Arc::clone(&storage))
        .expect("first open installs genesis");

    let identity = engine::genesis::read_identity(storage.as_ref())
        .unwrap()
        .unwrap();
    let raw = storage
        .read_meta(engine::genesis::META_ENGINE_IDENTITY)
        .unwrap()
        .unwrap();
    assert_eq!(raw.len(), 36);
    assert_eq!(&raw[..4], &identity.0.to_be_bytes());
    assert_eq!(&raw[4..], identity.1.as_ref());
    // Reopen the same chain without resetting its durable state.
    let config = LeafEngineConfig::new();
    let outcome = engine::genesis::init_genesis(&config, storage.as_ref()).expect("ready");
    assert!(matches!(outcome, engine::genesis::GenesisOutcome::Ready));
    engine::Engine::open(config, Arc::clone(&storage)).expect("reopen ok");

    let mut config = LeafEngineConfig::new();
    config.mint.max_block_txs += 1;
    engine::Engine::open(config, storage.clone()).expect("open after parameter change");
    assert_eq!(
        engine::genesis::read_identity(storage.as_ref()).unwrap(),
        Some(identity)
    );
    let mut foreign = LeafEngineConfig::new();
    foreign.chain_id = identity.0 + 1;
    assert!(matches!(
        engine::Engine::open(foreign, storage),
        Err(e) if e.is(codes::IDENTITY_MISMATCH)
    ));
}

#[test]
fn signed_transfer_with_chain_allow_is_bound_to_its_authorized_chain() {
    use base::types::{TxBuilder, TxRef, TX_TYPE_2};
    use field::{AddrOrPtr, ChainIDList, Uint4};
    use protocol::guard::ChainAllow;
    use protocol::prelude::DefaultPreludeTx;
    use protocol::transfer::TransferHacTo;

    let (local, _, genesis) = setup();
    let mut other = LeafEngineConfig::new();
    other.chain_id += 1;
    let foreign = engine::Engine::open(other, leaf::TestStorage::new()).unwrap();
    let mut builder =
        TxBuilder::<leaf::Action, DefaultPreludeTx>::standard(TX_TYPE_2, alice(), Amount::zhu(1))
            .unwrap();
    let ids = ChainIDList::from(vec![Uint4::from(local.identity().0)]).unwrap();
    builder
        .push_action(leaf::Action::ChainAllow(ChainAllow::new(ids)))
        .unwrap();
    builder
        .push_action(leaf::Action::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(bob()),
            Amount::zhu(1),
        )))
        .unwrap();
    builder.set_timestamp(10).unwrap();
    builder
        .fill_sign_account(
            &leaf_account(1),
            &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        )
        .unwrap();
    let tx = TxRef::from_transaction(
        builder.build(),
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap();
    let block = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![tx]);
    let outcome = local
        .execute_block(local.durable_snapshot(), &block, &local.cap_strict())
        .unwrap();
    assert_eq!(
        balance_at(&outcome.snapshot, &bob()).unwrap(),
        Amount::zhu(5_000_001)
    );

    let same_bytes = foreign.decode_block(block.bytes()).unwrap();
    let Err(err) = foreign.execute_block(
        foreign.durable_snapshot(),
        &same_bytes,
        &foreign.cap_strict(),
    ) else {
        panic!("a chain outside ChainAllow accepted the transfer");
    };
    assert!(
        err.msg.contains("transaction must belong to chains"),
        "{err}"
    );
    assert_eq!(
        balance_at(&foreign.durable_snapshot(), &bob()).unwrap(),
        Amount::zhu(5_000_000)
    );
}

fn chain_allow(ids: &[u32]) -> leaf::Action {
    use field::{ChainIDList, Uint4};
    use protocol::guard::ChainAllow;

    let ids = ChainIDList::from(ids.iter().copied().map(Uint4::from).collect()).unwrap();
    leaf::Action::ChainAllow(ChainAllow::new(ids))
}

fn hac_transfer(zhu: u64) -> leaf::Action {
    leaf::Action::TransferHacTo(protocol::transfer::TransferHacTo::new(
        field::AddrOrPtr::Addr(bob()),
        Amount::zhu(zhu),
    ))
}

fn signed_chain_id_tx(
    ty: u8,
    actions: Vec<leaf::Action>,
) -> base::types::TxRef<leaf::Action, protocol::prelude::DefaultPreludeTx> {
    use base::types::{TxBuilder, TxRef, TX_TYPE_3};

    let mut builder = TxBuilder::standard(ty, alice(), Amount::zhu(10)).unwrap();
    if ty == TX_TYPE_3 {
        builder.set_gas_max(10).unwrap();
    }
    for action in actions {
        builder.push_action(action).unwrap();
    }
    builder.set_timestamp(10).unwrap();
    builder
        .fill_sign_account(
            &leaf_account(1),
            &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        )
        .unwrap();
    TxRef::from_transaction(
        builder.build(),
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap()
}

#[test]
fn chain_id_requirement_applies_to_precheck_strict_and_fast_sync() {
    use base::types::TX_TYPE_2;

    let local = leaf::LEAF_CHAIN_ID;
    let foreign = local + 1;
    let genesis = genesis_ref().unwrap().hash();
    for require_chain_id in [false, true] {
        let mut kit = LeafEngineConfig::new();
        kit.require_chain_id = require_chain_id;
        let engine = engine::Engine::open(kit, leaf::TestStorage::new()).unwrap();
        let parent = engine.durable_snapshot();
        let prelude_only = build_block(genesis, 1, 10, prelude(miner(), 10), vec![]);
        engine.precheck_tx(&prelude_only.block().txs[0], 1).unwrap();
        engine
            .execute_block(Arc::clone(&parent), &prelude_only, &engine.cap_strict())
            .unwrap();

        for (label, mut actions, authorizes) in [
            ("absent", vec![], !require_chain_id),
            ("local", vec![chain_allow(&[local])], true),
            ("multi-chain", vec![chain_allow(&[foreign, local])], true),
            ("duplicate id", vec![chain_allow(&[local, local])], true),
            (
                "repeated guard",
                vec![chain_allow(&[local]), chain_allow(&[foreign, local])],
                true,
            ),
            ("foreign", vec![chain_allow(&[foreign])], false),
            ("empty", vec![chain_allow(&[])], false),
            (
                "conflicting guards",
                vec![chain_allow(&[local]), chain_allow(&[foreign])],
                false,
            ),
        ] {
            actions.push(hac_transfer(1));
            let tx = signed_chain_id_tx(TX_TYPE_2, actions);
            let decoded = engine.decode_tx(tx.bytes()).unwrap();
            assert_eq!(
                engine.precheck_tx(&decoded, 1).is_ok(),
                !require_chain_id || authorizes,
                "{label}, required={require_chain_id}",
            );
            let block = build_block(genesis, 1, 10, prelude(miner(), 10), vec![decoded]);
            let cap = engine
                .cap_trusted(TrustCred::LinearSource(
                    TrustedLinearSource::covering(local, genesis, 1, Arc::new([block.hash()]))
                        .unwrap(),
                ))
                .unwrap();

            for cap in [&engine.cap_strict(), &cap] {
                let outcome = engine.execute_block(Arc::clone(&parent), &block, cap);
                assert_eq!(
                    outcome.is_ok(),
                    authorizes,
                    "{label}, required={require_chain_id}: {:?}",
                    outcome.as_ref().err(),
                );
                if let Ok(outcome) = outcome {
                    assert_eq!(
                        balance_at(&outcome.snapshot, &bob()).unwrap(),
                        Amount::zhu(5_000_001),
                    );
                }
                assert_eq!(
                    balance_at(&engine.durable_snapshot(), &bob()).unwrap(),
                    Amount::zhu(5_000_000),
                );
            }
        }
    }
}

#[test]
fn nested_chain_allow_selects_the_ast_branch_on_each_chain() {
    use base::types::TX_TYPE_3;

    let local = leaf::LEAF_CHAIN_ID;
    let foreign = local + 1;
    let genesis = genesis_ref().unwrap().hash();
    let if_action = leaf::Action::AstIf(leaf::AstIf::new(
        leaf::AstSelect::new(1, 1, vec![chain_allow(&[local])]).unwrap(),
        leaf::AstSelect::new(1, 1, vec![hac_transfer(2)]).unwrap(),
        leaf::AstSelect::new(1, 1, vec![hac_transfer(3)]).unwrap(),
    ));
    let nested_only = signed_chain_id_tx(TX_TYPE_3, vec![if_action.clone()]);
    let authorized = signed_chain_id_tx(TX_TYPE_3, vec![chain_allow(&[local, foreign]), if_action]);

    for (chain_id, delta) in [(local, 2), (foreign, 3)] {
        for require_chain_id in [false, true] {
            let mut kit = LeafEngineConfig::new();
            kit.chain_id = chain_id;
            kit.require_chain_id = require_chain_id;
            let engine = engine::Engine::open(kit, leaf::TestStorage::new()).unwrap();
            for (has_outer_guard, tx) in [(false, &nested_only), (true, &authorized)] {
                let expected = !require_chain_id || has_outer_guard;
                let decoded = engine.decode_tx(tx.bytes()).unwrap();
                assert_eq!(engine.precheck_tx(&decoded, 1).is_ok(), expected);
                let block = build_block(genesis, 1, 10, prelude(miner(), 10), vec![decoded]);
                let cap = engine
                    .cap_trusted(TrustCred::LinearSource(
                        TrustedLinearSource::covering(
                            chain_id,
                            genesis,
                            1,
                            Arc::new([block.hash()]),
                        )
                        .unwrap(),
                    ))
                    .unwrap();
                for cap in [&engine.cap_strict(), &cap] {
                    let outcome = engine.execute_block(engine.durable_snapshot(), &block, cap);
                    if expected {
                        assert_eq!(
                            balance_at(&outcome.unwrap().snapshot, &bob()).unwrap(),
                            Amount::zhu(5_000_000 + delta),
                        );
                    } else {
                        let Err(err) = outcome else {
                            panic!("nested guard satisfied authorization");
                        };
                        assert_eq!(err.msg, "transaction requires a top-level ChainAllow");
                    }
                }
            }
        }
    }
}

#[test]
fn instances_of_one_config_type_keep_distinct_identity_and_params() {
    let local_storage = leaf::TestStorage::new();
    let foreign_storage = leaf::TestStorage::new();
    let local = engine::Engine::open(LeafEngineConfig::new(), Arc::clone(&local_storage))
        .expect("local engine");

    let mut foreign_config = LeafEngineConfig::new();
    foreign_config.chain_id += 1;
    foreign_config.mint.max_block_txs = 1;
    let foreign = engine::Engine::open(foreign_config, foreign_storage).expect("foreign engine");

    let (local_id, genesis_hash) = local.identity();
    assert_eq!(foreign.identity(), (local_id + 1, genesis_hash));

    let transfer = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let block = build_block(genesis_hash, 1, 10, prelude(miner(), 10), vec![transfer]);
    let local_chain = leaf::configured_chain(&local, TestRules::new(), TestHooks::new());
    let foreign_chain = leaf::configured_chain(&foreign, TestRules::new(), TestHooks::new());
    local_chain
        .validate_stateless(&block)
        .expect("local block limit");
    let e = foreign_chain.validate_stateless(&block).unwrap_err();
    assert!(e.msg.contains("exceeds max 1"), "{e}");

    let mut same_params_wrong_chain = LeafEngineConfig::new();
    same_params_wrong_chain.chain_id += 1;
    let Err(e) = engine::Engine::open(same_params_wrong_chain, local_storage) else {
        panic!("a different chain ID must refuse the open");
    };
    assert!(e.is(codes::IDENTITY_MISMATCH), "{e}");
}
