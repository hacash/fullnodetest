use super::*;
use crate::mainnet::state::with_mint_total;
use base::corestate::total_add_u8;

/// Clean: removes every inscription, resets the engrave height, pays
/// the average bid burn, and updates the clean/drop/live totals.
#[test]
fn clean_clears_and_counts() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    seed_diamond(
        &mut ctx,
        &name("WTYUIA"),
        &main,
        10,
        HEIGHT - 500,
        vec![insc(1, b"one"), insc(2, b"two")],
    );
    // Live count of 1 from an earlier push (simulated).
    with_mint_total(&mut MintState::wrap(&mut ctx.state), |t| {
        total_add_u8(&mut t.dia_insc_live_diamond, 1, "live")
    })
    .unwrap();

    let act = HacdInscClean {
        diamonds: DiamondNameListMax200::from(vec![name("WTYUIA")]).unwrap(),
        protocol_cost: Amount::mei(10),
    };
    let out = act.execute(&mut ctx).unwrap();
    assert_eq!(out.gas as usize, field::Encode::size(&act));
    let sto = diamond_of(&mut ctx, &name("WTYUIA"));
    assert_eq!(sto.inscripts.length(), 0);
    assert_eq!(
        sto.prev_engraved_height.uint(),
        0,
        "clean resets the height"
    );
    let tt = totals(&mut ctx);
    assert_eq!(tt.dia_insc_clean.uint(), 1);
    assert_eq!(tt.dia_insc_drop.uint(), 2);
    assert_eq!(tt.dia_insc_live_diamond.uint(), 0);
    assert_eq!(tt.diamond_insc_burn_238.uint(), 10 * 10_000_000_000);

    // A second clean fails: nothing left.
    let e = act.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("cannot find any inscriptions"), "got {e:?}");

    // Shortfall: with avg burn 5000 the clean costs 50 HAC; fee 1 HAC
    // fails.
    seed_diamond(
        &mut ctx,
        &name("HYXYHY"),
        &main,
        5000,
        0,
        vec![insc(1, b"a"), insc(1, b"b")],
    );
    let short = HacdInscClean {
        diamonds: DiamondNameListMax200::from(vec![name("HYXYHY")]).unwrap(),
        protocol_cost: Amount::mei(1),
    };
    assert!(short
        .execute(&mut ctx)
        .unwrap_err()
        .msg
        .contains("cost expected"));
}

#[test]
fn edit_and_move_fault_on_missing_diamond_or_unfunded_protocol_cost() {
    let main = addr(1);
    let source = name("WTYUIA");
    let target = name("HYXYHY");
    let edit = HacdInscEdit {
        diamond: source,
        index: Uint1::from(0),
        protocol_cost: Amount::mei(10),
        engraved_type: Uint1::from(1),
        engraved_content: content(b"new"),
    };
    let mv = HacdInscMove {
        from_diamond: source,
        to_diamond: target,
        index: Uint1::from(0),
        protocol_cost: Amount::mei(10),
    };
    for moving in [false, true] {
        for funded in [false, true] {
            let mut ctx = ctx_with(&main, if funded { 100 } else { 1 });
            if !funded {
                seed_diamond(&mut ctx, &source, &main, 10, 0, vec![insc(1, b"old")]);
            }
            seed_diamond(&mut ctx, &target, &main, 10, 0, vec![]);
            let error = if moving {
                mv.execute(&mut ctx)
            } else {
                edit.execute(&mut ctx)
            }
            .unwrap_err();
            assert!(error.is_fault(), "{error:?}");
            if funded {
                assert!(error.is(sys::codes::NOT_FOUND), "{error:?}");
            } else {
                assert!(error.msg.contains("is insufficient"), "{error:?}");
            }
        }
    }
}

/// Edit: replaces by index (owner signature required), costs the
/// average bid burn once.
#[test]
fn edit_replaces_one_inscription() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    seed_diamond(
        &mut ctx,
        &name("WTYUIA"),
        &main,
        10,
        0,
        vec![insc(1, b"old0"), insc(2, b"old1")],
    );

    let act = HacdInscEdit {
        diamond: name("WTYUIA"),
        index: Uint1::from(1),
        protocol_cost: Amount::mei(10),
        engraved_type: Uint1::from(5),
        engraved_content: content(b"new"),
    };
    act.execute(&mut ctx).unwrap();
    let sto = diamond_of(&mut ctx, &name("WTYUIA"));
    assert_eq!(sto.inscripts.length(), 2);
    assert_eq!(sto.inscripts.as_list()[1].engraved_type.uint(), 5);
    assert_eq!(sto.inscripts.as_list()[1].content.as_ref(), b"new");
    assert_eq!(sto.prev_engraved_height.uint(), HEIGHT);
    assert_eq!(totals(&mut ctx).dia_insc_edit.uint(), 1);

    // Index out of range.
    let bad = HacdInscEdit {
        index: Uint1::from(5),
        ..act.clone()
    };
    let e = bad.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("out of range"), "got {e:?}");

    // Cost shortfall (edit costs the average bid burn: 10 x 10^-2 HAC;
    // a zero fee cannot cover it). The height bump clears the cooldown
    // the first edit started.
    ctx.env.height += TEST_INSCRIPTION_RULES.cooldown_blocks;
    let short = HacdInscEdit {
        protocol_cost: Amount::zero(),
        ..act.clone()
    };
    assert!(short
        .execute(&mut ctx)
        .unwrap_err()
        .msg
        .contains("cost expected"));
}

