//! `baseline_types!` list-macro tests: enum generation, kind dispatch, the
//! depth-64 AST guards, JSON roundtrips and (feature `execute`) the admitted
//! execution entries with the container semantics ported from the old
//! `protocol/src/exec/action/ast.rs`. This file passes EXPLICIT crate paths
//! (`base: base, field: field, sys: sys`) so the path-emission branch is
//! covered; `tests/actions.rs` covers the `::base` defaults.

#[cfg(feature = "execute")]
use base::ActionExec;
use base::{ActScope, ActionConf, ActionDescribe, ActionWire};
use field::{Address, Amount, Decode, Encode, Uint1, Uint2};

// --- actions for the central list ------------------------------------------

/// Top-level transfer (type-owned execution).
#[action_derive::action(
    kind = 1,
    tx_min = 1,
    scope = TOP,
    transfer(to = to, payload = Hac(hacash)),
    req_sign = to,
)]
pub struct Pay {
    pub to: base::AddrOrPtr,
    pub hacash: Amount,
}

/// AST child used by the container tests: `mode` 1 = ok, 2 = revert; `extra`
/// 1 = extra9 (gas x9 settlement), 0 = none.
#[action_derive::action(
    kind = 2,
    tx_min = 3,
    scope = CALL,
    extra9 = |this: &AstChild| this.extra.0 == 1,
)]
pub struct AstChild {
    pub mode: Uint1,
    pub extra: Uint1,
}

#[cfg(feature = "execute")]
impl ActionExec for AstChild {
    fn execute(&self, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        ctx.log(format!(
            "ast_child mode={} from={}",
            self.mode.0,
            ctx.exec_from().name()
        ));
        if self.mode.0 == 2 {
            return Err(sys::Error::new(sys::ErrorKind::Revert, "child revert"));
        }
        Ok(base::ActOut {
            gas: self.size() as u32,
            ret: vec![self.mode.0],
            op: None,
        })
    }
}

/// Cross-layer fn binding (host-call style; scope CALL so it may appear at
/// top level too).
#[action_derive::action(kind = 3, tx_min = 1, scope = CALL)]
pub struct HostFn {
    pub n: Uint2,
}

/// CALL_ONLY fn binding: only the host path may run it, and the `fn` entry
/// leaves admission to the bound function (pinned task contract).
#[action_derive::action(kind = 4, tx_min = 1, scope = CALL_ONLY)]
pub struct Guarded {
    pub n: Uint2,
}

#[cfg_attr(not(feature = "execute"), allow(dead_code))]
mod exec {
    use super::{Guarded, HostFn};

    pub fn host_fn_exec(a: &HostFn, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        ctx.log(format!("host_fn:{}", a.n.0));
        Ok(base::ActOut {
            gas: 0,
            ret: vec![a.n.0 as u8],
            op: None,
        })
    }

    pub fn guarded_exec(a: &Guarded, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        ctx.log(format!("guarded:{}", a.n.0));
        Ok(base::ActOut::none())
    }
}

#[cfg(feature = "execute")]
impl ActionExec for Pay {
    fn execute(&self, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        ctx.log(format!("pay from={}", ctx.exec_from().name()));
        Ok(base::ActOut {
            gas: 2,
            ret: vec![1],
            op: None,
        })
    }
}

// --- the central list ------------------------------------------------------

action_derive::baseline_types! {
    base: base,
    field: field,
    sys: sys,
    enum: Action,
    host: true,
    items: {
        action Pay,
        action AstChild scope = CALL,
        fn HostFn: exec::host_fn_exec scope = CALL,
        fn Guarded: exec::guarded_exec scope = CALL_ONLY,
        ast AstSelect,
        ast AstIf,
    },
}

// --- helpers ----------------------------------------------------------------

fn addr(v: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[20] = v;
    // Version 0 = privkey-style for the sign-check paths.
    Address::from_bytes(bytes)
}

fn pay() -> Pay {
    Pay::new(base::AddrOrPtr::Addr(addr(9)), Amount::mei(4))
}

#[cfg(feature = "execute")]
fn child(mode: u8, extra: u8) -> Action {
    Action::AstChild(AstChild::new(Uint1(mode), Uint1(extra)))
}

fn select(min: u8, max: u8, children: Vec<Action>) -> Action {
    Action::AstSelect(AstSelect::new(min, max, children).unwrap())
}

/// `n` nested AstSelects; the innermost one is empty.
fn nested_selects(n: usize) -> Action {
    let mut cur: Option<Action> = None;
    for _ in 0..n {
        let children = cur.map(|c| vec![c]).unwrap_or_default();
        cur = Some(select(0, u8::min(1, children.len() as u8), children));
    }
    cur.unwrap()
}

