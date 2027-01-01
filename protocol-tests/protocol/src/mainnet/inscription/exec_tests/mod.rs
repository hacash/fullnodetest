use super::records::create_diamond_inscript;
mod changes;

use super::*;
use crate::mainnet::params::InscriptionRules;
use crate::mainnet::state::{MintState, MintStateRead, MintTotal};
use base::context::TestContext;
use base::params::ParamTable;
use field::{Address, BlockHeight, DiamondSmelt, Fixed8, Hash, Uint2, Uint3};
use field::{DiamondInscript, DiamondSto};

const TEST_INSCRIPTION_RULES: InscriptionRules = InscriptionRules {
    cooldown_blocks: 200,
    content_max_bytes: crate::mainnet::consts::INSCRIPTION_CONTENT_MAX_BYTES,
    readable_type_max: crate::mainnet::consts::INSCRIPTION_READABLE_TYPE_MAX,
    max_per_diamond: crate::mainnet::consts::INSCRIPTION_MAX_PER_DIAMOND,
    append_free_max: 10,
    append_tier1_max: 40,
    append_tier2_max: 100,
};

const HEIGHT: u64 = 10_000;

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0;
    bytes[20] = n;
    Address::from(bytes)
}

fn name(s: &str) -> DiamondName {
    DiamondName::from_readable(s).unwrap()
}

fn content(bytes: &[u8]) -> BytesW1 {
    BytesW1::from(bytes.to_vec()).unwrap()
}

fn insc(ty: u8, text: &[u8]) -> DiamondInscript {
    create_diamond_inscript(ty, &content(text))
}

fn rules_table() -> ParamTable {
    let mut t = ParamTable::new();
    t.put(TEST_INSCRIPTION_RULES).unwrap();
    t
}

fn stub_sign() -> field::Sign {
    field::Sign {
        publickey: field::Fixed::from([0u8; 33]),
        signature: field::Fixed::from([0u8; 64]),
    }
}

/// Seed one diamond record + smelt through the byte-exact views.
fn seed_diamond(
    ctx: &mut TestContext,
    dia: &DiamondName,
    owner: &Address,
    avg_bid_burn: u16,
    prev_engraved: u64,
    inscripts: Vec<DiamondInscript>,
) {
    let mut st = MintState::wrap(&mut ctx.state);
    st.diamond_set(
        dia,
        &DiamondSto {
            status: Uint1::from(1),
            address: *owner,
            prev_engraved_height: BlockHeight::from(prev_engraved),
            inscripts: field::Inscripts::from(inscripts).unwrap(),
        },
    );
    st.diamond_smelt_set(
        dia,
        &DiamondSmelt {
            diamond: *dia,
            number: Uint3::from(9),
            born_height: BlockHeight::from(0),
            born_hash: Hash::from([1u8; 32]),
            prev_hash: Hash::from([2u8; 32]),
            miner_address: *owner,
            bid_fee: Amount::mei(1),
            nonce: Fixed8::from([3u8; 8]),
            average_bid_burn: Uint2::from(avg_bid_burn),
            life_gene: Hash::from([4u8; 32]),
        },
    );
}

fn ctx_with(main: &Address, balance_mei: u64) -> base::context::TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.params = rules_table();
    ctx.env.height = HEIGHT;
    ctx.env.tx.main = *main;
    ctx.sign = Some(stub_sign());
    crate::mainnet::state::balance_hac_set(&mut ctx.state, main, &Amount::mei(balance_mei)).unwrap();
    ctx
}

fn totals(ctx: &mut TestContext) -> MintTotal {
    MintStateRead::wrap(&ctx.state).get_mint_total().unwrap()
}

fn diamond_of(ctx: &mut TestContext, dia: &DiamondName) -> DiamondSto {
    MintStateRead::wrap(&ctx.state)
        .diamond(dia)
        .unwrap()
        .expect("seeded diamond")
}

fn push_action(dias: &[&str], pfee_mei: u64, ty: u8, text: &[u8]) -> HacdInscPush {
    HacdInscPush {
        diamonds: DiamondNameListMax200::from(dias.iter().map(|s| name(s)).collect::<Vec<_>>())
            .unwrap(),
        protocol_cost: WireAmount::from_amount(Amount::mei(pfee_mei)),
        engraved_type: Uint1::from(ty),
        engraved_content: content(text),
    }
}

