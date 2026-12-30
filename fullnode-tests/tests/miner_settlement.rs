//! A miner can spend the prelude reward before the block fee credit.
use base::{
    corestate::{balance_key, HacReconciliation},
    types::{BlockBuilder, BlockHeader, Transaction, TxBuilder, TxRef},
    TransferAsset,
};
use engine::{
    memstore::MemStorage,
    receipts::{Features, ReceiptConfig},
    state::ParentBind,
    BlockHasher, Engine,
};
use field::{AddrOrPtr, Address, Amount, Balance, Decode, Encode, Hash};
use mainnet::{CoinbaseTx, Mainnet, MainnetAction};
use protocol::{
    receipt::{EventData, BURN, BURN_MINER_PRECISION_KIND},
    transfer::TransferHacTo,
};
use sys::Account;

#[test]
fn fee_settlement_reads_the_post_transaction_miner_balance() {
    const HEIGHT: u64 = 812542;
    let policy = mainnet::params::address_policy();
    let engine = Engine::open(
        Mainnet,
        MemStorage::with_receipts(Some(ReceiptConfig {
            open_height: 1,
            keep_blocks: 0,
            features: Features::from_groups([BURN]),
        })),
    )
    .unwrap();
    let accounts = [
        "miner",
        "other payer",
        "dust payer",
        "receiver",
        "dust receiver",
    ]
    .map(|s| Account::create_by_password(s).unwrap());
    let [miner, other, payer, receiver, dust_receiver] =
        accounts.each_ref().map(|a| Address::from(*a.address()));
    let dust = Amount::small(5, 224);
    let reward = Amount::mei(8);
    let mut seed = engine.durable_snapshot().fork();
    for (addr, amount) in [
        (miner, dust.clone()),
        (other, reward.clone()),
        (payer, Amount::coin(10, 224)),
    ] {
        seed.set(&balance_key(&addr), Balance::hac(amount).encode());
    }
    seed.stamp_producing_bind(ParentBind {
        height: HEIGHT - 1,
        block_hash: Hash::default(),
    });
    let (parent, _) = seed.freeze().unwrap();
    for spend_reward in [true, false] {
        let mut block = BlockBuilder::new(BlockHeader {
            height: HEIGHT,
            ..Default::default()
        });
        let coinbase: mainnet::TxRef = TxRef::from_transaction(
            Transaction::Prelude(CoinbaseTx {
                address: miner,
                reward: reward.clone(),
                ..Default::default()
            }),
            policy.context(),
        )
        .unwrap();
        block.push_transaction(coinbase).unwrap();
        let first = if spend_reward { 0 } else { 1 };
        for (index, to, send, fee) in [
            (first, receiver, Amount::mei(7), Amount::mei(1)),
            (2, dust_receiver, dust.clone(), dust.clone()),
        ] {
            let account = &accounts[index];
            let mut tx = TxBuilder::standard_by(
                2,
                Address::from(*account.address()),
                fee,
                1_700_000_000 + index as u64,
            )
            .unwrap();
            tx.push_action(MainnetAction::TransferHacTo(TransferHacTo::new(
                AddrOrPtr::Addr(to),
                send,
            )))
            .unwrap();
            tx.fill_sign_account(account, &policy).unwrap();
            let tx: mainnet::TxRef = tx.finalize(policy.context()).unwrap();
            block.push_transaction(tx).unwrap();
        }
        block.update_mrklroot();
        let block = block
            .finalize(mainnet::X16rs::HASH, policy.context())
            .unwrap();
        let out = engine
            .execute_block(
                parent.clone(),
                &engine.decode_block(block.bytes()).unwrap(),
                &engine.cap_strict(),
            )
            .unwrap();
        let raw = out.snapshot.get(&balance_key(&miner)).unwrap().unwrap();
        let balance = Balance::decode(&raw, policy.context()).unwrap().0;
        let raw = out.snapshot.get(HacReconciliation::KEY).unwrap().unwrap();
        let totals = HacReconciliation::decode(&raw, policy.context()).unwrap().0;
        let receipts = out.step.receipts().unwrap();
        let burn = EventData::Burn {
            owner: miner,
            kind: BURN_MINER_PRECISION_KIND,
            asset: TransferAsset::Hac(dust.clone()),
        };
        assert_eq!(
            EventData::decode(&receipts.transactions[0].events[0], policy.context()).unwrap(),
            burn
        );
        if spend_reward {
            assert_eq!(balance.hacash, Amount::mei(1).add_exact(&dust).unwrap());
            assert_eq!(totals.miner_precision_burn, dust);
            assert!(receipts.block_events.is_empty());
        } else {
            // Both tails would carry into one storable digit if merged.
            assert_eq!(balance.hacash, Amount::mei(9));
            assert_eq!(totals.miner_precision_burn, Amount::small(1, 225));
            assert_eq!(
                EventData::decode(&receipts.block_events[0], policy.context()).unwrap(),
                burn
            );
        }
    }
}

#[test]
fn reconciliation_reads_only_its_own_record() {
    use base::state::StateRead;
    struct OnlyReconciliation {
        policy: chain_policy::ChainPolicy,
        flows: HacReconciliation,
    }
    impl StateRead for OnlyReconciliation {
        fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
            self.policy.context()
        }
        fn get(&self, key: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
            assert_eq!(key, HacReconciliation::KEY);
            Ok(Some(self.flows.encode()))
        }
    }
    let state = OnlyReconciliation {
        policy: mainnet::params::address_policy(),
        flows: HacReconciliation {
            channel_interest: Amount::small(9, 0),
            protocol_burn: Amount::small(1, 0),
            blackhole_burn: Amount::small(2, 0),
            miner_precision_burn: Amount::small(3, 0),
        },
    };
    assert_eq!(
        mainnet::supply::audit_keys(),
        [HacReconciliation::KEY.to_vec()]
    );
    let result =
        mainnet::supply::calculate(812542, &mainnet::params::reward_table(), &state).unwrap();
    assert_eq!(
        result.circulation,
        Amount::mei(3700343)
            .add_exact(&Amount::small(3, 0))
            .unwrap()
    );
}
