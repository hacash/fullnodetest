//! Build an ordered candidate independently of transaction-pool selection.
use base::types::{BlockBuilder, BlockHeader};
use field::{Address, Amount, Timestamp};
use fullnodetest::{
    minter::{
        self,
        mainnet::{CoinbaseTx, Transaction, TxRef},
        node::{Node, production::ProductionOutcome},
    },
    wire::curtimes,
};

pub(super) fn submit(
    node: &Node<minter::TestNode>,
    miner: Address,
    reward: u64,
    txs: &[TxRef],
) -> Result<(), String> {
    let parent = node.production_parent().unwrap().unwrap();
    let now = curtimes();
    let mut block = BlockBuilder::new(BlockHeader {
        height: parent.parent.height + 1,
        prev_hash: parent.parent.block_hash,
        timestamp: Timestamp::from(now),
        difficulty: 1,
        ..Default::default()
    });
    let cb = TxRef::from_transaction(
        Transaction::Prelude(CoinbaseTx {
            address: miner,
            reward: Amount::mei(reward),
            ..Default::default()
        }),
        node.codec().address_policy().context(),
    )
    .unwrap();
    block.push_transaction(cb).unwrap();
    for tx in txs {
        block.push_transaction(tx.clone()).unwrap();
    }
    let block = node.codec().seal_block(block.build()).unwrap();
    match node.submit_produced_block(parent, block, now, None) {
        Ok(ProductionOutcome::Canonical { .. }) => Ok(()),
        Ok(outcome) => panic!("unexpected submission outcome {outcome:?}"),
        Err(error) => Err(error.to_string()),
    }
}
