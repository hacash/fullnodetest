use super::control_args::ContractAddr;
use crate::intent::{IntentRuntime, IntentRuntimeLimits, IntentScopeState};
use crate::machine::deferred::DeferredRegistry;
use crate::native::*;
use crate::rt::{EffectMode, ExecCtx, FrameBindings, NativeCtl, SpaceCap};
use field::Address;
use std::sync::Arc;
use vmwire::rt::error::ItrErrCode;
use vmwire::rt::value::{IntentId, TupleItem, Value};

fn contract_addr(seed: u8) -> ContractAddr {
    let mut raw = [0u8; Address::SIZE];
    raw[0] = 1u8;
    raw[1] = seed;
    ContractAddr::from_addr(Address::from(raw), &crate::test_address_policy()).unwrap()
}

fn intent_bindings(owner: ContractAddr) -> FrameBindings {
    FrameBindings::contract(owner, owner, Arc::from(Vec::<Address>::new()))
}

fn intent_runtimes() -> (IntentRuntime, SpaceCap) {
    let cap = SpaceCap::new(0);
    (
        IntentRuntime::new(IntentRuntimeLimits::from_space_cap(&cap)),
        cap,
    )
}

fn intent_bytes(v: &[u8]) -> Value {
    Value::Bytes(v.to_vec())
}

fn intent_handle(id: usize) -> Value {
    Value::handle(IntentId(id))
}

fn page_args(cursor: Value, limit: u32) -> Value {
    Value::Tuple(TupleItem::new(vec![cursor, Value::U32(limit)]).unwrap())
}

fn page_items(v: &Value) -> (Value, Vec<Vec<u8>>) {
    let Value::Tuple(tuple) = v else {
        panic!("page must return a tuple, got {v:?}");
    };
    let (next, list) = (tuple.as_slice()[0].clone(), &tuple.as_slice()[1]);
    let Value::Compo(compo) = list else {
        panic!("page list must be compo, got {list:?}");
    };
    let mut kinds = Vec::new();
    compo
        .with_list(|items| {
            for item in items.iter() {
                kinds.push(item.extract_bytes().unwrap());
            }
            Ok(())
        })
        .unwrap();
    (next, kinds)
}

#[test]
fn intent_put_get_roundtrip_and_width_rules() {
    let owner = contract_addr(1);
    let bindings = intent_bindings(owner);
    let (mut intents, cap) = intent_runtimes();
    let mut state = IntentScopeState::default();
    let mut registry = DeferredRegistry::new();

    // intent_new returns a Handle carrying IntentId(1) (old ids start
    // at 1) and charges its row.
    let (handle, gas) = call_intent_new(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        intent_bytes(b"flash"),
    )
    .unwrap();
    assert_eq!(gas, NativeCtl::intent_new.gas_of());
    let id = handle
        .match_handle()
        .and_then(|h| h.downcast_ref::<IntentId>())
        .map(|id| id.0)
        .expect("intent_new returns IntentId handle");
    assert_eq!(id, 1);

    call_intent_use(
        ExecCtx::abst(),
        &cap,
        &bindings,
        &mut state,
        &mut intents,
        handle.clone(),
    )
    .unwrap();
    assert_eq!(state.current_bound_intent_id(), Some(id));
    call_intent_put(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        packed(vec![intent_bytes(b"k"), Value::U64(7)]),
    )
    .unwrap();
    let (got, _) = call_intent_get(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        intent_bytes(b"k"),
    )
    .unwrap();
    assert_eq!(got, Value::U64(7));
    let (kind, _) =
        call_intent_kind(ExecCtx::abst(), &bindings, &state, &mut intents, Value::Nil).unwrap();
    assert_eq!(kind, intent_bytes(b"flash"));

    // First inc on an absent key keeps the delta's uint width.
    let (inc, _) = call_intent_inc(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        packed(vec![intent_bytes(b"c"), Value::U8(200)]),
    )
    .unwrap();
    assert_eq!(inc, Value::U8(200));
    let overflow = call_intent_inc(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        packed(vec![intent_bytes(b"c"), Value::U8(100)]),
    )
    .unwrap_err();
    assert_eq!(overflow.0, ItrErrCode::IntentOverflow);

    // pop unbinds; defer_current registers the bound intent and dedups
    // against the handle form.
    call_intent_use(
        ExecCtx::abst(),
        &cap,
        &bindings,
        &mut state,
        &mut intents,
        handle.clone(),
    )
    .unwrap();
    registry.replace_defer_auth(Some(owner));
    let (nil, gas) = call_defer_current(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        &mut registry,
        Value::Nil,
    )
    .unwrap();
    assert!(nil.is_nil());
    assert_eq!(gas, NativeCtl::defer_current.gas_of());
    let dup = call_defer(
        ExecCtx::abst(),
        &bindings,
        &mut intents,
        &mut registry,
        handle,
    )
    .unwrap_err();
    assert_eq!(dup.0, ItrErrCode::DeferredError);
    assert!(dup.1.contains("duplicate"), "{}", dup.1);
    let drained = registry.drain_lifo();
    assert_eq!(drained.len(), 1);
    assert_eq!(drained[0].addr, owner);
    assert_eq!(drained[0].intent_scope, Some(Some(id)));

    call_intent_pop(ExecCtx::abst(), &bindings, &mut state, Value::Nil).unwrap();
    assert_eq!(state.current_bound_intent_id(), Some(id));
    call_intent_pop(ExecCtx::abst(), &bindings, &mut state, Value::Nil).unwrap();
    assert_eq!(state.current_bound_intent_id(), None);
}

