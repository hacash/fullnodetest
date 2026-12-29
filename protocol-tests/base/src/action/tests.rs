use field::{Amount, Satoshi};
use sys::{codes, errc};

use super::*;
use crate::testutil::{contract, privkey};

/// Scope admission matrix over the nine constants x three origins,
/// matching the spec §4.4 table exactly.
#[test]
fn scope_matrix_nine_constants_three_origins() {
    let cases = [
        (ActScope::TOP, true, false, false),
        (ActScope::TOP_ONLY, true, false, false),
        (ActScope::TOP_ONLY_CAN_WITH_GUARD, true, false, false),
        (ActScope::TOP_UNIQUE, true, false, false),
        (ActScope::AST, true, true, false),
        (ActScope::GUARD, true, true, false),
        (ActScope::TOP_GUARD_UNIQUE, true, false, false),
        (ActScope::CALL, true, true, true),
        (ActScope::CALL_ONLY, false, false, true),
    ];
    for (scope, top, ast, call) in cases {
        assert_eq!(scope.allows(ExecFrom::Top), top, "scope {:?} Top", scope);
        assert_eq!(scope.allows(ExecFrom::Ast), ast, "scope {:?} Ast", scope);
        assert_eq!(scope.allows(ExecFrom::Call), call, "scope {:?} Call", scope);
    }
}

/// Guard classification and the top-rule accessor.
#[test]
fn guard_and_top_rules() {
    assert_ne!(ActScope::AST, ActScope::GUARD);
    assert!(!ActScope::AST.is_guard());
    assert!(ActScope::GUARD.is_guard());
    assert!(ActScope::TOP_GUARD_UNIQUE.is_guard());
    assert_eq!(ActScope::TOP_ONLY.top_rule(), Some(TopRule::Only));
    assert_eq!(
        ActScope::TOP_ONLY_CAN_WITH_GUARD.top_rule(),
        Some(TopRule::OnlyCanWithGuard)
    );
    assert_eq!(ActScope::TOP_UNIQUE.top_rule(), Some(TopRule::Unique));
    assert_eq!(ActScope::CALL_ONLY.top_rule(), None);
    assert_eq!(ActScope::default(), ActScope::TOP);
}

/// ExecFrom names stay stable (error message contract).
#[test]
fn exec_from_names() {
    assert_eq!(ExecFrom::Top.name(), "TOP");
    assert_eq!(ExecFrom::Call.name(), "CALL");
    assert_eq!(ExecFrom::Ast.name(), "AST");
    assert_eq!(ExecFrom::Top.to_string(), "TOP");
}

/// Pointer resolution: Addr passes through, Ptr indexes the tx address
/// table, out-of-range is a not_found error.
#[test]
fn ptr_resolution() {
    let table = vec![contract(2), privkey(3)];
    assert_eq!(
        resolve_ptr(&AddrOrPtr::Addr(contract(9)), &table).unwrap(),
        contract(9)
    );
    assert_eq!(
        resolve_ptr(&AddrOrPtr::from_ptr(0), &table).unwrap(),
        contract(2)
    );
    assert_eq!(
        resolve_ptr(&AddrOrPtr::from_ptr(1), &table).unwrap(),
        privkey(3)
    );
    let e = resolve_ptr(&AddrOrPtr::from_ptr(5), &table).unwrap_err();
    assert!(e.is(codes::NOT_FOUND));
}

/// Intent endpoints: None falls back to main, Some resolves against the
/// table, mixed sides resolve independently.
#[test]
fn intent_endpoint_resolution() {
    let main = privkey(1);
    let a = contract(2);
    let b = privkey(3);
    let intent_of = |from: Option<AddrOrPtr>, to: Option<AddrOrPtr>| TransferIntent {
        from,
        to,
        asset: TransferAsset::Hac(Amount::mei(1)),
    };

    let (f, t) = intent_of(None, None)
        .resolve_with(main, |_| Err(errc(codes::NOT_FOUND, "should not resolve")))
        .unwrap();
    assert_eq!((f, t), (main, main));

    let (f, t) = intent_of(Some(AddrOrPtr::Addr(a)), Some(AddrOrPtr::Addr(b)))
        .resolve_with(main, |p| resolve_ptr(p, &[]))
        .unwrap();
    assert_eq!((f, t), (a, b));

    let table = vec![a];
    let (f, t) = intent_of(Some(AddrOrPtr::from_ptr(0)), None)
        .resolve_with(main, |p| resolve_ptr(p, &table))
        .unwrap();
    assert_eq!((f, t), (a, main));

    // intent_against mirrors resolve_with offline.
    let (f, t) = intent_against(&intent_of(None, Some(AddrOrPtr::Addr(b))), &main, &table).unwrap();
    assert_eq!((f, t), (main, b));
}

#[test]
fn operation_preserves_transfer_identity() {
    let t = ResolvedTransfer {
        from: privkey(1),
        to: contract(2),
        asset: TransferAsset::Sat(Satoshi::from(5)),
        action_kind: 7,
    };
    let AccountOperation::Transfer(actual) = AccountOperation::Transfer(t.clone());
    assert_eq!(actual, t);
}

/// RepeatShape carries the expansion numbers.
#[test]
fn repeat_shape_shape() {
    let shape = RepeatShape {
        repeats: 200,
        cells: 4,
    };
    assert_eq!(shape.repeats, 200);
    assert_eq!(shape.cells, 4);
}
