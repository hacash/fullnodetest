use derived_mirror::{genesis_block, make_engine, Action, Config, Engine, CHAIN_ID};
use field::Encode;

fn recipient() -> Address {
    Address::from(
        *sys::Account::create_by("mirror recipient")
            .unwrap()
            .address(),
    )
}
fn signed_tx() -> Ret<Vec<u8>> {
    let mut tx = TxBuilder::<Action, CoinbaseTx>::standard(2, payer(), Amount::mei(1))?;
    tx.push_action(Action::TransferHacTo(
        protocol::transfer::TransferHacTo::new(
            field::AddrOrPtr::Addr(recipient()),
            Amount::zhu(100),
        ),
    ))?;
    tx.set_timestamp(TIME)?;
    tx.fill_sign_account(
        &Account::create_by(KEY)?,
        &mainnet::params::address_policy(),
    )?;
    let raw = tx.build().encode();
    mainnet::TxRef::decode(
        sys::Bytes::from_vec(raw.clone()),
        mainnet::params::address_policy().context(),
    )?;
    Ok(raw)
}
fn assert_tx_state(node: &HacashNode<Engine>) -> Ret<()> {
    let value = node.node.reader().read_canonical(|_, state| {
        base::corestate::CoreStateRead::wrap(state).balance_hac(&recipient())
    })?;
    assert_eq!(value, Amount::zhu(100));
    Ok(())
}
include!("../../network.rs");