#[test]
fn intent_open_page_accepts_configured_composite_size() {
    let owner = contract_addr(1);
    let bindings = intent_bindings(owner);
    let state = IntentScopeState::default();
    let cap = SpaceCap {
        compo_length: 160,
        intent_new: 161,
        ..SpaceCap::new(0)
    };
    let mut intents = IntentRuntime::new(IntentRuntimeLimits::from_space_cap(&cap));
    for kind in 0..161u16 {
        intents.create(owner, kind.to_be_bytes().to_vec()).unwrap();
    }
    let (result, _) = call_intent_open_page(
        ExecCtx::abst(),
        &cap,
        &bindings,
        &state,
        &mut intents,
        page_args(Value::Nil, 161),
    )
    .unwrap();
    let (next, kinds) = page_items(&result);
    assert_eq!(next, Value::U32(160));
    assert_eq!(kinds.len(), 160);
}

#[test]
fn intent_kind_uniqueness_and_open_page_clamp() {
    let owner = contract_addr(1);
    let mine = intent_bindings(owner);
    let (mut intents, _cap) = intent_runtimes();
    let first = intents.create(owner, b"flash".to_vec()).unwrap();
    let err = intents.create(owner, b"flash".to_vec()).unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentAlreadyOpen);
    assert_eq!(
        intents.open_ids_by_kind(&owner, b"flash").unwrap(),
        vec![first]
    );
    intents.destroy(&owner, first).unwrap();
    let again = intents.create(owner, b"flash".to_vec()).unwrap();
    assert_ne!(again, first);

    intents.create(owner, b"k1".to_vec()).unwrap();
    intents.create(owner, b"k2".to_vec()).unwrap();
    intents.create(owner, b"k3".to_vec()).unwrap();
    let mut state = IntentScopeState::default();
    let mut cap = SpaceCap::new(0);
    cap.compo_length = 2;
    let (r, _) = call_intent_open_page(
        ExecCtx::abst(),
        &cap,
        &mine,
        &state,
        &mut intents,
        page_args(Value::Nil, 8),
    )
    .unwrap();
    let (next, kinds) = page_items(&r);
    assert_eq!(kinds, vec![b"flash".to_vec(), b"k1".to_vec()]);
    assert_eq!(next, Value::U32(3));

    let (r, _) = call_intent_open_page(
        ExecCtx::abst(),
        &cap,
        &mine,
        &state,
        &mut intents,
        page_args(next, 3),
    )
    .unwrap();
    let (next, kinds) = page_items(&r);
    assert_eq!(kinds, vec![b"k2".to_vec(), b"k3".to_vec()]);
    assert!(next.is_nil());

    // A duplicated kind is fail-closed in intent_use_kind.
    let dup_owner = contract_addr(2);
    let b2 = intent_bindings(dup_owner);
    intents
        .create_ignoring_kind_uniqueness(dup_owner, b"dup".to_vec())
        .unwrap();
    intents
        .create_ignoring_kind_uniqueness(dup_owner, b"dup".to_vec())
        .unwrap();
    let err = call_intent_use_kind(
        ExecCtx::abst(),
        &SpaceCap::new(0),
        &b2,
        &mut state,
        &mut intents,
        intent_bytes(b"dup"),
    )
    .unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentAmbiguousKind);
    let _ = &mut state;
}

