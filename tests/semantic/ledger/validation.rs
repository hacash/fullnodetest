//! Real mainnet block layout, time, Merkle, coinbase and target checks.
//! Synthetic history supplies the parent and ASERT activation header.
use super::common::*;
use crate::s::*;
use base::{
    BlockHistory,
    types::{BlockBuilder, BlockHeader, BlockPkgView, Transaction},
};
use chain::validation::BlockValidation;
use engine::{BlockHasher, EngineConfig, receipts::ExecuteProduct, state::ParentBind};
use field::{Address, Amount, BytesW2, Hash};
use mainnet::{BlockRef, CoinbaseTx, Mainnet, MainnetRules};
use std::sync::Arc;
const ANCHOR: u64 = 738654;
pub const V: u64 = 1_900_000_000;
pub fn coin(author: Address, reward: Amount) -> Tx {
    Tx::from_transaction(
        Transaction::Prelude(CoinbaseTx {
            address: author,
            reward,
            ..Default::default()
        }),
        mainnet::params::address_policy().context(),
    )
    .unwrap()
}
#[allow(dead_code)]
pub fn blob(n: usize) -> Act {
    Act::Blob(protocol::guard::Blob::new(
        BytesW2::from(vec![0; n]).unwrap(),
    ))
}
pub fn build(h: u64, parent: Hash, t: u64, all: &[Tx], root: Option<Hash>) -> BlockRef {
    let mut b = BlockBuilder::new(BlockHeader {
        height: h,
        prev_hash: parent,
        timestamp: t.into(),
        difficulty: u32::MAX,
        ..Default::default()
    });
    for tx in all {
        b.push_transaction(tx.clone()).unwrap()
    }
    if let Some(root) = root {
        b.set_mrklroot(root);
    } else {
        b.update_mrklroot();
    }
    b.finalize(
        mainnet::X16rs::HASH,
        mainnet::params::address_policy().context(),
    )
    .unwrap()
}
pub struct Gate {
    pub parent: BlockRef,
    pub anchor: Option<BlockRef>,
    pub time: u64,
    pub clock: u64,
    validator: BlockValidation<MainnetRules>,
}
impl BlockHistory for Gate {
    fn stable_height(&self) -> sys::Ret<u64> {
        Ok(self.parent.block().header.height)
    }
    fn block_at_height(&self, h: u64) -> sys::Ret<Option<Arc<dyn BlockPkgView>>> {
        if h == self.parent.block().header.height {
            return Ok(Some(self.parent.as_view()));
        }
        assert_eq!(h, ANCHOR);
        Ok(self.anchor.as_ref().map(|p| p.as_view()))
    }
}
impl Gate {
    pub fn new(miner: Address, h: u64, p: u64, t: u64, v: u64) -> Self {
        let dummy = |height, ts| {
            build(
                height,
                Hash::default(),
                ts,
                &[coin(miner, Amount::mei(reward(height)))],
                None,
            )
        };
        let parent = dummy(h - 1, p);
        // Forty extra ASERT half-lives at the parent ceiling ensure that
        // both the claim and the calculated target use the easiest tier.
        let anchor = (h > ANCHOR).then(|| dummy(ANCHOR, t - 300 * (h - ANCHOR) - 40 * 10800));
        Self {
            parent,
            anchor,
            time: t,
            clock: v,
            validator: BlockValidation::new(MainnetRules::new(), mainnet::params::mint_params()),
        }
    }
    pub fn bind(&self, p: &Snap) -> Snap {
        assert_eq!(self.parent.block().header.height, p.bind().height);
        if self.parent.hash() == p.bind().block_hash {
            return p.clone();
        }
        let mut f = p.fork();
        f.stamp_producing_bind(ParentBind {
            height: p.bind().height,
            block_hash: self.parent.hash(),
        });
        f.freeze().unwrap().0
    }
    pub fn build(&self, author: Address, txs: &[Tx]) -> BlockRef {
        let height = self.parent.block().header.height + 1;
        let mut all = vec![coin(author, Amount::mei(reward(height)))];
        all.extend(txs.iter().cloned());
        build(height, self.parent.hash(), self.time, &all, None)
    }
    pub fn admit(&self, c: &Chain, p: &Snap, block: &BlockRef) -> Result<ExecuteProduct, String> {
        self.raw(c, p, block.bytes())
    }
    pub fn raw(&self, c: &Chain, p: &Snap, bytes: sys::Bytes) -> Result<ExecuteProduct, String> {
        assert_eq!(self.parent.hash(), p.bind().block_hash);
        let fail = |stage: &str, e: sys::Error| {
            admission_failure(p, &bytes, stage, &e.msg);
            format!("{stage}: {}", e.msg)
        };
        let block = c
            .engine
            .decode_block(bytes.clone())
            .map_err(|e| fail("decode", e))?;
        self.validator
            .validate_stateless(&block)
            .map_err(|e| fail("intrinsic", e))?;
        self.validator
            .validate_parent(
                &block,
                &self.parent,
                self,
                self.clock,
                Mainnet.flags_at(block.block().header.height),
            )
            .map_err(|e| fail("layout", e))?;
        let result = c.run(p, &block)?;
        self.validator
            .verify_after_state(&block, &reader(&result.snapshot), &reader(p))
            .unwrap();
        Ok(result)
    }
}
#[test]
fn synthetic_history_accepts_full_checks() {
    let b = Book::new();
    for h in [
        33_033, 57_600, 200_001, 810_000, 900_000, 1_600_000, 6_600_000,
    ] {
        let gate = Gate::new(b.mm, h, V - 302, V - 2, V);
        let p = gate.bind(&b.parent(h));
        let tx = signed(
            2,
            &[&b.a],
            &[],
            zhu(1),
            0,
            V - 1,
            vec![pay(b.bb, Amount::mei(2))],
        );
        let block = gate.build(b.mm, &[tx]);
        let state = gate.admit(&b.chain, &p, &block).unwrap().snapshot;
        assert_eq!(zbal(&state, b.bb), 2 * ONE);
        assert_eq!(zbal(&state, b.mm), reward(h) * ONE + 1);
    }
}
