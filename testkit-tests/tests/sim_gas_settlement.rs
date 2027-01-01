//! Compare a sealed MainCall's metered gas with independently priced canonical
//! balances. The simulation node enables GAS counters but not GAS_FEE events.
#[path = "support/sealed.rs"]
mod sealed;

use base::CoreStateRead;
use field::{Address, Amount};
use fullnodetest::{
    minter::{self, mainnet::TxRef},
    wire,
};
use sys::Account;
use vmwire::rt::Bytecode::{BURN, P0, RET};

const BUDGET: u64 = 147; // gas_max byte 1
const FIXED: u64 = 48 + 3; // Main entry plus BURN, P0 and RET

fn probe(signer: &Account, time: u64, zhu: u64, extra: u16) -> TxRef {
    let policy = hacash_params::address_policy();
    let [hi, lo] = extra.to_be_bytes();
    let action = wire::main_call(vec![BURN as u8, hi, lo, P0 as u8, RET as u8]).unwrap();
    let mut tx =
        wire::Builder::standard_by(3, Address::from(*signer.address()), Amount::zhu(zhu), time)
            .unwrap();
    tx.set_gas_max(1).unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(signer, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn burn_settles_only_used_gas_and_rejects_one_unit_over_budget() {
    let signer = Account::create_by_password("gas settlement payer").unwrap();
    let payer = Address::from(*signer.address());
    let miner = Address::from(
        *Account::create_by_password("gas settlement miner")
            .unwrap()
            .address(),
    );
    let (node, pool) = minter::open_unseeded_node(payer).unwrap();
    minter::mine(&node, &pool, miner).unwrap();
    let balances = || {
        node.reader()
            .read_canonical(|_, state| {
                let core = CoreStateRead::wrap(state);
                let hac = |addr: &Address| {
                    core.balance(addr)
                        .unwrap()
                        .unwrap()
                        .hacash
                        .to_238_u64()
                        .unwrap()
                };
                Ok((
                    hac(&payer),
                    hac(&miner),
                    core.get_base_total()?.ast_vm_gas_burn_238.uint(),
                ))
            })
            .unwrap()
    };

    let time = wire::curtimes();
    let before = balances();
    let head = node.reader().head().unwrap();
    let rejected = probe(&signer, time, 100_003, 97);
    let err = sealed::submit(&node, miner, 1, std::slice::from_ref(&rejected)).unwrap_err();
    assert!(err.contains("OutOfGas(401)"), "{err}");
    assert_eq!(node.reader().head().unwrap(), head);
    assert_eq!(balances(), before);
    assert!(node.reader().receipts(2).unwrap().is_none());

    // Same-width operands at the declared fee price, then below the fee floor.
    // Fee alone does not change the transaction ID, so use a distinct final operand.
    for (zhu, extra) in [(100_003, 0), (100_003, 47), (100_003, 96), (10_003, 48)] {
        let tx = probe(&signer, time, zhu, extra);
        // Exactly one required signature and no redundant signatures.
        let size = tx.bytes().len() as u64;
        if zhu == 100_003 {
            assert_eq!(tx.bytes().len(), rejected.bytes().len());
        }
        let fee = zhu * 100; // u240 -> u238
        let price = fee.max(50_000 * size);
        assert_eq!(price == fee, zhu == 100_003);
        let cost = |units: u64| (units * price).div_ceil(size);
        let gas = FIXED + u64::from(extra);
        let escrow = cost(BUDGET);
        let burned = cost(gas);
        let refund = escrow - burned;
        assert_eq!(refund == 0, gas == BUDGET);

        let before = balances();
        sealed::submit(&node, miner, 1, std::slice::from_ref(&tx)).unwrap();
        let tip = node.reader().head().unwrap();
        let block = node.reader().receipts(tip.height).unwrap().unwrap();
        assert_eq!(block.block_hash, tip.block_hash);
        assert_eq!(block.transactions.len(), 2);
        let receipt = &block.transactions[1];
        assert_eq!(receipt.gas_used, gas as i64);
        assert_eq!(receipt.gas_charged, gas as i64);
        node.reader()
            .read_canonical(|_, state| {
                let core = CoreStateRead::wrap(state);
                assert_eq!(core.tx_exist(&tx.id())?.unwrap().uint(), tip.height);
                assert!(core.tx_exist(&rejected.id())?.is_none());
                Ok(())
            })
            .unwrap();
        let after = balances();
        assert_eq!(before.0 - after.0, fee + escrow - refund);
        assert_eq!(after.1 - before.1, 10_000_000_000 + fee); // reward + ordinary fee
        assert_eq!(after.2 - before.2, u128::from(burned));
    }
}
