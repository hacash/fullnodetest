//! Run against a local height-indexed archive. OldBlockStore opens a private copy.
use field::{Decode, Encode};
use mainnet::{CoinbaseTx, MainnetAction};
use oldblocks::store::OldBlockStore;

#[test]
#[ignore = "requires a local mainnet LevelDB archive (MAINNET_BLOCK_STORE)"]
fn mainnet_address_policy_preserves_every_transaction() {
    let path = std::env::var_os("MAINNET_BLOCK_STORE").unwrap();
    let source = OldBlockStore::open_snapshot(path.as_ref(), None).unwrap();
    let tip = source.read_cursor().unwrap();
    assert!(tip > 0);
    let policy_snapshot = mainnet::params::address_policy();
    let ctx = policy_snapshot.context();
    let mut total = 0u64;
    for height in 1..=tip {
        let (_, bytes) = source.read_by_height(height).unwrap().unwrap();
        let (block, used) =
            base::types::decode_block_prefix::<MainnetAction, CoinbaseTx>(&bytes, ctx)
                .unwrap_or_else(|err| panic!("height {height}: {err}"));
        assert_eq!(used, bytes.len(), "height {height}");
        assert_eq!(block.header.height, height);
        let mut encoded = block.header.encode_intro().to_vec();
        for tx in &block.txs {
            tx.tx().validate(ctx).unwrap();
            tx.tx().encode_to(&mut encoded);
            total += 1;
        }
        assert_eq!(encoded, bytes, "height {height}");
        if height % 100000 == 0 || height == tip {
            eprintln!("checked {height} blocks, {total} transactions");
        }
    }
}
