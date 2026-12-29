#![cfg(feature = "mining")]

use base::consensus::LongestHeightForkChoice;
use engine::{memstore::MemStorage, Engine};
use field::{Address, Fixed16};
use mainnet::{Mainnet, MainnetHooks, MainnetNode, MainnetRules, MainnetTxPool, PoolConfig};
use miner::{BlockMiner, BlockMinerConfig, BlockSolution, WorkChange};
use node::production::ProductionOutcome;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn miner_switches_work_but_keeps_issued_nonces_in_a_bounded_cache() {
    let chain = mainnet::Chain::open(
        Engine::open(Mainnet, MemStorage::new()).unwrap(),
        MainnetRules::new(),
        MainnetHooks::live(mainnet::params::mint_params()),
        LongestHeightForkChoice,
    )
    .unwrap();
    let pool = MainnetTxPool::new(PoolConfig::new(4, 4).groups().unwrap()).unwrap();
    let node = Arc::new(MainnetNode::open(chain, Arc::new(pool), Default::default()).unwrap());
    let account = sys::Account::create_by_password("mining test").unwrap();
    let config =
        BlockMinerConfig::new(Address::from(*account.address()), Fixed16::DEFAULT).unwrap();
    let miner = BlockMiner::new(node.clone(), config, None).unwrap();
    let first = miner.work().unwrap().unwrap();
    let solution = BlockSolution {
        height: first.header.height,
        coinbase_nonce: first.coinbase.miner_nonce,
        block_nonce: 0,
    };
    for (index, line) in include_str!("../fixtures/blocks-1-10.hex")
        .lines()
        .take(3)
        .enumerate()
    {
        let bytes = sys::fixed_from_hex::<131>(line.as_bytes()).unwrap();
        let old = node.node.production_parent().unwrap().unwrap();
        node.node
            .submit_block(sys::Bytes::from_slice(&bytes), 2_000_000_000)
            .unwrap();
        node.transactions
            .maintained_heads()
            .wait_after(old.head_epoch, Duration::from_secs(2));
        let work = miner.work().unwrap().unwrap();
        assert_eq!(work.header.height, index as u64 + 2);
        assert_eq!(
            work.header.prev_hash,
            node.node.reader().head().unwrap().block_hash
        );
        assert_eq!(
            miner
                .wait_change(solution.coinbase_nonce, Duration::ZERO)
                .unwrap(),
            WorkChange::Changed
        );
        if index == 0 {
            // An issued nonce is still checked against its original PoW target.
            match miner.submit(solution) {
                Ok(ProductionOutcome::SideBranch { .. }) => {}
                Err(error) if error.is("miner_invalid_pow") => {}
                result => panic!("lost issued work after a tip change: {result:?}"),
            }
        }
    }
    assert!(miner.submit(solution).unwrap_err().is("miner_stale_work"));
}
