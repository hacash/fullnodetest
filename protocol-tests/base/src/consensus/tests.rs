use super::*;
use field::Hash;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::types::{BlockHeader, BlockPkgView, BlockView};
use sys::Bytes;

/// Test pkg view: stands in for a real `BlockRef<A, T0>` (consensus
/// consumes only the erased view surface).
#[derive(Clone)]
struct TestBlock {
    header: BlockHeader,
    hash: Hash,
}

impl TestBlock {
    fn new(height: u64, hash: Hash) -> Arc<dyn BlockPkgView> {
        Arc::new(TestBlock {
            header: BlockHeader {
                height,
                ..BlockHeader::default()
            },
            hash,
        })
    }
}

impl BlockView for TestBlock {
    fn header(&self) -> &BlockHeader {
        &self.header
    }
    fn tx_hashes(&self) -> Vec<Hash> {
        Vec::new()
    }
}

impl BlockPkgView for TestBlock {
    fn hash(&self) -> Hash {
        self.hash
    }
    fn bytes(&self) -> Bytes {
        Bytes::from_vec(Vec::new())
    }
}

fn hash_byte(byte: u8) -> Hash {
    Hash::from([byte; 32])
}

struct FakeHistory {
    stable: u64,
    blocks: Vec<Arc<dyn BlockPkgView>>,
    fail: bool,
    reads: AtomicUsize,
}

impl Default for FakeHistory {
    fn default() -> Self {
        FakeHistory {
            stable: 0,
            blocks: Vec::new(),
            fail: false,
            reads: AtomicUsize::new(0),
        }
    }
}

impl FakeHistory {
    fn new(stable: u64, blocks: Vec<Arc<dyn BlockPkgView>>, fail: bool) -> Self {
        FakeHistory {
            stable,
            blocks,
            fail,
            reads: AtomicUsize::new(0),
        }
    }
}

impl BlockHistory for FakeHistory {
    fn stable_height(&self) -> Ret<u64> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            Err(sys::errf!("injected history failure"))
        } else {
            Ok(self.stable)
        }
    }

    fn block_at_height(&self, height: u64) -> Ret<Option<Arc<dyn BlockPkgView>>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            return Err(sys::errf!("injected history failure"));
        }
        Ok(self
            .blocks
            .iter()
            .find(|b| b.header().height == height)
            .cloned())
    }
}

/// Custom rule: parent-hash tiebreak over the header's prev_hash — a
/// rule may consult history and the parent key and override longest
/// height.
struct PrevHashTieBreakForkChoice;

impl ForkChoice for PrevHashTieBreakForkChoice {
    fn fork_choice_key(
        &self,
        block: &dyn BlockView,
        parent_key: &ForkChoiceKey,
        history: &dyn BlockHistory,
    ) -> Ret<ForkChoiceKey> {
        let _stable = history.stable_height()?;
        let _parent = history.block_at_height(block.header().height.saturating_sub(1))?;
        let mut key = block.header().prev_hash.0.to_vec();
        key.extend_from_slice(parent_key.as_bytes());
        Ok(ForkChoiceKey::new(key))
    }
}

struct CumulativeForkChoice;

impl ForkChoice for CumulativeForkChoice {
    fn fork_choice_key(
        &self,
        block: &dyn BlockView,
        parent_key: &ForkChoiceKey,
        _history: &dyn BlockHistory,
    ) -> Ret<ForkChoiceKey> {
        let mut key = parent_key.as_bytes().to_vec();
        key.extend_from_slice(&block.header().height.to_be_bytes());
        Ok(ForkChoiceKey::new(key))
    }
}

struct DefaultForkChoice;

impl ForkChoice for DefaultForkChoice {}

/// The zeroed MintParams default (shape only; values come from
/// consensus crates).
#[test]
fn mint_params_default_zeroed() {
    let p = MintParams::default();
    assert_eq!(p.max_block_txs, 0);
    assert_eq!(p.max_block_size, 0);
    assert_eq!(p.max_tx_size, 0);
    assert_eq!(p.each_block_target_time, 0);
    assert_eq!(p.difficulty_adjust_blocks, 0);
    assert_eq!(p.difficulty_group_blocks, 0);
}

