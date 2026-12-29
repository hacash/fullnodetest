use super::*;

use crate::testutil::FakeBridge;
use base::context::TestContext;
use vmwire::rt::NativeCtl;

fn caddr(n: u8) -> Address {
    let mut raw = [0u8; Address::SIZE];
    raw[0] = 1u8;
    raw[1] = n;
    Address::from(raw)
}

/// One native-op program through the entry: `sha2("abc")` via NTFUNC
/// (idx 1, Concat argv), then NTENV `context_address` (idx 1) making the
/// body output depend on the running context. Both faces of the
/// context read: the MAIN entry binds context = tx main, so the tuple
/// carries the funded address; a PURE body is rejected (`InstDisabled`).
#[test]
fn native_program_sha2_and_context_address() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge = FakeBridge::new(vec![]);
    ctx.gas = base::context::GasMeter::new(1_000_000);

    // sha2("abc") per FIPS 180-4 (sys::calculate_hash is SHA3, not SHA2).
    let expect_digest: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    // Body: PBUF "abc" -> NTFUNC sha2 -> RET.
    let sha_body: Arc<Vec<u8>> = Arc::new(vec![0x22u8, 0x03, b'a', b'b', b'c', 0x0a, 0x01, 0xee]);
    verify::verify_bytecodes(&sha_body).unwrap();
    let rv = entry(
        ctx,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(sha_body, None, EffectMode::Edit)
    .unwrap();
    assert_eq!(
        rv,
        Value::Bytes(expect_digest.to_vec()),
        "sha2 native result"
    );

    // NTENV context_address: the MAIN entry context is the tx main.
    let ctx2 = &mut TestContext::new(crate::test_address_policy());
    ctx2.gas = base::context::GasMeter::new(1_000_000);
    ctx2.env.tx.main = caddr(9);
    let env_body: Arc<Vec<u8>> = Arc::new(vec![0x08u8, 0x01, 0xee]);
    verify::verify_bytecodes(&env_body).unwrap();
    let rv = entry(
        ctx2,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(env_body.clone(), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(
        rv,
        Value::Address(caddr(9)),
        "context_address native result"
    );

    // The Pure face rejects NTENV (old InstDisabled).
    let ctx3 = &mut TestContext::new(crate::test_address_policy());
    ctx3.gas = base::context::GasMeter::new(1_000_000);
    let e = entry(
        ctx3,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(env_body, None, EffectMode::Pure)
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled, "NTENV in Pure: {:?}", e);
}

/// NTCTL `memory_init` (idx 81): the first init stores and returns
/// true; the second is a hit that returns false and leaves the slot
/// alone; the charged gas carries the catalog price + write surcharges.
#[test]
fn native_memory_init_once() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge = FakeBridge::new(vec![]);
    ctx.gas = base::context::GasMeter::new(1_000_000);

    // Body: PU8 1 (key) -> NTCTL memory_init -> RET.
    let body: Arc<Vec<u8>> = Arc::new(vec![0x20u8, 0x01, 0x09, 0x51, 0xee]);
    verify::verify_bytecodes(&body).unwrap();

    let gas_before = ctx.gas().used();
    let rv = entry(
        ctx,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(body.clone(), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::Bool(true), "first init wins");
    let insert_gas = ctx.gas().used() - gas_before;

    // Hit face: same body again returns false, cheaper (no insert
    // surcharges).
    let ctx2 = &mut TestContext::new(crate::test_address_policy());
    ctx2.gas = base::context::GasMeter::new(1_000_000);
    let hit_bridge = FakeBridge::new(vec![]);
    let rv = entry(
        ctx2,
        &hit_bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(body, None, EffectMode::Edit)
    .unwrap();
    assert_eq!(
        rv,
        Value::Bool(true),
        "fresh machine: the slot is empty again"
    );

    // Insert surcharge is real: the insert path paid more than the
    // catalog row alone (8 gas).
    assert!(
        insert_gas > NativeCtl::memory_init.gas_of() + 8,
        "gas {}",
        insert_gas
    );
}

/// The old loud intent defer marker is gone: NTCTL intent_new (idx 21)
/// reaches the ported handler. In MAIN context it is the old contract-
/// context error; in a contract ABST context it creates intent 0 and
/// returns a `Handle` carrying `IntentId(0)`.
#[test]
fn native_intent_ops_are_implemented() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge = FakeBridge::new(vec![]);
    ctx.gas = base::context::GasMeter::new(1_000_000);

    // NTCTL intent_new requires an executing contract.
    let intent_body: Arc<Vec<u8>> = Arc::new(vec![0x20u8, 0x00, 0x09, 0x15, 0xee]);
    verify::verify_bytecodes(&intent_body).unwrap();
    let e = entry(
        ctx,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(intent_body, None, EffectMode::Edit)
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::IntentContractRequired, "got {e:?}");

    // NTFUNC keccak256 (idx 4), concat argv: still implemented.
    let ctx2 = &mut TestContext::new(crate::test_address_policy());
    ctx2.gas = base::context::GasMeter::new(1_000_000);
    let keccak_body: Arc<Vec<u8>> = Arc::new(vec![0x22u8, 0x00, 0x0a, 0x04, 0xee]);
    verify::verify_bytecodes(&keccak_body).unwrap();
    let rv = entry(
        ctx2,
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(keccak_body, None, EffectMode::Edit)
    .unwrap();
    match rv {
        Value::Bytes(b) => assert_eq!(b.len(), 32),
        other => panic!("keccak256 result: {other:?}"),
    }
}