fn nested_json(n: usize) -> String {
    let mut json = String::from(r#"{"kind":25,"exe_min":0,"exe_max":0,"actions":[]}"#);
    for _ in 1..n {
        json = format!(r#"{{"kind":25,"exe_min":1,"exe_max":1,"actions":[{json}]}}"#);
    }
    json
}

// --- enum shape and dispatch -------------------------------------------------

#[test]
fn enum_has_one_variant_per_item() {
    let pay = pay();
    let wrapped = Action::Pay(pay);
    assert_eq!(wrapped.kind(), 1);
    assert_eq!(wrapped.name(), "Pay");
    assert_eq!(wrapped.scope(), ActScope::TOP);
    assert_eq!(wrapped.min_tx_type(), 1);
    let child = Action::AstChild(AstChild::new(Uint1(1), Uint1(0)));
    assert_eq!(child.kind(), 2);
    assert_eq!(child.scope(), ActScope::CALL);
    assert_eq!(child.min_tx_type(), 3);
    assert_eq!(Action::HostFn(HostFn { n: Uint2(3) }).kind(), 3);
    assert_eq!(Action::Guarded(Guarded { n: Uint2(4) }).kind(), 4);
    assert_eq!(
        Action::Guarded(Guarded { n: Uint2(4) }).scope(),
        ActScope::CALL_ONLY
    );
}

#[test]
fn enum_consts_are_fail_closed_placeholders() {
    // The enum dispatches per instance; the trait consts exist only to
    // satisfy the bound and are documented as placeholders.
    assert_eq!(<Action as ActionConf>::KIND, 0);
    assert_eq!(<Action as ActionConf>::MIN_TX_TYPE, u8::MAX);
    assert_eq!(<Action as ActionConf>::SCOPE, ActScope::CALL_ONLY);
    assert_eq!(<Action as ActionWire>::NAME, "Action");
}

#[test]
fn encode_forwards_and_keeps_the_kind_prefix() {
    let action = Action::Pay(pay());
    let wire = action.encode();
    assert_eq!(action.size(), wire.len());
    assert_eq!(&wire[..2], &[0, 1]);
    let (back, used) = Action::decode(&wire, field::DecodeContext).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.kind(), 1);
}

#[test]
fn decode_rejects_unlisted_kinds_with_invalid_format() {
    // kind 99 with a well-formed transfer body.
    let mut wire = pay().encode();
    wire[1] = 99;
    let err = Action::decode(&wire, field::DecodeContext).unwrap_err();
    assert!(!err.is_revert());
    assert!(err.msg.contains("not on the Action list"), "{}", err.msg);
    let mut cur = field::Reader::new(&wire, field::DecodeContext);
    let err = <Action as ActionWire>::decode_in(&mut cur, 0).unwrap_err();
    assert!(err.msg.contains("not on the Action list"), "{}", err.msg);
    assert_eq!(cur.used(), 0, "dispatch peeks; nothing consumed on failure");

    // Truncated kind prefix.
    let err = Action::decode(&[0u8], field::DecodeContext).unwrap_err();
    assert!(err.msg.contains("truncated"), "{}", err.msg);
}

#[test]
fn decode_in_dispatches_to_the_arm_codec() {
    let wire = Action::Pay(pay()).encode();
    let mut cur = field::Reader::new(&wire, field::DecodeContext);
    let back = <Action as ActionWire>::decode_in(&mut cur, 7).unwrap();
    assert_eq!(back.kind(), 1);
    assert_eq!(cur.used(), wire.len());
}

// --- container wire (spec 4.3) ----------------------------------------------

#[test]
fn ast_select_wire_layout_matches_the_old_format() {
    // kind(2) || exe_min || exe_max || Uint1 count || children (kind-prefixed).
    let inner = Action::Pay(pay());
    let ast = select(1, 2, vec![inner]);
    let wire = ast.encode();
    assert_eq!(&wire[..2], &[0, 25]);
    assert_eq!(wire[2], 1);
    assert_eq!(wire[3], 2);
    assert_eq!(wire[4], 1);
    assert_eq!(&wire[5..7], &[0, 1], "child carries its own kind prefix");
    assert_eq!(wire.len(), 5 + pay().encode().len());
    let (back, used) = Action::decode(&wire, field::DecodeContext).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);

    let mut truncated = wire;
    truncated[4] = u8::MAX;
    assert!(Action::decode(&truncated, field::DecodeContext).is_err());
}

