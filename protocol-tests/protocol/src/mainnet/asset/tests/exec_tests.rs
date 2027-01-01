use base::ActionExec;

use super::*;
use crate::mainnet::params::AssetRules;
use crate::mainnet::state::MintStateRead;
use crate::params::RewardTable;
use base::context::TestContext;
use base::corestate::asset_key;
use base::params::ParamTable;
use base::state::StateRead as _;
use base::tx_view::ExecMode;
use sys::codes;

fn stub_sign() -> field::Sign {
    field::Sign {
        publickey: field::Fixed::from([0u8; 33]),
        signature: field::Fixed::from([0u8; 64]),
    }
}

const TEST_ASSET_RULES: AssetRules = AssetRules {
    alive_height: 765_432,
    min_serial: 1025,
};

/// Table with fixture asset windows and a flat reward of 1 mei
/// at every height (the schedule collapses to 1 after 6.6M blocks;
/// the test height sits in the 1-mei range).
fn rules_table() -> ParamTable {
    let mut t = ParamTable::new();
    t.put(TEST_ASSET_RULES).unwrap();
    t.put(RewardTable {
        steps: vec![(0, 1)],
    })
    .unwrap();
    t
}

const HEIGHT: u64 = 1_000_000;

fn ctx_with(main: &Address) -> base::context::TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.params = rules_table();
    ctx.env.height = HEIGHT;
    ctx.env.tx.main = *main;
    ctx.sign = Some(stub_sign());
    ctx
}

/// Happy path at a legal height/serial/fee: registry write (raw
/// key bytes pinned), fee debit, totals.
#[test]
fn execute_registers_and_debits() {
    let main = addr(9);
    let mut ctx = ctx_with(&main);
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &main, &Amount::mei(50)).unwrap();

    let act = sample();
    let out = act
        .execute(&mut ctx)
        .unwrap_or_else(|e| panic!("create failed: {:?}", e));
    assert_eq!(out.gas as usize, Encode::size(&act));
    assert!(out.op.is_none());
    assert_eq!(
        MintStateRead::wrap(&ctx.state).balance_hac(&main).unwrap(),
        Amount::mei(49),
        "the reward-sized fee is burned"
    );
    let tt = MintStateRead::wrap(&ctx.state).get_mint_total().unwrap();
    assert_eq!(tt.created_asset.uint(), 1);
    assert_eq!(
        tt.asset_issue_burn_238.uint(),
        Amount::mei(1).to_238_u64().unwrap() as u128
    );

    // Byte-exact registry: key `0x11 ‖ Fold64(serial)`, value the
    // AssetSmelt codec image.
    let key = asset_key(&act.metadata.serial);
    assert_eq!(key[0], 0x11);
    let raw = ctx.state.get(&key).unwrap().expect("asset record");
    assert_eq!(&raw, &act.metadata.encode());

    // A second registration of the same serial fails.
    let e = act.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("already exists"), "got {:?}", e);
    assert_eq!(
        MintStateRead::wrap(&ctx.state)
            .get_mint_total()
            .unwrap()
            .created_asset
            .uint(),
        1,
        "no counter movement on failure"
    );
}

