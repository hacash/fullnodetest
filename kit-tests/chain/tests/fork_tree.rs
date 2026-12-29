#![cfg(feature = "execute")]

#[allow(dead_code)]
mod leaf;

use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use base::consensus::{BlockHistory, ForkChoice, ForkChoiceKey};
use base::state::StateRead;
use base::types::{BlockRef, BlockView, TxBuilder, TX_TYPE_3};
use chain::sync::SyncOptions;
use chain::{Chain, ChainConfig, SubmitOutcome, TrialOutcome};
use engine::memstore::MemStorage;
use engine::receipts::{EventData, Features, ReceiptConfig, LOG_KIND};
use engine::storage::{Storage, StorageBatch};
use engine::Engine;
use field::{Address, Amount, Hash, Uint1};
use leaf::{
    build_block, genesis_ref, leaf_account, leaf_miner_address, note_key, note_tx, prelude, Action,
    LeafEngineConfig, Note, SkipProbe, TestHooks, TestRules, VALIDATION_TIME,
};
use protocol::prelude::DefaultPreludeTx;
use sys::Ret;

type TestBlock = BlockRef<Action, DefaultPreludeTx>;

struct LiveChain;
impl ChainConfig for LiveChain {
    type Engine = LeafEngineConfig;
    type Validator = Arc<TestRules>;
    type Admission = TestHooks;
    type Choice = BranchScore;
}

struct BranchScore;
impl ForkChoice for BranchScore {
    fn fork_choice_key(
        &self,
        block: &dyn BlockView,
        parent_score: &ForkChoiceKey,
        history: &dyn BlockHistory,
    ) -> Ret<ForkChoiceKey> {
        let parent = history
            .block_at_height(block.header().height - 1)?
            .expect("parent in branch history");
        assert_eq!(parent.hash(), block.header().prev_hash);
        assert!(history.block_at_height(block.header().height)?.is_none());
        let parent_score = u64::from_be_bytes(parent_score.as_bytes().try_into().unwrap());
        let score =
            parent_score + block.header().timestamp.value() + history.stable_height()? * 100;
        Ok(ForkChoiceKey::from_height(score))
    }
}

fn block(parent: &TestBlock, time: u64, note: u8) -> TestBlock {
    build_block(
        parent.hash(),
        parent.header().height + 1,
        time,
        prelude(leaf_miner_address(), time),
        vec![note_tx(&leaf_account(1), note, 1, time).unwrap()],
    )
}

fn open(storage: Arc<dyn Storage>, hooks: TestHooks) -> Chain<LiveChain> {
    let engine = Engine::open(LeafEngineConfig::new(), storage).unwrap();
    Chain::open(engine, TestRules::new(), hooks, BranchScore).unwrap()
}

fn submit(chain: &mut Chain<LiveChain>, block: &TestBlock) {
    assert!(matches!(
        chain.submit_block(block.bytes(), VALIDATION_TIME).unwrap(),
        SubmitOutcome::Connected(bind) if bind.block_hash == block.hash()
    ));
}

fn score(chain: &mut Chain<LiveChain>, hash: Hash) -> ForkChoiceKey {
    let mut score = None;
    chain
        .reselect(|head, candidates| {
            score = candidates
                .iter()
                .find(|candidate| candidate.block.block_hash == hash)
                .map(|candidate| candidate.score.clone());
            Ok(head.block_hash)
        })
        .unwrap();
    score.unwrap()
}

mod fork_tree {
    mod publication;
    mod submission;
    mod trial;
}