/// ForkChoiceKey is an 8-byte big-endian height, preserves raw bytes,
/// and orders lexicographically (greater key wins; equal keeps head).
#[test]
fn fork_choice_key_ordering_and_length() {
    let low = ForkChoiceKey::from_height(1);
    let high = ForkChoiceKey::from_height(2);
    assert_eq!(low.as_bytes().len(), 8);
    assert_eq!(
        ForkChoiceKey::from_height(0x0102).as_bytes(),
        &[0, 0, 0, 0, 0, 0, 1, 2]
    );
    assert!(high > low);
    assert!(ForkChoiceKey::from_height(u64::MAX) > ForkChoiceKey::from_height(u64::MAX - 1));
    assert_eq!(ForkChoiceKey::new(vec![1, 3]).as_bytes(), &[1, 3]);
    assert_eq!(ForkChoiceKey::default(), ForkChoiceKey::new(Vec::new()));

    let a = ForkChoiceKey::new(vec![1, 2]);
    let same = ForkChoiceKey::new(vec![1, 2]);
    assert_eq!(
        a.cmp(&same),
        std::cmp::Ordering::Equal,
        "equal keys keep the current head"
    );
}

/// The Hacash rule and the trait default both rank by block height,
/// consumed through `&dyn BlockView`.
#[test]
fn longest_height_fork_choice_uses_height() {
    let history = FakeHistory::default();
    let rule = LongestHeightForkChoice;
    let low = TestBlock::new(5, hash_byte(1));
    let high = TestBlock::new(8, hash_byte(2));

    let low_key = rule
        .fork_choice_key(low.as_ref(), &ForkChoiceKey::from_height(4), &history)
        .unwrap();
    let high_key = rule
        .fork_choice_key(high.as_ref(), &low_key, &history)
        .unwrap();
    assert_eq!(low_key, ForkChoiceKey::from_height(5));
    assert_eq!(high_key, ForkChoiceKey::from_height(8));
    assert!(high_key > low_key);
    assert_eq!(
        DefaultForkChoice
            .fork_choice_key(high.as_ref(), &low_key, &history)
            .unwrap(),
        ForkChoiceKey::from_height(8)
    );
}

/// A custom rule can consult both history and the parent key and can
/// override longest height (here by parent-hash tiebreak).
#[test]
fn custom_fork_choice_can_use_history_and_override_height() {
    let low = TestBlock::new(5, hash_byte(0xFF));
    let high = TestBlock::new(8, hash_byte(0x01));
    let history = FakeHistory::new(4, vec![TestBlock::new(4, hash_byte(9))], false);
    let rule = PrevHashTieBreakForkChoice;

    let low_key = rule
        .fork_choice_key(low.as_ref(), &ForkChoiceKey::from_height(4), &history)
        .unwrap();
    let high_key = rule
        .fork_choice_key(high.as_ref(), &low_key, &history)
        .unwrap();
    assert!(
        low_key > high_key,
        "tiebreak must be able to beat taller height"
    );
    assert_eq!(
        history.reads.load(Ordering::SeqCst),
        4,
        "rule consulted stable height and parent block for both calls"
    );
}

/// A cumulative rule extends the parent key with the child height.
#[test]
fn custom_fork_choice_can_extend_parent_key() {
    let history = FakeHistory::default();
    let rule = CumulativeForkChoice;
    let b1 = TestBlock::new(1, hash_byte(1));
    let b2 = TestBlock::new(2, hash_byte(2));

    let root_key = rule
        .fork_choice_key(b1.as_ref(), &ForkChoiceKey::default(), &history)
        .unwrap();
    assert_eq!(root_key.as_bytes().len(), 8);
    let child_key = rule
        .fork_choice_key(b2.as_ref(), &root_key, &history)
        .unwrap();
    let mut expected = root_key.as_bytes().to_vec();
    expected.extend_from_slice(&2u64.to_be_bytes());
    assert_eq!(child_key, ForkChoiceKey::new(expected));
    assert!(child_key > root_key);

    let other_child = rule
        .fork_choice_key(b2.as_ref(), &ForkChoiceKey::new(vec![9]), &history)
        .unwrap();
    assert_ne!(
        other_child, child_key,
        "parent key participates in the score"
    );
    assert!(other_child > child_key);
}

/// History read failures propagate out of fork choice rather than turning
/// into a missing-block answer or a default key.
#[test]
fn fork_choice_propagates_history_errors() {
    let history = FakeHistory::new(0, Vec::new(), true);
    let err = PrevHashTieBreakForkChoice
        .fork_choice_key(
            TestBlock::new(1, hash_byte(1)).as_ref(),
            &ForkChoiceKey::default(),
            &history,
        )
        .unwrap_err();
    assert_eq!(err.msg, "injected history failure");
}
