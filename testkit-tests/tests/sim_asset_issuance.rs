//! Testnet uses serial ceiling 5 + height. The payer, issuer and
//! verification signer are independent. No seeded asset registry is used.
#[path = "support/sealed.rs"]
mod sealed;

use base::CoreStateRead;
use field::{Address, Amount, AssetSmelt, BytesW1, Fold64, Uint1};
use fullnodetest::{
    minter::{self, mainnet::TxRef},
    wire,
};
use protocol::mainnet::{asset::AssetCreate, state::MintStateRead};
use sys::Account;

fn addr(account: &Account) -> Address {
    Address::from(*account.address())
}

fn issue(
    payer: &Account,
    issuer: Address,
    serial: u64,
    cost: u64,
    time: u64,
) -> (AssetSmelt, TxRef) {
    let metadata = AssetSmelt {
        serial: Fold64::from(serial).unwrap(),
        supply: Fold64::from(1_000).unwrap(),
        decimal: Uint1::from(16),
        issuer,
        ticket: BytesW1::from(b"U".to_vec()).unwrap(),
        name: BytesW1::from(b"Unit".to_vec()).unwrap(),
    };
    let tx = register(payer, &metadata, cost, time);
    (metadata, tx)
}

fn register(payer: &Account, metadata: &AssetSmelt, cost: u64, time: u64) -> TxRef {
    let policy = hacash_params::address_policy();
    let mut tx = wire::Builder::standard_by(2, addr(payer), Amount::mei(1), time).unwrap();
    tx.push_action(wire::typed(AssetCreate {
        metadata: metadata.clone(),
        protocol_cost: Amount::mei(cost),
    }))
    .unwrap();
    tx.fill_sign_account(payer, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

fn verify(verifier: &Account, payer: Address, issuer: Address, expected: u64) -> TxRef {
    let policy = hacash_params::address_policy();
    let fitsh = format!(
        r#"
        var serial = u64_to_fold64(15)
        assert asset_meta_require(asset_meta(serial), 16 as u64, 1000 as u64, {})
        assert balance_fungible({}, u64_to_fold64(1)) == (9800000000 as u64)
        assert balance_fungible({}, serial) == (0 as u64)
        assert balance_fungible({}, serial) == ({} as u64)
        return 0
    "#,
        issuer.to_readable(),
        payer.to_readable(),
        payer.to_readable(),
        issuer.to_readable(),
        expected
    );
    let ir = vm::lang::lang_to_ircode(&fitsh, &policy).unwrap();
    let action = wire::main_call(vm::ir::convert_ir_to_bytecode(&ir).unwrap()).unwrap();
    let mut tx =
        wire::Builder::standard_by(3, addr(verifier), Amount::zhu(10_000), wire::curtimes())
            .unwrap();
    tx.set_gas_max(64).unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(verifier, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn height_ten_issue_serial_fifteen_and_confirm_distribution_in_next_block() {
    let [payer, issuer, verifier] = ["issue payer", "new issuer", "distribution verifier"]
        .map(|s| Account::create_by_password(s).unwrap());
    let (a, b, v) = (addr(&payer), addr(&issuer), addr(&verifier));
    let (node, pool) = minter::open_unseeded_node(a).unwrap();
    for _ in 0..9 {
        minter::mine(&node, &pool, v).unwrap();
    }
    let now = wire::curtimes();
    let reject = |tx: &TxRef, reason: &str| {
        let before = node.reader().head().unwrap();
        let message = sealed::submit(&node, v, 1, std::slice::from_ref(tx)).unwrap_err();
        assert!(message.contains(reason), "{message}, expected {reason}");
        assert_eq!(before, node.reader().head().unwrap());
        node.reader()
            .read_canonical(|_, state| {
                assert!(CoreStateRead::wrap(state).tx_exist(&tx.id())?.is_none());
                Ok(())
            })
            .unwrap();
    };
    for (serial, fee, reason) in [
        (4, 1, "serial cannot be less than 5"),
        (16, 1, "asset serial overflow"),
        (15, 0, "Protocol fee must be"),
        (15, 2, "Protocol fee must be"),
    ] {
        reject(&issue(&payer, b, serial, fee, now).1, reason);
    }
    let (meta, tx) = issue(&payer, b, 15, 1, now - 1);
    let mut bad = meta.clone();
    bad.decimal = Uint1::from(17);
    reject(&register(&payer, &bad, 1, now), "decimal cannot exceed 16");
    let mut empty = meta.clone();
    empty.supply = Fold64::from(0).unwrap();
    reject(
        &register(&payer, &empty, 1, now),
        "supply must be greater than zero",
    );
    let mine = |tx: &TxRef, h: u64| {
        pool.submit_transaction(tx, minter::SubmissionMode::LocalOnly, wire::curtimes())
            .unwrap();
        minter::mine(&node, &pool, v).unwrap();
        node.reader()
            .read_canonical(|head, state| {
                assert_eq!(head.tip().height, h);
                assert_eq!(
                    CoreStateRead::wrap(state)
                        .tx_exist(&tx.id())?
                        .unwrap()
                        .uint(),
                    h
                );
                Ok(())
            })
            .unwrap();
    };
    mine(&tx, 10);
    let check = || {
        node.reader()
            .read_canonical(|_, state| {
                let mint = MintStateRead::wrap(state);
                let total = mint.get_mint_total()?;
                assert_eq!(total.created_asset.uint(), 1);
                assert_eq!(total.asset_issue_burn_238.uint(), 10_000_000_000);
                assert_eq!(mint.asset(&meta.serial)?.as_ref(), Some(&meta));
                assert!(mint.asset(&Fold64::from(16)?)?.is_none());
                assert_eq!(mint.balance_hac(&a)?, Amount::mei(98));
                assert!(mint.balance(&a)?.unwrap().asset(meta.serial).is_none());
                assert_eq!(
                    mint.balance(&b)?
                        .unwrap()
                        .asset_must(meta.serial)?
                        .amount
                        .uint(),
                    1_000
                );
                Ok(())
            })
            .unwrap()
    };
    check();
    reject(
        &issue(&payer, b, 15, 1, now).1,
        "Asset serial 15 already exists",
    );
    reject(&verify(&verifier, a, b, 1_001), "ThrowAbort(652)");
    mine(&verify(&verifier, a, b, 1_000), 11);
    check();
}
