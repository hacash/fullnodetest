use derived_node::{genesis_block, make_engine, Action, Config, Engine, CHAIN_ID};

fn signed_tx() -> Ret<Vec<u8>> {
    let raw = derived_wallet::signed_marker(KEY, TIME, Amount::mei(1), 7)?;
    assert!(mainnet::TxRef::decode(
        sys::Bytes::from_vec(raw.clone()),
        mainnet::params::address_policy().context()
    )
    .is_err());
    Ok(raw)
}

fn assert_tx_state(node: &HacashNode<Engine>) -> Ret<()> {
    let value = node
        .node
        .reader()
        .read_canonical(|_, state| state.get(derived_actions::MARKER_KEY))?;
    assert_eq!(value, Some(vec![7]));
    Ok(())
}
include!("../../network.rs");
