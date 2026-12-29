//! In-memory state and receipt behavior over the new engine/devchain surfaces.

use base::state::StateRead;
use base::types::{Transaction, TxBuilder};
use devchain::sim::simchain::{SIM_CALLER_NAME, SimChain, SimProfile};
use devchain::{ChainAction, DevPrelude};
use engine::simulation::Memory;
use field::{AddrOrPtr, Address, Amount, BytesW2, Fixed3, Uint1};
use protocol::TransferHacTo;
use vmwire::contract::ContractMainCall;

fn chain() -> SimChain {
    SimChain::new(SimProfile::new(
        devchain::param_table(),
        [72, 56, 99],
        test_address_policy(),
    ))
    .unwrap()
}

fn transfer(sender: Address, receiver: Address, amount: Amount) -> devchain::StandardTx {
    let mut builder =
        TxBuilder::<ChainAction, DevPrelude>::standard(3, sender, Amount::from("1:244").unwrap())
            .unwrap();
    builder.set_gas_max(99).unwrap();
    builder
        .push_action(ChainAction::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(receiver),
            amount,
        )))
        .unwrap();
    let Transaction::Standard(tx) = builder.build() else {
        unreachable!()
    };
    tx
}

#[test]
fn committed_memory_drafts_apply_deletes_and_writes_atomically() {
    let mut head = Memory::new(test_address_policy().context());
    let mut first = head.fork();
    first.set(b"one", b"1".to_vec());
    head.publish(first).unwrap();
    let pinned = head.clone();

    let mut batch = head.fork();
    batch.set(b"two", b"2".to_vec());
    batch.del(b"one");
    head.publish(batch).unwrap();

    assert_eq!(head.get(b"one").unwrap(), None);
    assert_eq!(head.get(b"two").unwrap(), Some(b"2".to_vec()));
    assert_eq!(pinned.get(b"one").unwrap(), Some(b"1".to_vec()));
    assert_eq!(pinned.get(b"two").unwrap(), None);
}

#[test]
fn memory_forks_keep_snapshots_isolated() {
    let mut head = Memory::new(test_address_policy().context());
    let mut initial = head.fork();
    initial.set(b"answer", b"42".to_vec());
    head.publish(initial).unwrap();
    let snapshot = head.clone();

    let mut update = head.fork();
    update.set(b"answer", b"43".to_vec());
    update.del(b"answer");
    head.publish(update).unwrap();
    assert_eq!(head.get(b"answer").unwrap(), None);
    assert_eq!(snapshot.get(b"answer").unwrap(), Some(b"42".to_vec()));
}

#[test]
fn simulated_chain_receipts_track_success_and_failed_block_heights() {
    let mut chain = chain();
    let caller = chain.account(SIM_CALLER_NAME).unwrap().clone();
    let caller_addr = Address::from(*caller.address());
    let recipient = chain.register_account("bob", "bob-pass").unwrap();
    chain
        .set_balance_hac(&caller_addr, Amount::mei(500))
        .unwrap();

    let success = chain.execute_signed(
        transfer(caller_addr, recipient, Amount::mei(10)),
        &caller,
        &[],
    );
    success.expect_success();
    assert_eq!(success.height, 1);
    assert_eq!(chain.height(), 1);
    assert_eq!(
        chain.balance(&recipient).unwrap().unwrap().hacash,
        Amount::mei(10)
    );

    let poor = chain.register_account("poor", "poor-pass").unwrap();
    let poor_account = chain.account("poor").unwrap().clone();
    let failed = chain.execute_signed(
        transfer(poor, recipient, Amount::mei(1)),
        &poor_account,
        &[],
    );
    assert!(!failed.success);
    assert!(failed.error.is_some());
    assert_eq!(failed.height, 2);
    assert_eq!(chain.height(), 2);
}