/// Move: between two diamonds of one owner, with the live-diamond
/// counters following the source/target lengths.
#[test]
fn move_between_diamonds_counts_live() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    seed_diamond(
        &mut ctx,
        &name("WTYUIA"),
        &main,
        10,
        0,
        vec![insc(1, b"m0"), insc(1, b"m1")],
    );
    seed_diamond(&mut ctx, &name("HYXYHY"), &main, 10, 0, vec![]);

    let act = HacdInscMove {
        from_diamond: name("WTYUIA"),
        to_diamond: name("HYXYHY"),
        index: Uint1::from(0),
        protocol_cost: Amount::mei(10),
    };
    act.execute(&mut ctx).unwrap();
    let from = diamond_of(&mut ctx, &name("WTYUIA"));
    let to = diamond_of(&mut ctx, &name("HYXYHY"));
    assert_eq!(from.inscripts.length(), 1);
    assert_eq!(to.inscripts.length(), 1);
    assert_eq!(to.inscripts.as_list()[0].content.as_ref(), b"m0");
    assert_eq!(to.prev_engraved_height.uint(), HEIGHT);
    let tt = totals(&mut ctx);
    assert_eq!(tt.dia_insc_move.uint(), 1);
    // from_len was 2 (no live sub), to_len was 0 (live add).
    assert_eq!(tt.dia_insc_live_diamond.uint(), 1);

    // Moving the LAST source inscription drops the live count. The
    // height bump clears the cooldown the first move started.
    ctx.env.height += TEST_INSCRIPTION_RULES.cooldown_blocks;
    let act2 = HacdInscMove {
        index: Uint1::from(0),
        ..act.clone()
    };
    act2.execute(&mut ctx).unwrap();
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 0);
    let tt = totals(&mut ctx);
    assert_eq!(tt.dia_insc_move.uint(), 2);
    // act2: from went 1 -> 0 (live sub), to went 1 -> 2 (no add).
    assert_eq!(tt.dia_insc_live_diamond.uint(), 0);

    // Same source and target.
    let same = HacdInscMove {
        from_diamond: name("HYXYHY"),
        to_diamond: name("HYXYHY"),
        ..act.clone()
    };
    let e = same.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("cannot be the same"), "got {e:?}");

    // Empty source index.
    let empty_idx = HacdInscMove {
        from_diamond: name("WTYUIA"),
        to_diamond: name("HYXYHY"),
        index: Uint1::from(0),
        ..act.clone()
    };
    let e = empty_idx.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("no inscriptions in source "), "got {e:?}");
}

/// Drop: deletes by index; the live counter follows a 1->0 removal.
#[test]
fn drop_removes_one_inscription() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    seed_diamond(
        &mut ctx,
        &name("WTYUIA"),
        &main,
        10,
        0,
        vec![insc(1, b"d0"), insc(7, b"d1")],
    );

    let act = HacdInscDrop {
        diamond: name("WTYUIA"),
        index: Uint1::from(0),
        protocol_cost: Amount::mei(20),
    };
    act.execute(&mut ctx).unwrap();
    let sto = diamond_of(&mut ctx, &name("WTYUIA"));
    assert_eq!(sto.inscripts.length(), 1);
    assert_eq!(sto.inscripts.as_list()[0].content.as_ref(), b"d1");
    assert_eq!(totals(&mut ctx).dia_insc_drop.uint(), 1);

    // Dropping the last one (2x avg burn cost). The height bump clears
    // the cooldown the first drop started.
    ctx.env.height += TEST_INSCRIPTION_RULES.cooldown_blocks;
    act.execute(&mut ctx).unwrap();
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 0);
    let tt = totals(&mut ctx);
    assert_eq!(tt.dia_insc_drop.uint(), 2);
    assert_eq!(tt.dia_insc_live_diamond.uint(), 0, "1 -> 0 sub once");
    assert_eq!(
        crate::mainnet::state::MintStateRead::wrap(&ctx.state)
            .balance_hac(&main)
            .unwrap(),
        Amount::mei(960)
    );

    // Nothing left to drop.
    let e = act.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("no inscriptions in diamond"), "got {e:?}");
}
