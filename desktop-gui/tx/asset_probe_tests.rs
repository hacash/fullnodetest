//! Test-only capability probes. These SDK actions are intentionally outside
//! the desktop's P2/T12 signing whitelist. No node service or user data is used.

use base::corestate::{
    BaseTotal, CoreState, CoreStateRead, DIAMOND_STATUS_NORMAL, diamond_owned_push_one, hac_add,
    hacd_add, sat_add,
};
use base::types::{TxProtocol, TxSign};
use devchain::configured::{DevConfig, mine, open_chain};
use engine::memstore::MemStorage;
use field::{
    AddrOrPtr, Address, Amount, Balance, BlockHeight, ChainIDList, Decode, DiamondName,
    DiamondNameListMax200, DiamondNumber, DiamondOwnedForm, DiamondSto, Inscripts, Satoshi, Uint1,
    Uint4,
};
use protocol::guard::ChainAllow;
use protocol::transfer::{
    TransferHacFrom, TransferHacFromTo, TransferHacTo, TransferHacdFrom, TransferHacdFromTo,
    TransferHacdSingleTo, TransferHacdTo, TransferSatFrom, TransferSatFromTo, TransferSatTo,
};
use sdk::{SdkAction, TxSpec, build_transaction, sign_transaction};

use super::{ChainProfile, DEVKIT_TEST_CHAIN_ID};
use crate::wallet::tx::review::review_for_history;

const X: u8 = 31;
const Y: u8 = 32;
const Z: u8 = 33;

fn account(seed: u8) -> sys::Account {
    sys::Account::create_by_secret_key_value([seed; 32]).unwrap()
}
fn address(seed: u8) -> Address {
    Address::from(*account(seed).address())
}
fn endpoint(seed: u8) -> AddrOrPtr {
    AddrOrPtr::Addr(address(seed))
}
fn diamonds() -> DiamondNameListMax200 {
    DiamondNameListMax200::from_readable("WTYUIA,HYXYHY").unwrap()
}
fn fee() -> Amount {
    Amount::from("0.001").unwrap()
}
fn fixture(x_hac: Amount, z_hac: Option<Amount>, second_status: Uint1) -> devchain::Chain {
    let mut config = DevConfig::new(sdk::mainnet_address_policy()).unwrap();
    config
        .preset(|rows| {
            hac_add(rows, &address(X), &x_hac)?;
            hac_add(rows, &address(Y), &Amount::mei(1))?;
            if let Some(funds) = z_hac {
                hac_add(rows, &address(Z), &funds)?;
            }
            sat_add(rows, &address(Y), &Satoshi::from(100_000))?;
            hacd_add(rows, &address(Y), &DiamondNumber::from(2))?;
            for (index, name) in diamonds().as_list().iter().enumerate() {
                CoreState::wrap(rows).diamond_set(
                    name,
                    &DiamondSto {
                        status: if index == 0 {
                            DIAMOND_STATUS_NORMAL
                        } else {
                            second_status
                        },
                        address: address(Y),
                        prev_engraved_height: BlockHeight::from(0),
                        inscripts: Inscripts::default(),
                    },
                );
                diamond_owned_push_one(rows, &address(Y), name)?;
            }
            Ok(())
        })
        .unwrap();
    open_chain(config, MemStorage::new()).unwrap()
}

fn signed_wire(main: u8, actions: Vec<SdkAction>, signer_order: &[u8]) -> Vec<u8> {
    let guard = SdkAction::ChainAllow(ChainAllow::new(
        ChainIDList::from(vec![Uint4::from(DEVKIT_TEST_CHAIN_ID)]).unwrap(),
    ));
    let mut guarded = vec![guard];
    guarded.extend(actions);
    let unsigned = build_transaction(
        &TxSpec::new(2, address(main), fee(), 1, 0, guarded),
        sdk::mainnet_address_policy().context(),
    )
    .unwrap();
    let mut draft = unsigned.clone();
    for (index, seed) in signer_order.iter().enumerate() {
        draft = sign_transaction(
            &draft,
            &[&account(*seed)],
            sdk::mainnet_address_policy().context(),
        )
        .unwrap();
        assert_eq!(draft.signs().len(), index + 1);
        assert_eq!(
            draft
                .verify_signature(&sdk::mainnet_address_policy())
                .is_ok(),
            index + 1 == signer_order.len()
        );
        assert_eq!(draft.id(), unsigned.id());
        assert_eq!(draft.hash(), unsigned.hash());
    }
    let signed = sdk::txbuild::encode_transaction(&draft);
    // These are independent protocol probes; the actual P2 wallet must
    // still reject them and cannot offer a generic signing bypass.
    assert!(review_for_history(&ChainProfile::devkit_test(), &signed).is_err());
    signed
}

