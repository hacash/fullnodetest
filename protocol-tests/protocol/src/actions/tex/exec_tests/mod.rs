mod conditions;
mod settlement;

use super::*;
use base::context::TestContext;
use base::corestate::{asset_add, hac_add, hacd_add, sat_add, CoreState, DIAMOND_STATUS_NORMAL};
use base::upgrade::UpgradeFlags;
use base::{ActOut, ActionExec};
use field::{
    AddrOrPtr, BlockHeight, DiamondName, DiamondNameListMax200, DiamondSto, Fold64, Inscripts,
};

fn privkey(n: u8) -> Address {
    let mut b = [0u8; 21];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn hacd_name(i: usize) -> DiamondName {
    const ALPHA: &[u8; 16] = b"WTYUIAHXVMEKBSZN";
    let mut raw = [b'W'; 6];
    let mut n = i;
    for slot in (0..6).rev() {
        raw[slot] = ALPHA[n % 16];
        n /= 16;
    }
    DiamondName::from(raw)
}

fn ctx_with(main: &Address, fund: u64) -> TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut table = base::params::ParamTable::new();
    table.put(ProtocolParams::default()).unwrap();
    ctx.params = table;
    // Mainnet flags: the diamond-form mask is bit 0 (params value 1).
    ctx.env.flags = UpgradeFlags(1);
    ctx.env.height = 1;
    ctx.env.tx.main = *main;
    if fund > 0 {
        hac_add(ctx.layer(), main, &field::Amount::zhu(fund)).unwrap();
    }
    ctx
}

fn balance(ctx: &mut TestContext, addr: &Address) -> field::Balance {
    CoreState::wrap(ctx.layer())
        .balance(addr)
        .unwrap()
        .unwrap_or_default()
}

fn zhu(v: u64) -> TexCell {
    TexCell::ZhuPay {
        haczhu: Fold64::from(v).unwrap(),
    }
}

fn run_bundle(ctx: &mut TestContext, cells: Vec<TexCell>, signer: &sys::Account) -> Ret<ActOut> {
    let addr = Address::from(*signer.address());
    let action = TexCellExecute::create_signed(addr, cells, signer).unwrap();
    action.execute(ctx)
}

/// ZhuPay/ZhuGet escrow through the composite record: the coins VANISH
/// into the escrow (nothing ever sits on the settlement address) and a
/// cancelling pair leaves the segment settleable.
#[test]
fn escrow_zhu_cells_vanish_and_settle() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(10)).unwrap();

    run_bundle(
        &mut ctx,
        vec![
            zhu(4),
            TexCell::ZhuGet {
                haczhu: Fold64::from(4).unwrap(),
            },
        ],
        &maker,
    )
    .unwrap();
    assert_eq!(
        balance(&mut ctx, &maker_addr).hacash,
        field::Amount::zhu(10)
    );
    assert_eq!(
        balance(&mut ctx, &crate::params::SETTLEMENT_ADDR).hacash,
        field::Amount::zero()
    );

    // An uncancelled residual fails the settlement check.
    run_bundle(&mut ctx, vec![zhu(3)], &maker).unwrap();
    assert_eq!(balance(&mut ctx, &maker_addr).hacash, field::Amount::zhu(7));
    let table = ctx.tex_ledger_mut_top().unwrap();
    assert_eq!(table.zhu, 3);
    let _ = table;

    // Overspend: the escrow debit reverts the whole bundle.
    let e = run_bundle(&mut ctx, vec![zhu(100)], &maker).unwrap_err();
    assert!(e.msg.contains("insufficient"), "{}", e.msg);
}

/// Sat escrow cells mirror zhu over the satoshi segment.
#[test]
fn escrow_sat_cells() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let mut ctx = ctx_with(&main, 0);
    sat_add(ctx.layer(), &maker_addr, &field::Satoshi::from(10)).unwrap();

    let cells = vec![
        TexCell::SatPay {
            satnum: Fold64::from(4).unwrap(),
        },
        TexCell::SatGet {
            satnum: Fold64::from(4).unwrap(),
        },
    ];
    run_bundle(&mut ctx, cells, &maker).unwrap();
    assert_eq!(balance(&mut ctx, &maker_addr).satoshi.uint(), 10);
}

/// Directed cells: pay pins the target by the authorizer's signature
/// (main ptr 0 or static), get pins the source to the tx main; the
/// endpoint guard rejects the settlement address, unknown-privkey
/// system addresses, the authorizer itself, and non-privkey versions.
#[test]
fn directed_cells_move_and_guard() {
    let main = privkey(1);
    let maker = sys::Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let maker_addr = Address::from(*maker.address());
    let peer = privkey(4);
    let mut ctx = ctx_with(&main, 0);
    hac_add(ctx.layer(), &maker_addr, &field::Amount::zhu(100)).unwrap();

    // Static target: maker pays the peer.
    run_bundle(
        &mut ctx,
        vec![TexCell::DirectedZhuPay {
            to: AddrOrPtr::Addr(peer),
            haczhu: Fold64::from(30).unwrap(),
        }],
        &maker,
    )
    .unwrap();
    assert_eq!(balance(&mut ctx, &peer).hacash, field::Amount::zhu(30));
    assert_eq!(
        balance(&mut ctx, &maker_addr).hacash,
        field::Amount::zhu(70)
    );

    // A free pointer target is rejected (the executor could redirect).
    let e = run_bundle(
        &mut ctx,
        vec![TexCell::DirectedZhuPay {
            to: AddrOrPtr::from_ptr(1),
            haczhu: Fold64::from(1).unwrap(),
        }],
        &maker,
    )
    .unwrap_err();
    assert!(e.msg.contains("not a free pointer"), "{}", e.msg);

    // The settlement address and the blackhole are refused endpoints.
    for system in [crate::params::SETTLEMENT_ADDR, Address::from([0u8; 21])] {
        let e = run_bundle(
            &mut ctx,
            vec![TexCell::DirectedZhuPay {
                to: AddrOrPtr::Addr(system),
                haczhu: Fold64::from(1).unwrap(),
            }],
            &maker,
        )
        .unwrap_err();
        assert!(
            e.msg.contains("settlement address") || e.msg.contains("system address"),
            "{}",
            e.msg
        );
    }

    // A directed GET source must be the tx main (Ptr 0): a static
    // bystander or another pointer is refused before any move.
    for from in [AddrOrPtr::Addr(peer), AddrOrPtr::from_ptr(1)] {
        let e = run_bundle(
            &mut ctx,
            vec![TexCell::DirectedZhuGet {
                from,
                haczhu: Fold64::from(1).unwrap(),
            }],
            &maker,
        )
        .unwrap_err();
        assert!(e.msg.contains("must be the transaction main"), "{}", e.msg);
    }

    // Ptr(0) sources the tx main: the main pays the maker 5.
    hac_add(ctx.layer(), &main, &field::Amount::zhu(20)).unwrap();
    ctx.env.tx.addrs = vec![main];
    run_bundle(
        &mut ctx,
        vec![TexCell::DirectedZhuGet {
            from: AddrOrPtr::Ptr(0),
            haczhu: Fold64::from(5).unwrap(),
        }],
        &maker,
    )
    .unwrap();
    assert_eq!(balance(&mut ctx, &main).hacash, field::Amount::zhu(15));
    assert_eq!(
        balance(&mut ctx, &maker_addr).hacash,
        field::Amount::zhu(75)
    );
}