/// Fresh-diamond push: free tier (avg burn 10, index 0), the fee is
/// still debited, the record and totals move, gas is the encoded size.
#[test]
fn push_appends_and_counts() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    seed_diamond(&mut ctx, &name("WTYUIA"), &main, 10, 0, vec![]);

    let act = push_action(&["WTYUIA"], 3, 1, b"hello");
    let out = act.execute(&mut ctx).expect("push ok");
    assert_eq!(out.gas as usize, field::Encode::size(&act));
    assert!(out.op.is_none());

    let sto = diamond_of(&mut ctx, &name("WTYUIA"));
    assert_eq!(sto.inscripts.length(), 1);
    assert_eq!(sto.prev_engraved_height.uint(), HEIGHT);
    assert_eq!(
        crate::mainnet::state::MintStateRead::wrap(&ctx.state)
            .balance_hac(&main)
            .unwrap(),
        Amount::mei(997),
        "the protocol fee is burned from the tx main"
    );
    let tt = totals(&mut ctx);
    assert_eq!(tt.diamond_engraved.uint(), 1);
    assert_eq!(tt.dia_insc_push.uint(), 1);
    assert_eq!(tt.dia_insc_live_diamond.uint(), 1);
    assert_eq!(tt.diamond_insc_burn_238.uint(), 3 * 10_000_000_000);

    // Multi-name push: the fresh second diamond engraved in the same
    // block (the first is now in cooldown — one engrave per block).
    seed_diamond(&mut ctx, &name("HYXYHY"), &main, 10, 0, vec![]);
    let act2 = push_action(&["HYXYHY"], 3, 1, b"more");
    act2.execute(&mut ctx).unwrap();
    let tt = totals(&mut ctx);
    assert_eq!(tt.dia_insc_push.uint(), 2);
    assert_eq!(tt.dia_insc_live_diamond.uint(), 2);
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 1);

    // Re-pushing the SAME diamond in the same block hits the cooldown.
    let again = push_action(&["HYXYHY"], 3, 1, b"x");
    let e = again.execute(&mut ctx).unwrap_err();
    assert!(e.msg.contains("cooldown not met"), "got {e:?}");
}

/// Tiered append cost: a diamond past the free tier charges
/// 2 x average bid burn; a shortfall fails without any write.
#[test]
fn push_cost_tier_and_shortfall() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    // 10 inscriptions: index 10 is past append_free_max (10), below
    // tier1 max (40): multiplier 2. The average bid burn counts in
    // 10^-2 HAC coins (unit 246): 2 x 5000 = 100 HAC total.
    let pre: Vec<DiamondInscript> = (0..10).map(|i| insc(1, &[b'a' + i as u8])).collect();
    seed_diamond(&mut ctx, &name("WTYUIA"), &main, 5000, 0, pre);

    let short = push_action(&["WTYUIA"], 19, 1, b"x");
    let e = short.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("diamond inscription cost expected"),
        "got {e:?}"
    );
    // The full cost is checked before any record or cooldown changes.
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 10);
    assert_eq!(totals(&mut ctx), MintTotal::default());
    assert_eq!(
        crate::mainnet::state::MintStateRead::wrap(&ctx.state)
            .balance_hac(&main)
            .unwrap(),
        Amount::mei(1_000)
    );

    let ok = push_action(&["WTYUIA"], 200, 1, b"x");
    ok.execute(&mut ctx).unwrap();
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 11);
    assert_eq!(
        crate::mainnet::state::MintStateRead::wrap(&ctx.state)
            .balance_hac(&main)
            .unwrap(),
        Amount::mei(800)
    );
}