#[test]
fn forked_simulations_publish_independently() {
    let mut parent = chain();
    let caller = parent.account(SIM_CALLER_NAME).unwrap().clone();
    let addr = Address::from(*caller.address());
    parent.set_balance_hac(&addr, Amount::mei(100)).unwrap();
    let mut left = parent.fork();
    let mut right = parent.fork();
    let receiver = parent
        .register_account("receiver", "receiver-pass")
        .unwrap();

    left.execute_signed(transfer(addr, receiver, Amount::mei(3)), &caller, &[])
        .expect_success();
    right
        .execute_signed(transfer(addr, receiver, Amount::mei(7)), &caller, &[])
        .expect_success();

    assert_eq!(
        left.balance(&receiver).unwrap().unwrap().hacash,
        Amount::mei(3)
    );
    assert_eq!(
        right.balance(&receiver).unwrap().unwrap().hacash,
        Amount::mei(7)
    );
    assert_eq!(parent.balance(&receiver).unwrap(), None);
}

#[test]
fn hvm_receipt_logs_are_kept_with_their_transaction() {
    let mut chain = chain();
    let caller = chain.account(SIM_CALLER_NAME).unwrap().clone();
    let sender = Address::from(*caller.address());
    chain.set_balance_hac(&sender, Amount::mei(100)).unwrap();
    let mut builder =
        TxBuilder::<ChainAction, DevPrelude>::standard(3, sender, Amount::from("1:244").unwrap())
            .unwrap();
    builder.set_gas_max(99).unwrap();
    builder
        .push_action(ChainAction::ContractMainCall(ContractMainCall {
            marks: Fixed3::default(),
            codeconf: Uint1::default(),
            codes: BytesW2::from(vec![
                hvm::rt::Bytecode::P0 as u8,
                hvm::rt::Bytecode::P1 as u8,
                hvm::rt::Bytecode::LOG1 as u8,
                hvm::rt::Bytecode::P1 as u8,
                hvm::rt::Bytecode::P0 as u8,
                hvm::rt::Bytecode::REQ as u8,
                hvm::rt::Bytecode::END as u8,
            ])
            .unwrap(),
        }))
        .unwrap();
    let Transaction::Standard(tx) = builder.build() else {
        unreachable!()
    };
    let receipt = chain.execute_signed(tx, &caller, &[]);
    receipt.expect_error_contains("require failed");
    assert_eq!(receipt.height, 1);
    assert_eq!(receipt.logs.len(), 1);
    assert_eq!(receipt.logs[0].topic, vmwire::receipt::LOG_TOPIC);
}

#[test]
fn identical_fork_transactions_produce_identical_roots() {
    let mut source = chain();
    let caller = source.account(SIM_CALLER_NAME).unwrap().clone();
    let sender = Address::from(*caller.address());
    let receiver = source
        .register_account("same-receiver", "same-receiver-pass")
        .unwrap();
    source.set_balance_hac(&sender, Amount::mei(20)).unwrap();
    let tx = transfer(sender, receiver, Amount::mei(5));
    let mut left = source.fork();
    let mut right = source.fork();
    let mut previous = None;
    for height in 1..=2 {
        let a = left.execute_signed(tx.clone(), &caller, &[]);
        let b = right.execute_signed(tx.clone(), &caller, &[]);
        a.expect_success();
        b.expect_success();
        assert_eq!((a.height, b.height), (height, height));
        assert_eq!(a.tx_id, b.tx_id);
        assert_ne!(Some(a.tx_id), previous, "repeated input is stamped anew");
        previous = Some(a.tx_id);
        assert_eq!(a.timestamp, b.timestamp);
        assert_eq!(a.logs, b.logs);
        assert_eq!(a.writes, b.writes);
        assert_eq!(a.gas_buckets, b.gas_buckets);
        assert_eq!(left.state_root(), right.state_root());
    }
    assert_eq!(
        left.balance(&receiver).unwrap().unwrap().hacash,
        Amount::mei(10)
    );
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
