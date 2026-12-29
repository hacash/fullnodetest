//! Run signed TEX through the same read-only trial as local pool admission.
use base::CoreStateRead;
use engine::TrialOutcome;
use field::{Address, Amount, BlockHeight, Encode, Fold64};
use fullnodetest::{
    minter::{
        self,
        mainnet::{MainnetAction, TxRef},
    },
    wire::{Builder, curtimes, typed},
};
use protocol::tex::{TexCell, TexCellExecute, TexCellRepeat};
use sys::Account;

fn maker() -> Account {
    Account::create_by_password("123457").unwrap()
}
fn pay(n: u64) -> TexCell {
    TexCell::ZhuPay {
        haczhu: Fold64::from(n).unwrap(),
    }
}
fn get(n: u64) -> TexCell {
    TexCell::ZhuGet {
        haczhu: Fold64::from(n).unwrap(),
    }
}
fn sign(cells: Vec<TexCell>) -> TexCellExecute {
    let a = maker();
    TexCellExecute::create_signed(Address::from(*a.address()), cells, &a).unwrap()
}
fn repeat(bundle: &TexCellExecute, n: u16) -> MainnetAction {
    typed(TexCellRepeat::from_signed(bundle, n).unwrap())
}

fn trial(actions: Vec<MainnetAction>, gas: u8) -> Result<(), String> {
    let a = maker();
    let main = Address::from(*a.address());
    let (node, pool) = minter::open_node(main).unwrap();
    let now = curtimes();
    let mut builder =
        Builder::standard_by(3, main, Amount::from("1:248").unwrap(), now - 1).unwrap();
    builder.set_gas_max(gas).unwrap();
    for action in actions {
        builder.push_action(action).unwrap();
    }
    builder
        .fill_sign_account(&a, &test_address_policy())
        .unwrap();
    let tx = TxRef::from_transaction(builder.build(), test_address_policy().context()).unwrap();
    let snapshot = || {
        node.reader()
            .read_canonical(|head, state| {
                let core = CoreStateRead::wrap(state);
                Ok((
                    head.tip().height,
                    core.balance(&main)?.unwrap().encode(),
                    core.tx_exist(&tx.id())?.map(|n| n.uint()),
                ))
            })
            .unwrap()
    };
    let before = snapshot();
    assert_eq!(before.2, None);
    let result = match pool.preflight(&tx, now) {
        Ok(at) => match at.result {
            TrialOutcome::Applied(_) => Ok(()),
            TrialOutcome::Rejected(err) => Err(err.to_string()),
        },
        Err(err) => Err(err.to_string()),
    };
    assert_eq!(snapshot(), before, "preflight must discard all writes");
    result
}

#[test]
fn signed_tex_preflight_handles_balanced_unbalanced_and_expired_bundles_read_only() {
    trial(
        vec![typed(sign(vec![pay(100)])), typed(sign(vec![get(100)]))],
        0,
    )
    .unwrap();
    assert!(trial(vec![typed(sign(vec![pay(100)]))], 0).is_err());
    let expired = TexCell::CondHeightAtMost {
        height: BlockHeight::from(0),
    };
    assert!(trial(vec![typed(sign(vec![expired]))], 0).is_err());
    let mut bad = sign(vec![pay(10), get(10)]);
    bad.sign = field::Sign::default();
    assert!(trial(vec![typed(bad)], 0).is_err());
}

#[test]
fn tex_repeat_matches_fifty_flat_copies_through_the_full_pipeline() {
    let maker = sign(vec![pay(100)]);
    let taker = sign(vec![get(5000)]);
    trial(vec![repeat(&maker, 50), typed(taker.clone())], 6).unwrap();
    let mut flat: Vec<_> = (0..50).map(|_| typed(maker.clone())).collect();
    flat.push(typed(taker));
    trial(flat, 6).unwrap();
}

#[test]
fn tex_repeat_over_tx_action_cap_is_rejected_in_precheck() {
    let bundle = sign(vec![pay(1)]);
    let err = trial(
        (0..3).map(|_| repeat(&bundle, 70)).collect(),
        hacash_params::TX_GAS_BUDGET_CAP_BYTE,
    )
    .unwrap_err();
    assert!(err.contains("expanded actions exceed limit"), "{err}");
}

#[test]
fn tex_repeat_with_zero_gas_max_is_rejected_in_precheck() {
    let bundle = sign(vec![pay(1), get(1)]);
    let err = trial(vec![repeat(&bundle, 2)], 0).unwrap_err();
    assert!(err.contains("gas"), "{err}");
    trial(vec![typed(bundle)], 0).unwrap();
}

