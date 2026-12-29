#![cfg(feature = "execute")]

//! Check custom actions and chain identity, isolated branches and live synchronization
//! against the same small chain used by the node integration tests.

mod leaf;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use chain::{AdmissionBlock, Branch, HistoricalMode};
use engine::cap::{HostReplayCredential, TrustCred, TrustedLinearSource};
use engine::codes;
use field::{Address, Amount, Decode as _, Hash};
use leaf::{
    balance_at, build_block, commit_product, genesis_ref, leaf_account, leaf_funded_accounts,
    leaf_miner_address, note_key, note_tx, prelude, read_at, scan_sorted, transfer_tx,
    LeafEngineConfig, TestHistory, TestHooks, TestRules, VALIDATION_TIME,
};

fn alice() -> Address {
    leaf_funded_accounts()[0].0
}

fn bob() -> Address {
    leaf_funded_accounts()[1].0
}

fn miner() -> Address {
    leaf_miner_address()
}

fn setup() -> (
    Arc<engine::Engine<LeafEngineConfig>>,
    Arc<dyn engine::storage::Storage>,
    Arc<dyn base::types::BlockPkgView>,
) {
    let storage = leaf::TestStorage::new();
    let eng =
        engine::Engine::open(LeafEngineConfig::new(), Arc::clone(&storage)).expect("engine open");
    let genesis_view = genesis_ref().expect("genesis").as_view();
    (eng, storage, genesis_view)
}

mod exec_leaf {
    mod action_execution;
    mod admission;
    mod chain_identity;
    mod synchronization;
}

#[test]
fn engines_with_same_chain_id_isolate_wire_and_typed_transactions() {
    let (narrow, _, genesis) = setup();
    let mut other = LeafEngineConfig::new();
    other.address_policy =
        chain_policy::ChainPolicy::from_bits(9, chain_policy::Signer::Version(0)).unwrap();
    let storage = leaf::TestStorage::new();
    let wide = engine::Engine::open(other, Arc::clone(&storage)).unwrap();
    assert_eq!(narrow.identity(), wide.identity());
    assert_ne!(narrow.params_digest(), wide.params_digest());
    let mut raw = [7; 21];
    raw[0] = 3;
    let to = Address::from(raw);
    assert!(leaf::transfer_with_policy(
        &leaf_account(1),
        &to,
        123,
        100,
        100,
        &narrow.address_policy()
    )
    .is_err());
    let tx =
        leaf::transfer_with_policy(&leaf_account(1), &to, 123, 100, 100, &wide.address_policy())
            .unwrap();
    let block = leaf::block_with_policy(
        wide.identity().1,
        1,
        101,
        prelude(miner(), 101),
        vec![tx.clone()],
        &wide.address_policy(),
    );
    let copy = base::types::Block {
        header: block.block().header.clone(),
        txs: block.block().txs.clone(),
    };
    assert!(base::types::BlockRef::from_block(
        copy,
        base::registry::sys_block_hasher,
        narrow.address_policy().context()
    )
    .is_err());
    for eng in [&wide, &narrow, &wide] {
        let permitted = eng.address_policy().accepts(3);
        assert_eq!(eng.decode_tx(tx.bytes()).is_ok(), permitted);
        assert_eq!(eng.precheck_tx(&tx, 1).is_ok(), permitted);
        assert_eq!(eng.decode_block(block.bytes()).is_ok(), permitted);
        assert_eq!(
            eng.decode_block_prefix(block.bytes().as_ref()).is_ok(),
            permitted
        );
        assert_eq!(
            eng.decode_block_owned_prefix(block.bytes()).is_ok(),
            permitted
        );
    }

    let history = TestHistory {
        genesis: Arc::clone(&genesis),
    };
    let execute = |eng: &Arc<engine::Engine<LeafEngineConfig>>| {
        leaf::host_strict_sequence(
            eng,
            &block,
            &genesis,
            eng.durable_snapshot(),
            &history,
            &TestRules::new(),
            &TestHooks::new(),
        )
    };
    assert!(execute(&narrow).is_err());
    let child = commit_product(&storage, execute(&wide).unwrap()).unwrap();
    assert_eq!(balance_at(&child, &to).unwrap(), Amount::zhu(123));
}

#[test]
fn engines_with_distinct_signer_policies_reseal_the_same_wire_before_admission() {
    let open = |signer| {
        let mut config = LeafEngineConfig::new();
        config.address_policy = chain_policy::ChainPolicy::from_bits(35, signer).unwrap();
        engine::Engine::open(config, leaf::TestStorage::new()).unwrap()
    };
    let a = open(chain_policy::Signer::ReservedLow32(0));
    let b = open(chain_policy::Signer::Version(0));
    assert_eq!(a.identity(), b.identity());
    assert_ne!(a.params_digest(), b.params_digest());
    let tx =
        leaf::transfer_with_policy(&leaf_account(1), &bob(), 123, 100, 100, &a.address_policy())
            .unwrap();
    assert!(a.precheck_tx(&tx, 1).is_ok());
    assert!(b.precheck_tx(&tx, 1).is_err());
    let resealed = b.decode_tx(tx.bytes()).unwrap();
    b.precheck_tx(&resealed, 1).unwrap();
    assert_eq!(tx.hash(), resealed.hash());
}

#[test]
fn runtime_signer_survives_reconfiguration_until_the_last_sealed_tx_drops() {
    // This chain admits several address versions and has no VM.
    struct RuntimeSigner {
        extra: u8,
    }
    impl chain_policy::SignerPolicy for RuntimeSigner {
        fn identity(&self) -> [u8; 32] {
            [self.extra; 32]
        }
        fn is_signer(&self, a: &Address) -> bool {
            a.version() == 0 || a.version() == self.extra
        }
        fn is_unknown(&self, _: &Address) -> bool {
            false
        }
        fn derive(&self, body: [u8; 20]) -> Address {
            let mut bytes = [0; 21];
            bytes[1..].copy_from_slice(&body);
            Address::from(bytes)
        }
    }
    let open = |extra| {
        let signer = Arc::new(RuntimeSigner { extra });
        let weak = Arc::downgrade(&signer);
        let mut config = LeafEngineConfig::new();
        config.address_policy =
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::Custom(signer)).unwrap();
        (
            engine::Engine::open(config, leaf::TestStorage::new()).unwrap(),
            weak,
        )
    };
    let (old, weak) = open(1);
    let tx = leaf::transfer_with_policy(
        &leaf_account(1),
        &bob(),
        123,
        100,
        100,
        &old.address_policy(),
    )
    .unwrap();
    let (new, _) = open(5);
    assert_ne!(old.params_digest(), new.params_digest());
    assert!(old.address_policy().is_signer(&Address::from([1; 21])));
    assert!(!new.address_policy().is_signer(&Address::from([1; 21])));
    old.precheck_tx(&tx, 1).unwrap();
    assert!(new.precheck_tx(&tx, 1).is_err());
    drop(old);
    assert!(weak.upgrade().is_some());
    let resealed = new.decode_tx(tx.bytes()).unwrap();
    new.precheck_tx(&resealed, 1).unwrap();
    assert_eq!(tx.hash(), resealed.hash());
    drop(tx);
    assert!(weak.upgrade().is_none());
}
