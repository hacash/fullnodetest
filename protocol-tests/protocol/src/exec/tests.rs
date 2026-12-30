use super::admission::{check_tex_repeat_caps, check_tex_repeat_gas, check_tex_repeat_window};
use base::action::RepeatShape;
use base::corestate::{hac_add, CoreState};

use super::*;
use base::context::TestContext;
use base::corestate::{total_add_u12, with_base_total};
use base::tx_view::GasMeter;
use field::Address;

fn privkey(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0u8;
    bytes[1] = n;
    Address::from(bytes)
}

fn params() -> ProtocolParams {
    ProtocolParams::default()
}

/// A context prepped with the param section, an unstarted meter and a
/// funded main (the shape the flow tests drive). Funding rides the
/// composite hac_add leg (old-layout balance record).
fn prepared_ctx<'a>(fund: &[(&'a Address, u64)]) -> TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut table = base::params::ParamTable::new();
    table.put(params()).unwrap();
    ctx.params = table;
    ctx.gas = GasMeter::unstarted();
    for (addr, zhu) in fund {
        hac_add(ctx.layer(), addr, &Amount::zhu(*zhu)).unwrap();
    }
    ctx
}

/// Accounting slots: checked adds, overflow faults, tx-exist marks —
/// through the old BaseTotal record.
#[test]
fn totals_and_tx_exist() {
    let mut ctx = prepared_ctx(&[]);
    {
        let mut state = CoreState::wrap(ctx.layer());
        with_base_total(&mut state, |total| {
            total_add_u12(&mut total.tx_fee_pay_total_238, 5, "pay")?;
            total_add_u12(&mut total.tx_fee_pay_total_238, 7, "pay")
        })
        .unwrap();
        let r = with_base_total(&mut state, |total| {
            total_add_u12(&mut total.tx_fee_got_total_238, u128::MAX, "got")
        });
        assert!(r.is_err(), "Uint12 range guard");
    }
    let totals = totals_of(&mut ctx).unwrap();
    assert_eq!(totals[0], 12, "pay total accumulated");
    assert_eq!(totals[1], 0, "absent slot reads 0");

    let h = Hash::from(sys::calculate_hash(b"exec-tx"));
    assert_eq!(tx_exist(&mut ctx, &h).unwrap(), None);
    mark_tx_exist(&mut ctx, &h, 77_777).unwrap();
    assert_eq!(tx_exist(&mut ctx, &h).unwrap(), Some(77_777));

    // The tx-exist record sits at the OLD layout `[0x0a] ‖ hash`.
    let mut key = Vec::with_capacity(1 + Hash::SIZE);
    key.push(0x0a);
    key.extend_from_slice(h.as_array());
    let raw = ctx.layer().get(&key).unwrap().expect("record at 0x0a");
    let (height, used) = <field::BlockHeight as field::Decode<()>>::decode(&raw, ()).unwrap();
    assert_eq!(used, raw.len());
    assert_eq!(height.uint(), 77_777);
}

/// The repeat caps (tx-wide sums; per-action rules live in tex.rs).
#[test]
fn tex_repeat_tx_caps() {
    let p = params();
    let shape = |repeats: u32, cells: u32| Some(RepeatShape { repeats, cells });
    let other = None;

    check_tex_repeat_caps(&p, &[shape(100, 5), shape(100, 5)]).unwrap();
    assert!(check_tex_repeat_caps(&p, &[shape(101, 5), shape(101, 5)]).is_err());
    assert!(check_tex_repeat_caps(&p, &[shape(100, 6), shape(100, 6)]).is_err());
    // Kind-22 actions count 1 each and their cells never count.
    let kind22: Vec<_> = (0..200).map(|_| other).collect();
    check_tex_repeat_caps(&p, &kind22).unwrap();
    // Mixed counting: others count 1, the repeat counts its times.
    let mut mixed: Vec<_> = (0..150).map(|_| other).collect();
    mixed.push(shape(60, 1));
    assert!(check_tex_repeat_caps(&p, &mixed).is_err());
    mixed.pop();
    mixed.push(shape(50, 1));
    check_tex_repeat_caps(&p, &mixed).unwrap();
}

/// The TEX repeat window and gas rules (window [800000, 802500)).
#[test]
fn tex_repeat_window_and_gas() {
    let p = params();
    let mut env = Env::new(crate::test_policy());
    env.height = 800_500;
    let e = check_tex_repeat_window(&env, &p, true).unwrap_err();
    assert!(e.msg.contains("refused on [800000, 802500)"), "{}", e.msg);
    env.height = 799_999;
    check_tex_repeat_window(&env, &p, true).unwrap();
    env.height = 802_500;
    check_tex_repeat_window(&env, &p, true).unwrap();
    env.height = 802_499;
    assert!(check_tex_repeat_window(&env, &p, true).is_err());
    // No repeats: window never checked.
    env.height = 800_500;
    check_tex_repeat_window(&env, &p, false).unwrap();

    // Repeat requires gas_max > 0.
    let e = check_tex_repeat_gas(Some(0), &p, TX_TYPE_3, true).unwrap_err();
    assert!(e.msg.contains("requires gas_max > 0"), "{}", e.msg);
    let budget = p.decode_gas_budget(99);
    check_tex_repeat_gas(Some(99), &p, TX_TYPE_3, true).unwrap();
    assert!(budget > 0);
    // No repeats: skipped even with gas_max 0.
    check_tex_repeat_gas(Some(0), &p, TX_TYPE_3, false).unwrap();
}

/// Privkey helper sanity for the flow tests.
#[test]
fn privkey_shape() {
    assert!(crate::test_policy().is_signer(&privkey(9)));
    let ctx = prepared_ctx(&[]);
    let _ = &ctx;
}