fn account(key: u8) -> Account {
    Account::create_by_secret_key_value([key; 32]).unwrap()
}
fn address(a: &Account) -> Address {
    Address::from(*a.address())
}
fn guarded(a: &Account, cells: Vec<TexCell>) -> TexCellExecute {
    let mut guards = vec![
        TexCell::CondChainIdEq {
            chainid: field::Uint4::from(1),
        },
        TexCell::CondHeightAtLeast {
            height: BlockHeight::from(1),
        },
        TexCell::CondHeightAtMost {
            height: BlockHeight::from(7),
        },
    ];
    guards.extend(cells);
    TexCellExecute::create_signed(address(a), guards, a).unwrap()
}
fn asset(serial: u64, amount: u64) -> field::AssetAmt {
    field::AssetAmt {
        serial: Fold64::from(serial).unwrap(),
        amount: Fold64::from(amount).unwrap(),
    }
}
fn transfer_zhu(to: &Account, n: u64) -> MainnetAction {
    typed(protocol::transfer::TransferHacTo::new(
        address(to).into(),
        Amount::zhu(n),
    ))
}
fn transfer_asset(to: &Account, serial: u64, n: u64) -> MainnetAction {
    typed(protocol::transfer::TransferAssetTo::new(
        address(to).into(),
        asset(serial, n),
    ))
}

#[test]
fn repeated_maker_fill_with_escrow_funding_and_platform_fee_executes_atomically() {
    let (escrow, seller, fee) = (account(43), account(42), account(44));
    let fill = guarded(&seller, vec![pay(100), get(200)]);
    trial(
        vec![
            transfer_zhu(&seller, 200),
            transfer_zhu(&escrow, 400),
            transfer_zhu(&fee, 2),
            typed(guarded(&escrow, vec![pay(400)])),
            typed(fill.clone()),
            typed(fill),
            typed(guarded(&maker(), vec![get(200)])),
        ],
        1,
    )
    .unwrap();
}

#[test]
fn maker_buy_receives_gross_taker_quote_then_fee_and_clears_ledger() {
    let (escrow, seller, fee) = (account(53), account(52), account(54));
    let mut actions = vec![
        transfer_zhu(&escrow, 800_000),
        transfer_asset(&seller, 1001, 800),
        typed(guarded(&escrow, vec![pay(800_000)])),
    ];
    let fill = guarded(
        &seller,
        vec![
            TexCell::AssetPay {
                asset: asset(1001, 10),
            },
            get(10_000),
        ],
    );
    actions.extend((0..80).map(|_| typed(fill.clone())));
    actions.push(typed(guarded(
        &maker(),
        vec![TexCell::AssetGet {
            asset: asset(1001, 800),
        }],
    )));
    actions.push(transfer_asset(&fee, 1001, 1));
    trial(actions, hacash_params::TX_GAS_BUDGET_CAP_BYTE).unwrap();
}

#[test]
fn preflight_named_diamonds_and_maximum_group() {
    let buyer = account(56);
    for count in [1u32, 200] {
        let names = (101..101 + u64::from(count))
            .map(|n| fullnodetest::testing::diamonds::by_number(n).unwrap())
            .collect::<String>();
        let diamonds = field::DiamondNameListMax200::from_readable(&names).unwrap();
        let price = 1_000_000;
        trial(
            vec![
                transfer_zhu(&buyer, price),
                typed(guarded(
                    &maker(),
                    vec![TexCell::DiaPay { diamonds }, get(price)],
                )),
                typed(guarded(
                    &buyer,
                    vec![pay(price), TexCell::DiaGet { dianum: count }],
                )),
                transfer_zhu(&account(57), 1),
            ],
            hacash_params::TX_GAS_BUDGET_CAP_BYTE,
        )
        .unwrap();
    }
}

#[test]
fn asset_pair_settles_in_both_directions_with_platform_fee() {
    for (base, quote) in [(1001, 1002), (1002, 1001)] {
        let counterparty = account(58);
        let ask = guarded(
            &maker(),
            vec![
                TexCell::AssetPay {
                    asset: asset(base, 10),
                },
                TexCell::AssetGet {
                    asset: asset(quote, 5),
                },
            ],
        );
        let bid = guarded(
            &counterparty,
            vec![
                TexCell::AssetPay {
                    asset: asset(quote, 500),
                },
                TexCell::AssetGet {
                    asset: asset(base, 1000),
                },
            ],
        );
        trial(
            vec![
                transfer_asset(&counterparty, quote, 500),
                repeat(&ask, 100),
                typed(bid),
                transfer_asset(&account(59), quote, 1),
            ],
            hacash_params::TX_GAS_BUDGET_CAP_BYTE,
        )
        .unwrap();
    }
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