/// The window and rule rejections, in the old check order.
#[test]
fn execute_enforces_rules() {
    let main = addr(1);
    let mut ctx = ctx_with(&main);
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &main, &Amount::mei(50)).unwrap();

    // Before the alive height.
    ctx.env.height = TEST_ASSET_RULES.alive_height - 1;
    let e = sample().execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("has not yet begun"), "got {:?}", e);
    ctx.env.height = HEIGHT;

    // Serial below the mainnet floor.
    let low_serial = AssetCreate {
        metadata: AssetSmelt {
            serial: Fold64::from(1024).unwrap(),
            ..sample().metadata
        },
        ..sample()
    };
    let e = low_serial.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("serial cannot be less than"), "got {:?}", e);

    // Serial above the per-height cap (min + (height - alive)).
    let over_cap = TEST_ASSET_RULES.min_serial + (HEIGHT - TEST_ASSET_RULES.alive_height) + 1;
    let high_serial = AssetCreate {
        metadata: AssetSmelt {
            serial: Fold64::from(over_cap).unwrap(),
            ..sample().metadata
        },
        ..sample()
    };
    let e = high_serial.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("asset serial overflow"), "got {:?}", e);

    // Serial exactly at the per-height cap passes the window and
    // fails later on the FEE (order check).
    let at_cap = TEST_ASSET_RULES.min_serial + (HEIGHT - TEST_ASSET_RULES.alive_height);
    let boundary = AssetCreate {
        metadata: AssetSmelt {
            serial: Fold64::from(at_cap).unwrap(),
            ..sample().metadata
        },
        ..sample()
    };
    let e = AssetCreate {
        protocol_cost: Amount::mei(5),
        ..boundary
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert!(e.msg.contains("Protocol fee must be"), "got {:?}", e);

    // Zero supply / long texts / bad decimal / system issuer.
    let zero_supply = AssetCreate {
        metadata: AssetSmelt {
            supply: Fold64::from(0).unwrap(),
            ..sample().metadata
        },
        ..sample()
    };
    let e = zero_supply.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("supply must be greater"), "got {:?}", e);

    let long_ticket = AssetCreate {
        metadata: AssetSmelt {
            ticket: bytes_w1_of(&[b'a'; 11]),
            ..sample().metadata
        },
        ..sample()
    };
    let e = long_ticket.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("ticket length must be"), "got {:?}", e);

    let long_name = AssetCreate {
        metadata: AssetSmelt {
            name: bytes_w1_of(&[b'a'; 33]),
            ..sample().metadata
        },
        ..sample()
    };
    let e = long_name.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("name length must be"), "got {:?}", e);

    let wrong_decimal = AssetCreate {
        metadata: AssetSmelt {
            decimal: Uint1::from(17),
            ..sample().metadata
        },
        ..sample()
    };
    let e = wrong_decimal.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("decimal cannot exceed 16"), "got {:?}", e);

    let system_issuer = AssetCreate {
        metadata: AssetSmelt {
            issuer: Address::from([0u8; 21]),
            ..sample().metadata
        },
        ..sample()
    };
    let e = system_issuer.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("privakey unknown"), "got {:?}", e);

    // Zero protocol fee: the old hac_sub rejects a non-positive
    // amount even before the fee-equality rule could pass it.
    let free = AssetCreate {
        protocol_cost: Amount::zero(),
        ..sample()
    };
    let e = free.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("Protocol fee must be"),
        "the fee-equality rule fires before the debit: got {:?}",
        e
    );
}

/// Wrong fee (not the block reward) is rejected; the exact reward
/// number passes. Reward here is the flat 1 mei of the test table.
#[test]
fn execute_requires_reward_sized_fee() {
    let main = addr(2);
    let mut ctx = ctx_with(&main);
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &main, &Amount::mei(50)).unwrap();
    let wrong = AssetCreate {
        protocol_cost: Amount::mei(10),
        ..sample()
    };
    let e = wrong.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("Protocol fee must be 1"), "got {:?}", e);

    let right = AssetCreate {
        protocol_cost: Amount::mei(1),
        ..sample()
    };
    right.execute(&mut ctx).unwrap();
}

/// Fast sync (Sync mode) skips the windows, text rules and the
/// duplicate check — replay parity with the old `fast_sync` gate —
/// but the fee debit still applies.
#[test]
fn fast_sync_skips_windows_but_debits() {
    let main = addr(3);
    let mut ctx = ctx_with(&main);
    ctx.env.height = 1_000;
    ctx.env.mode = ExecMode::Sync;
    crate::mainnet::state::balance_hac_set(&mut ctx.state, &main, &Amount::mei(1_000)).unwrap();

    let weird = AssetCreate {
        metadata: AssetSmelt {
            serial: Fold64::from(1).unwrap(),
            supply: Fold64::from(0).unwrap(),
            decimal: Uint1::from(200),
            ticket: bytes_w1_of(&[0xff; 3]),
            name: bytes_w1_of(b"x"),
            issuer: Address::from([0u8; 21]),
        },
        protocol_cost: Amount::mei(777),
    };
    weird.execute(&mut ctx).unwrap();
    assert_eq!(
        MintStateRead::wrap(&ctx.state).balance_hac(&main).unwrap(),
        Amount::mei(1_000).sub_mode_u128(&Amount::mei(777)).unwrap()
    );
    let tt = MintStateRead::wrap(&ctx.state).get_mint_total().unwrap();
    assert_eq!(tt.created_asset.uint(), 1);
}

#[test]
fn insufficient_protocol_fee_balance_is_fault() {
    let main = addr(4);
    let mut ctx = ctx_with(&main);
    let poor = AssetCreate {
        protocol_cost: Amount::mei(1),
        ..sample()
    };
    let e = poor.execute(&mut ctx).unwrap_err();
    assert!(
        e.is_fault() && e.msg.contains("is insufficient"),
        "got {e:?}"
    );
}

/// A missing section (no `mint.asset_rules`) is
/// missing_param_section — values come from the table or nowhere.
#[test]
fn missing_rules_section_is_param_error() {
    let main = addr(5);
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.tx.main = main;
    ctx.sign = Some(stub_sign());
    let mut table = ParamTable::new();
    table
        .put(RewardTable {
            steps: vec![(0, 1)],
        })
        .unwrap();
    ctx.params = table;
    let e = sample().execute(&mut ctx).unwrap_err();
    assert!(e.is(codes::MISSING_PARAM_SECTION), "got {:?}", e);
}