fn decoded(wire: &[u8]) -> devchain::TxRef {
    let (tx, consumed) =
        devchain::Transaction::decode(wire, sdk::mainnet_address_policy().context()).unwrap();
    assert_eq!(consumed, wire.len());
    tx.verify_signature(&sdk::mainnet_address_policy()).unwrap();
    devchain::TxRef::from_transaction(tx, sdk::mainnet_address_policy().context()).unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct Holdings {
    balances: [Balance; 3],
    named: Vec<DiamondSto>,
    owned: [Option<DiamondOwnedForm>; 3],
    total: Option<BaseTotal>,
}

fn holdings(chain: &devchain::Chain) -> Holdings {
    chain
        .reader()
        .with_head_state(|_, state| {
            let core = CoreStateRead::wrap(state);
            Ok(Holdings {
                balances: [
                    core.balance(&address(X))?.unwrap_or_default(),
                    core.balance(&address(Y))?.unwrap_or_default(),
                    core.balance(&address(Z))?.unwrap_or_default(),
                ],
                named: diamonds()
                    .as_list()
                    .iter()
                    .map(|name| {
                        core.diamond(name)
                            .map(|entry| entry.expect("seeded diamond"))
                    })
                    .collect::<sys::Ret<Vec<_>>>()?,
                owned: [
                    core.diamond_owned(&address(X))?,
                    core.diamond_owned(&address(Y))?,
                    core.diamond_owned(&address(Z))?,
                ],
                total: core.base_total()?,
            })
        })
        .unwrap()
        .result
}

fn swap_actions(main: u8) -> Vec<SdkAction> {
    let amount = Amount::from("1.25").unwrap();
    match main {
        X => vec![
            SdkAction::TransferHacTo(TransferHacTo {
                to: endpoint(Y),
                hacash: amount,
            }),
            SdkAction::TransferHacdFrom(TransferHacdFrom {
                from: endpoint(Y),
                diamonds: diamonds(),
            }),
        ],
        Y => vec![
            SdkAction::TransferHacFrom(TransferHacFrom {
                from: endpoint(X),
                hacash: amount,
            }),
            SdkAction::TransferHacdTo(TransferHacdTo {
                to: endpoint(X),
                diamonds: diamonds(),
            }),
        ],
        Z => vec![
            SdkAction::TransferHacFromTo(TransferHacFromTo {
                from: endpoint(X),
                to: endpoint(Y),
                hacash: amount,
            }),
            SdkAction::TransferHacdFromTo(TransferHacdFromTo {
                from: endpoint(Y),
                to: endpoint(X),
                diamonds: diamonds(),
            }),
        ],
        _ => unreachable!(),
    }
}

#[test]
fn devkit_atomic_hac_hacd_all_fee_roles_and_signature_orders() {
    for (main, signers) in [
        (X, vec![Y, X]),
        (X, vec![X, Y]),
        (Y, vec![X, Y]),
        (Y, vec![Y, X]),
        (Z, vec![X, Z, Y]),
        (Z, vec![Y, X, Z]),
    ] {
        let mut chain = fixture(Amount::mei(10), Some(Amount::mei(1)), DIAMOND_STATUS_NORMAL);
        let wire = signed_wire(main, swap_actions(main), &signers);
        let tx = decoded(&wire);
        let tx_id = tx.id();
        let block = mine(&mut chain, [tx]).unwrap();
        assert!(block.block().txs.iter().any(|tx| tx.id() == tx_id));
        let state = holdings(&chain);
        for (index, (seed, expected)) in
            [(X, "8.75"), (Y, "2.25"), (Z, "1")].into_iter().enumerate()
        {
            let expected = Amount::from(expected).unwrap();
            let expected = if seed == main {
                expected.sub_mode_u128(&fee()).unwrap()
            } else {
                expected
            };
            assert_eq!(state.balances[index].hacash, expected);
        }
        assert_eq!(state.balances[0].diamond.to_diamond().unwrap().uint(), 2);
        assert_eq!(state.balances[1].diamond.to_diamond().unwrap().uint(), 0);
        assert!(state.named.iter().all(|item| item.address == address(X)));
        assert_eq!(
            state.owned[0].as_ref().unwrap().readable(),
            diamonds().readable()
        );
        assert!(state.owned[1].is_none());
        assert_eq!(
            state.total.unwrap().tx_fee_pay_total_238.uint(),
            fee().to_238_u64().unwrap() as u128
        );
    }
}

#[test]
fn devkit_atomic_hac_hacd_rolls_back_late_failures() {
    // The first HAC transfer succeeds before the second diamond
    // fails the batch status check. In the other cases both legs
    // execute but the final debit of the designated fee payer fails.
    for (main, x_funds, z_funds, status, signers) in [
        (X, "10", Some("1"), Uint1::from(2), vec![X, Y]),
        (X, "1.25", Some("1"), DIAMOND_STATUS_NORMAL, vec![Y, X]),
        (Z, "10", None, DIAMOND_STATUS_NORMAL, vec![X, Z, Y]),
    ] {
        let mut chain = fixture(
            Amount::from(x_funds).unwrap(),
            z_funds.map(|s| Amount::from(s).unwrap()),
            status,
        );
        let head = chain.head().unwrap();
        let original = holdings(&chain);
        let wire = signed_wire(main, swap_actions(main), &signers);
        let tx = decoded(&wire);
        let tx_id = tx.id();
        let Err(error) = mine(&mut chain, [tx]) else {
            panic!("invalid swap must be rejected without a committed block")
        };
        assert!(
            error.msg.contains(if status == DIAMOND_STATUS_NORMAL {
                "insufficient"
            } else {
                "unknown status 2"
            }),
            "{}",
            error.msg
        );
        assert_eq!(chain.head().unwrap(), head);
        assert_eq!(holdings(&chain), original);
        assert!(
            chain
                .reader()
                .with_head_state(|_, state| CoreStateRead::wrap(state).tx_exist(&tx_id))
                .unwrap()
                .result
                .is_none()
        );
    }
}

#[test]
fn devkit_basic_hacd_and_sat_transfer_variants_execute_but_p2_rejects() {
    for (main, action, signers, diamond_count, sat_count) in [
        (
            Y,
            SdkAction::TransferHacdSingleTo(TransferHacdSingleTo {
                diamond: diamonds().as_list()[0],
                to: endpoint(X),
            }),
            vec![Y],
            1,
            0,
        ),
        (
            Y,
            SdkAction::TransferHacdTo(TransferHacdTo {
                to: endpoint(X),
                diamonds: diamonds(),
            }),
            vec![Y],
            2,
            0,
        ),
        (
            X,
            SdkAction::TransferHacdFrom(TransferHacdFrom {
                from: endpoint(Y),
                diamonds: diamonds(),
            }),
            vec![Y, X],
            2,
            0,
        ),
        (
            Z,
            SdkAction::TransferHacdFromTo(TransferHacdFromTo {
                from: endpoint(Y),
                to: endpoint(X),
                diamonds: diamonds(),
            }),
            vec![Y, Z],
            2,
            0,
        ),
        (
            Y,
            SdkAction::TransferSatTo(TransferSatTo {
                to: endpoint(X),
                satoshi: Satoshi::from(12_345),
            }),
            vec![Y],
            0,
            12_345,
        ),
        (
            X,
            SdkAction::TransferSatFrom(TransferSatFrom {
                from: endpoint(Y),
                satoshi: Satoshi::from(12_345),
            }),
            vec![Y, X],
            0,
            12_345,
        ),
        (
            Z,
            SdkAction::TransferSatFromTo(TransferSatFromTo {
                from: endpoint(Y),
                to: endpoint(X),
                satoshi: Satoshi::from(12_345),
            }),
            vec![Y, Z],
            0,
            12_345,
        ),
    ] {
        let mut chain = fixture(Amount::mei(10), Some(Amount::mei(1)), DIAMOND_STATUS_NORMAL);
        let wire = signed_wire(main, vec![action], &signers);
        mine(&mut chain, [decoded(&wire)]).unwrap();
        let state = holdings(&chain);
        assert_eq!(
            state.balances[0].diamond.to_diamond().unwrap().uint(),
            diamond_count
        );
        assert_eq!(
            state.balances[1].diamond.to_diamond().unwrap().uint(),
            2 - diamond_count
        );
        assert_eq!(state.balances[0].satoshi.to_satoshi().uint(), sat_count);
        assert_eq!(
            state.balances[1].satoshi.to_satoshi().uint(),
            100_000 - sat_count
        );
        for (index, item) in state.named.iter().enumerate() {
            assert_eq!(
                item.address,
                address(if (index as u32) < diamond_count { X } else { Y })
            );
        }
        assert_eq!(
            state.owned[0]
                .as_ref()
                .map(|owned| owned.names.length())
                .unwrap_or_default(),
            diamond_count as usize * DiamondName::SIZE
        );
    }
}