#[test]
fn intent_use_kind_and_defer_current_require_owner_and_edit() {
    let owner = contract_addr(1);
    let theirs = contract_addr(2);
    let bindings = intent_bindings(owner);
    let (mut intents, cap) = intent_runtimes();
    let my_id = intents.create(owner, b"flash".to_vec()).unwrap();
    intents.create(theirs, b"flash".to_vec()).unwrap();
    let mut state = IntentScopeState::default();
    let mut registry = DeferredRegistry::new();
    registry.replace_defer_auth(Some(owner));

    let (nil, _) = call_intent_use_kind(
        ExecCtx::abst(),
        &cap,
        &bindings,
        &mut state,
        &mut intents,
        intent_bytes(b"flash"),
    )
    .unwrap();
    assert!(nil.is_nil());
    assert_eq!(state.current_bound_intent_id(), Some(my_id));

    // A foreign intent bound through intent_use is rejected by
    // defer_current's owner check.
    let foreign = intents.create(theirs, b"other".to_vec()).unwrap();
    call_intent_use(
        ExecCtx::abst(),
        &cap,
        &bindings,
        &mut state,
        &mut intents,
        intent_handle(foreign),
    )
    .unwrap();
    assert_eq!(state.current_bound_intent_id(), Some(foreign));
    let err = call_defer_current(
        ExecCtx::abst(),
        &bindings,
        &state,
        &mut intents,
        &mut registry,
        Value::Nil,
    )
    .unwrap_err();
    assert_eq!(err.0, ItrErrCode::DeferredError);
    assert_eq!(
        intents.ensure_owner(&owner, foreign).unwrap_err().0,
        ItrErrCode::IntentNotOwner
    );
    assert!(registry.drain_lifo().is_empty());

    // View mode is rejected for edit-only ops.
    let view_exec = ExecCtx::new(crate::rt::EntryKind::Abst, EffectMode::View, 1);
    let err = call_intent_use_kind(
        view_exec,
        &cap,
        &bindings,
        &mut state,
        &mut intents,
        intent_bytes(b"flash"),
    )
    .unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentNotEditable);
}

#[test]
fn intent_bound_reports_frame_binding_and_pure_is_rejected() {
    let owner = contract_addr(1);
    let bindings = intent_bindings(owner);
    let (mut intents, _cap) = intent_runtimes();
    let mut state = IntentScopeState::default();
    let (r, _) =
        call_intent_bound(ExecCtx::abst(), &bindings, &state, &mut intents, Value::Nil).unwrap();
    assert_eq!(r, Value::Bool(false));
    state.push(None);
    let (r, _) =
        call_intent_bound(ExecCtx::abst(), &bindings, &state, &mut intents, Value::Nil).unwrap();
    assert_eq!(r, Value::Bool(false));
    state.push(Some(7));
    let (r, _) =
        call_intent_bound(ExecCtx::abst(), &bindings, &state, &mut intents, Value::Nil).unwrap();
    assert_eq!(r, Value::Bool(true));
    let pure_exec = ExecCtx::new(crate::rt::EntryKind::Abst, EffectMode::Pure, 1);
    let err =
        call_intent_bound(pure_exec, &bindings, &state, &mut intents, Value::Nil).unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentPureDenied);
}