#[test]
fn ast_if_wire_layout_is_kind_then_three_selects() {
    let empty = || AstSelect::new(0, 0, vec![]).unwrap();
    let cond = AstSelect::new(1, 1, vec![Action::Pay(pay())]).unwrap();
    let ast = Action::AstIf(AstIf::new(cond, empty(), empty()));
    let wire = ast.encode();
    assert_eq!(&wire[..2], &[0, 26]);
    assert_eq!(wire[2], 0, "cond select kind BE high byte");
    assert_eq!(wire[3], 25);
    let (back, used) = Action::decode(&wire, field::DecodeContext).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);
}

#[test]
fn ast_wire_depth_64_accepted_and_65_rejected() {
    let at_cap = nested_selects(64).encode();
    let (back, used) = Action::decode(&at_cap, field::DecodeContext).unwrap();
    assert_eq!(used, at_cap.len());
    assert_eq!(back.encode(), at_cap);

    let over_cap = nested_selects(65).encode();
    let err = Action::decode(&over_cap, field::DecodeContext).unwrap_err();
    assert!(!err.is_revert());
    assert!(err.msg.contains("nesting exceeds 64"), "{}", err.msg);
}

#[test]
fn ast_if_occupies_two_depth_levels() {
    // 62 selects + an inner AstIf: the If sits at depth 62, its selects at 63
    // (both fine), so the payload is accepted.
    let mut inner = Some(Action::AstIf(AstIf::new(
        AstSelect::new(0, 0, vec![]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
    )));
    for _ in 0..62 {
        let children = inner.map(|c| vec![c]).unwrap_or_default();
        inner = Some(select(0, 1, children));
    }
    let ok = inner.unwrap().encode();
    assert!(Action::decode(&ok, field::DecodeContext).is_ok());

    // One more select: the If's selects land at depth 64 and are rejected.
    let mut inner = Some(Action::AstIf(AstIf::new(
        AstSelect::new(0, 0, vec![]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
    )));
    for _ in 0..63 {
        let children = inner.map(|c| vec![c]).unwrap_or_default();
        inner = Some(select(0, 1, children));
    }
    let bad = inner.unwrap().encode();
    let err = Action::decode(&bad, field::DecodeContext).unwrap_err();
    assert!(err.msg.contains("nesting exceeds 64"), "{}", err.msg);
}

#[test]
fn ast_select_rejects_bad_count_and_short_body() {
    // count byte promises 9 children, none follow.
    let wire = [0, 25, 0, 1, 9];
    assert!(Action::decode(&wire, field::DecodeContext).is_err());
    // Empty container decodes fine.
    let empty = select(0, 0, vec![]).encode();
    let (_, used) = Action::decode(&empty, field::DecodeContext).unwrap();
    assert_eq!(used, 5);
}

// --- enum JSON (spec 10) ------------------------------------------------------

#[test]
fn enum_json_roundtrips_nested_children() {
    let ast = select(1, 2, vec![Action::Pay(pay())]);
    let mut out = base::Json::new();
    <Action as ActionDescribe>::to_json(&ast, &mut out);
    let json = out.into_string();
    assert!(json.starts_with("{\"kind\":25,\"exe_min\":"), "{json}");
    assert!(
        json.contains("\"kind\":1,\"to\":\""),
        "children are full objects: {json}"
    );
    let back = Action::from_json(&json, field::DecodeContext).unwrap();
    assert_eq!(back.encode(), ast.encode());
}

#[test]
fn enum_json_accepts_number_and_name_kinds() {
    let body = r#""exe_min":1,"exe_max":1,"actions":[]"#;
    for kind in [
        format!(r#"{{"kind":25,{body}}}"#),
        format!(r#"{{"kind":"25",{body}}}"#),
        format!(r#"{{"kind":"AstSelect",{body}}}"#),
        format!(r#"{{"kind":AstSelect,{body}}}"#),
    ] {
        let back = Action::from_json(&kind, field::DecodeContext)
            .unwrap_or_else(|e| panic!("{kind}: {e}"));
        assert_eq!(back.kind(), 25);
    }
    assert!(Action::from_json(&format!(r#"{{"kind":24,{body}}}"#), field::DecodeContext).is_err());
    assert!(Action::from_json(
        &format!(r#"{{"kind":"AstIf",{body}}}"#),
        field::DecodeContext
    )
    .is_err());
}

#[test]
fn enum_json_depth_is_bounded() {
    // The engine caps bracket nesting at 128 (two per AST level), so
    // well-formed inputs top out around 64 anyway; the depth guard is the
    // backstop. 60 levels roundtrip; deep garbage is rejected.
    let json = nested_json(60);
    let back = Action::from_json(&json, field::DecodeContext).unwrap();
    assert_eq!(back.kind(), 25);
    // Past the engine cap the input is rejected outright.
    assert!(Action::from_json(&nested_json(200), field::DecodeContext).is_err());
}

#[test]
fn enum_json_requires_known_field_and_rejects_missing() {
    let missing = r#"{"kind":25,"exe_min":1,"actions":[]}"#;
    let err = Action::from_json(missing, field::DecodeContext).unwrap_err();
    assert!(
        err.msg.contains("missing required field exe_max"),
        "{}",
        err.msg
    );
    let unknown = r#"{"kind":25,"exe_min":1,"exe_max":1,"actions":[],"junk":1}"#;
    assert!(
        Action::from_json(unknown, field::DecodeContext).is_ok(),
        "unknown fields are skipped"
    );
}

#[test]
fn ast_if_json_roundtrips() {
    let empty = || AstSelect::new(0, 0, vec![]).unwrap();
    let cond = AstSelect::new(1, 1, vec![Action::Pay(pay())]).unwrap();
    let ast = Action::AstIf(AstIf::new(cond, empty(), empty()));
    let mut out = base::Json::new();
    <Action as ActionDescribe>::to_json(&ast, &mut out);
    let json = out.into_string();
    assert!(json.contains("\"cond\":{\"kind\":25"), "{json}");
    let back = Action::from_json(&json, field::DecodeContext).unwrap();
    assert_eq!(back.encode(), ast.encode());
}

// --- nested() ------------------------------------------------------------------

#[test]
fn nested_returns_some_only_for_containers() {
    let sel = select(1, 1, vec![Action::Pay(pay())]);
    let nested = <Action as ActionConf>::nested(&sel).expect("AstSelect reports branches");
    assert_eq!(nested.depth_inc, 1);
    assert_eq!(nested.branches.len(), 1);
    assert_eq!(nested.flatten().len(), 1);

    let empty = || AstSelect::new(0, 0, vec![]).unwrap();
    let cond = AstSelect::new(1, 1, vec![Action::Pay(pay())]).unwrap();
    let ast_if = Action::AstIf(AstIf::new(cond, empty(), empty()));
    let nested = <Action as ActionConf>::nested(&ast_if).expect("AstIf reports branches");
    assert_eq!(nested.depth_inc, 2);
    assert_eq!(nested.branches.len(), 3);
    assert_eq!(nested.flatten().len(), 1, "only cond carries a child");

    let pay = Action::Pay(pay());
    assert!(<Action as ActionConf>::nested(&pay).is_none());
}

// --- req_sign recursion through containers --------------------------------------

#[test]
fn req_sign_recurses_into_ast_children() {
    let sel = select(
        1,
        1,
        vec![
            Action::Pay(pay()),
            Action::AstChild(AstChild::new(Uint1(1), Uint1(0))),
        ],
    );
    let need = <Action as ActionConf>::req_sign(&sel, &[]).unwrap();
    assert_eq!(
        need,
        vec![addr(9)],
        "leaf req_sign collected through the container"
    );
    let empty_if = Action::AstIf(AstIf::new(
        AstSelect::new(0, 0, vec![]).unwrap(),
        AstSelect::new(0, 0, vec![Action::Pay(pay())]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
    ));
    let need = <Action as ActionConf>::req_sign(&empty_if, &[]).unwrap();
    assert_eq!(need, vec![addr(9)]);
}

#[cfg(feature = "execute")]
mod exec_tests;

/// Compile-time assertions for the generated trait coverage.
const _: () = {
    const fn assert_wire<T: base::ActionWire>() {}
    let _ = assert_wire::<Action>;
    let _ = assert_wire::<AstSelect>;
    let _ = assert_wire::<AstIf>;
    const fn assert_describe<T: base::ActionDescribe>() {}
    let _ = assert_describe::<Action>;
    let _ = assert_describe::<AstSelect>;
    let _ = assert_describe::<AstIf>;
    let _ = assert_describe::<Pay>;
    let _ = assert_describe::<HostFn>;
    let _ = assert_describe::<Guarded>;
    #[cfg(feature = "execute")]
    const fn assert_exec<T: base::action::ActionDispatch>() {}
    #[cfg(feature = "execute")]
    let _ = assert_exec::<Action>;
    #[cfg(feature = "execute")]
    let _ = assert_exec::<AstSelect>;
    #[cfg(feature = "execute")]
    let _ = assert_exec::<AstIf>;
};