/// The push guard rails: cooldown, cap, unknown status, wrong owner,
/// non-privkey owner, and the content rules.
#[test]
fn push_guard_rails() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);

    // Cooldown: engraved 100 blocks ago, need 200.
    seed_diamond(&mut ctx, &name("WTYUIA"), &main, 10, HEIGHT - 100, vec![]);
    let e = push_action(&["WTYUIA"], 5, 1, b"hi")
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.msg.contains("cooldown not met"), "got {e:?}");

    // Cap at max_per_diamond.
    let full: Vec<DiamondInscript> = (0..200)
        .map(|i| insc(1, &[b'a' + (i % 20) as u8]))
        .collect();
    seed_diamond(&mut ctx, &name("HYXYHY"), &main, 10, 0, full);
    let e = push_action(&["HYXYHY"], 5, 1, b"hi")
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.msg.contains("maximum inscriptions"), "got {e:?}");

    // Status 2 has no defined meaning.
    seed_diamond(&mut ctx, &name("MEKBSZ"), &main, 10, 0, vec![]);
    let mut st = MintState::wrap(&mut ctx.state);
    let mut sto = st.read().diamond(&name("MEKBSZ")).unwrap().unwrap();
    sto.status = Uint1::from(2);
    st.diamond_set(&name("MEKBSZ"), &sto);
    drop(st);
    let e = push_action(&["MEKBSZ"], 5, 1, b"hi")
        .execute(&mut ctx)
        .unwrap_err();
    assert!(
        e.is_fault() && e.msg.contains("unknown status 2"),
        "got {e:?}"
    );

    // Non-privkey owner.
    let contract = {
        let mut b = [0u8; 21];
        b[0] = 1;
        Address::from(b)
    };
    seed_diamond(&mut ctx, &name("VMEKBS"), &contract, 10, 0, vec![]);
    let e = push_action(&["VMEKBS"], 5, 1, b"hi")
        .execute(&mut ctx)
        .unwrap_err();
    if contract.is_supported_by(ctx.env().address_policy.admission()) {
        assert!(e.msg.contains("must be privakey"), "got {e:?}");
    } else {
        // Without this address version, the stored record fails at decode first.
        assert!(e.msg.contains("address version 1 invalid"), "got {e:?}");
    }

    // Push and clean require the main address to own each diamond.
    let other = addr(9);
    seed_diamond(&mut ctx, &name("ZNWTYU"), &other, 10, 0, vec![]);
    let e = push_action(&["ZNWTYU"], 5, 1, b"hi")
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.is_fault() && e.msg.contains("does not belong"), "{e:?}");
    seed_diamond(
        &mut ctx,
        &name("ZNWTYU"),
        &other,
        10,
        0,
        vec![insc(1, b"x")],
    );
    let clean = HacdInscClean {
        diamonds: push_action(&["ZNWTYU"], 100, 1, b"hi").diamonds,
        protocol_cost: Amount::mei(100),
    };
    let e = clean.execute(&mut ctx).unwrap_err();
    assert!(e.is_fault() && e.msg.contains("does not belong"), "{e:?}");

    // Content rules: empty and over-cap content, non-readable type.
    seed_diamond(&mut ctx, &name("IAHXVM"), &main, 10, 0, vec![]);
    for bad in [
        push_action(&["IAHXVM"], 5, 1, b""),
        push_action(&["IAHXVM"], 5, 1, &[0u8; 65]),
        push_action(&["IAHXVM"], 5, 1, &[0xff]),
    ] {
        let e = bad.execute(&mut ctx).unwrap_err();
        assert!(!e.is_revert(), "content rules are plain errors: {e:?}");
    }
}

#[test]
fn insufficient_protocol_fee_balance_is_fault() {
    let main = addr(1);
    let mut ctx = ctx_with(&main, 2);
    seed_diamond(&mut ctx, &name("WTYUIA"), &main, 10, 0, vec![]);
    let act = push_action(&["WTYUIA"], 3, 1, b"hello");
    let e = act.execute(&mut ctx).unwrap_err();
    assert!(e.is_fault(), "got {e:?}");
    assert!(e.msg.contains("is insufficient"), "got {e:?}");
    // The bare action writes records before the debit. The executor
    // discards these writes when the transaction fails.
    assert_eq!(diamond_of(&mut ctx, &name("WTYUIA")).inscripts.length(), 1);
    assert_eq!(totals(&mut ctx).dia_insc_push.uint(), 1);
    assert_eq!(
        crate::mainnet::state::MintStateRead::wrap(&ctx.state)
            .balance_hac(&main)
            .unwrap(),
        Amount::mei(2),
        "no partial debit"
    );
}

#[test]
fn inscription_batch_missing_record_faults_even_after_wrong_owner() {
    use base::state::StateLayer;
    let main = addr(1);
    let mut ctx = ctx_with(&main, 1_000);
    let a = name("WTYUIA");
    let b = name("WTYUIH");
    let c = name("HYXYHY");
    seed_diamond(&mut ctx, &a, &main, 10, 0, vec![insc(1, b"keep")]);
    seed_diamond(&mut ctx, &b, &addr(2), 10, 0, vec![insc(1, b"other")]);
    let original = diamond_of(&mut ctx, &a);
    for orphan in [false, true] {
        if orphan {
            seed_diamond(&mut ctx, &c, &main, 10, 0, vec![]);
            ctx.state.del(&base::corestate::diamond_key(&c));
        }
        for order in [
            ["WTYUIA", "WTYUIH", "HYXYHY"],
            ["HYXYHY", "WTYUIH", "WTYUIA"],
        ] {
            let push = push_action(&order, 100, 1, b"x");
            let clean = HacdInscClean {
                diamonds: push.diamonds.clone(),
                protocol_cost: Amount::mei(100),
            };
            for e in [
                push.execute(&mut ctx).unwrap_err(),
                clean.execute(&mut ctx).unwrap_err(),
            ] {
                assert!(e.is_fault(), "{e:?}");
                if orphan {
                    assert!(e.msg.contains("no ownership record"), "{e:?}");
                } else {
                    assert!(e.msg.contains("diamond status HYXYHY not found"), "{e:?}");
                }
            }
            assert_eq!(diamond_of(&mut ctx, &a), original);
            assert_eq!(totals(&mut ctx), MintTotal::default());
        }
    }
}
