#[path = "semantic/support.rs"]
mod s;
use s::*;
#[test]
fn baseline_controls() {
    let a = account("ledger-control");
    let c = Chain::new(addr(&account("ledger-miner")));
    let p = fund(&c.parent(900_000), addr(&a), 100_000_000);
    let tx = signed(
        3,
        &[&a],
        &[],
        zhu(1_000_000),
        64,
        NOW - 1,
        vec![maincall(vec![
            vmwire::rt::Bytecode::P0 as u8,
            vmwire::rt::Bytecode::RET as u8,
        ])],
    );
    let o = c.execute(&p, &[tx]).unwrap();
    assert_eq!(o.step.receipts().unwrap().transactions.len(), 2);
}
#[path = "semantic/ledger/ast.rs"]
mod ast;
#[path = "semantic/ledger/blocks.rs"]
mod blocks;
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/ledger/era.rs"]
mod era;
#[path = "semantic/ledger/era_inscription.rs"]
mod era_inscription;
#[path = "semantic/ledger/era_issuance.rs"]
mod era_issuance;
#[path = "semantic/ledger/tex.rs"]
mod exchange;
#[path = "semantic/ledger/flow.rs"]
mod flow;
#[path = "semantic/ledger/gas.rs"]
mod gas;
#[path = "semantic/ledger/local.rs"]
mod local;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/ledger/order.rs"]
mod order;
#[path = "semantic/ledger/pay.rs"]
mod payments;
#[path = "semantic/ledger/tx.rs"]
mod tx;
#[path = "semantic/ledger/validation.rs"]
mod validation;
