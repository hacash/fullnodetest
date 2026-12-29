use super::*;
use crate::fitshc::diagnostics::{reject, session};
use crate::fitshc::tests_common::readable_addr;

#[test]
fn diagnose_top_level_structure() {
    for (source, needle) in [
        ("contract D {} contract D {}", "duplicate contract 'D'"),
        ("garbage", "expected a contract or lockscript declaration"),
        ("contract D {} 1", "after contract/lockscript end"),
        (
            "contract D {} debug sample {} debug sample {}",
            "duplicate debug section 'sample'",
        ),
        (
            "contract D {} debug sample {",
            "debug section 'sample' not closed",
        ),
        (
            "contract D {} include 1",
            "expected \"path\" after 'include'",
        ),
        (
            "contract D { lib L = 1 }",
            "declarations belong to debug segments only",
        ),
        ("contract D { 1 }", "in contract body"),
        ("contract D {", "never closed"),
    ] {
        reject(
            parse_top_level(
                &mut session(source, &crate::test_address_policy()),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    // The body reader also accepts a substream whose enclosing brace
    // was consumed by its caller, so a balanced EOF lacks a brace hint.
    let mut s = session("contract D {}", &crate::test_address_policy());
    s.idx = s.max;
    let err = parse_contract_body_item(&mut s, &crate::test_address_policy())
        .unwrap_err()
        .to_string();
    assert!(
        err.ends_with("unexpected EOF while parsing contract body"),
        "{err}"
    );
}

#[test]
fn diagnose_pragma_components() {
    for (source, needle) in [
        ("pragma other", "expected 'fitsh'"),
        ("pragma fitsh bad", "expected major version number"),
        ("pragma fitsh 1 0", "expected '.' in fitsh version"),
        ("pragma fitsh 2.0.0", "unsupported fitsh major version"),
        ("pragma fitsh 1.1.0", "requires newer compatible features"),
    ] {
        reject(
            parse_optional_pragma(&mut session(source, &crate::test_address_policy())),
            needle,
        );
    }
    parse_optional_pragma(&mut session(
        "pragma fitsh 1.0.0",
        &crate::test_address_policy(),
    ))
    .unwrap();
}

#[test]
fn diagnose_const_declarations() {
    for (source, needle) in [
        ("const X:list", "const type invalid"),
        ("const X", "has no default value and no type annotation"),
        (
            "const X:u8",
            "has no initial value and no override provides one",
        ),
    ] {
        reject(
            parse_const_item(
                &mut session(source, &crate::test_address_policy()),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    let mut s = session("const X=1 const X=2", &crate::test_address_policy());
    parse_const_item(&mut s, &crate::test_address_policy()).unwrap();
    reject(
        parse_const_item(&mut s, &crate::test_address_policy()),
        "duplicate const 'X'",
    );
    let mut s = session("const X=1", &crate::test_address_policy());
    s.addr_slot_names.push("X".into());
    reject(
        parse_const_item(&mut s, &crate::test_address_policy()),
        "already declared as a library/inherit",
    );
}

#[test]
fn diagnose_slot_addresses() {
    let (invalid, wallet) = readable_addr(0, 4);
    let (_, a) = readable_addr(1u8, 3);
    let (_, b) = readable_addr(1u8, 4);
    for (source, needle) in [
        (format!("library [L:{wallet}]"), "inline address"),
        ("library [L:1]".into(), "expected a contract address after"),
        ("library [L]".into(), "no address for library 'L'"),
        (format!("library [L:{a},L:{b}]"), "duplicate library 'L'"),
        (
            format!("library [L:{a},M:{a}]"),
            "duplicate library address",
        ),
    ] {
        reject(
            parse_library_item(
                &mut session(&source, &crate::test_address_policy()),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    let mut s = session("library [L]", &crate::test_address_policy());
    s.addr_overrides.push(("L".into(), invalid));
    reject(
        parse_library_item(&mut s, &crate::test_address_policy()),
        "address for library 'L' is not a contract address",
    );
    reject(
        parse_inherit_item(
            &mut session(
                &format!("inherit [L:{a},M:{a}]"),
                &crate::test_address_policy(),
            ),
            &crate::test_address_policy(),
        ),
        "duplicate inherit address",
    );
    let mut s = session(
        &format!("library [Last:{b}]"),
        &crate::test_address_policy(),
    );
    s.libs = (0..=USER_SLOT_MAX)
        .map(|i| (format!("L{i}"), readable_addr(1u8, i).0))
        .collect();
    reject(
        parse_library_item(&mut s, &crate::test_address_policy()),
        "too many contract libraries",
    );
    let mut s = session(
        &format!("inherit [Last:{b}]"),
        &crate::test_address_policy(),
    );
    s.inherit_addrs = (0..u8::MAX).map(|i| readable_addr(1u8, i).0).collect();
    reject(
        parse_inherit_item(&mut s, &crate::test_address_policy()),
        "too many inherit contracts",
    );
}

#[test]
fn diagnose_lockscript_items() {
    for (source, needle) in [
        ("inherit [L]", "'inherit' is not allowed"),
        ("abstract Change() {}", "'abstract' is not allowed"),
        ("function rv64im k()", "'function rv64im' is not allowed"),
    ] {
        let mut s = session(source, &crate::test_address_policy());
        s.in_lockscript = true;
        reject(
            parse_contract_body_item(&mut s, &crate::test_address_policy()),
            needle,
        );
    }
}

#[test]
fn diagnose_abstract_hook_signatures() {
    for (source, needle) in [
        (
            "abstract inline f()",
            "'inline' cannot combine with 'abstract'",
        ),
        ("abstract Change(x)", "parameter 'x' cannot omit its type"),
        ("abstract Change()->bytes", "return type must be integer"),
        ("abstract Change(a:u8) {}", "params length mismatch"),
        (
            "abstract PermitHACD(a:u8,b:u32,c:bytes) {}",
            "param 0 type mismatch",
        ),
    ] {
        reject(
            parse_abstract_hook_item(
                &mut session(source, &crate::test_address_policy()),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    reject(
        parse_top_level(
            &mut session(
                "struct Point { x:u8 } contract D { abstract Change(p:ref Point) {return 1} }",
                &crate::test_address_policy(),
            ),
            &crate::test_address_policy(),
        ),
        "reference-form struct 'ref Point'",
    );
    let mut s = session(
        "abstract Change() { return 1 } abstract Change() { return 1 }",
        &crate::test_address_policy(),
    );
    parse_abstract_hook_item(&mut s, &crate::test_address_policy()).unwrap();
    reject(
        parse_abstract_hook_item(&mut s, &crate::test_address_policy()),
        "duplicate abstract 'Change'",
    );
}

#[test]
fn diagnose_duplicate_functions() {
    let mut s = session(
        "function f() {return 1} function f() {return 2}",
        &crate::test_address_policy(),
    );
    parse_function_item(&mut s, &crate::test_address_policy()).unwrap();
    reject(
        parse_function_item(&mut s, &crate::test_address_policy()),
        "duplicate function 'f' signature",
    );
    let mut s = session(
        "rv64im k(a:bytes)->bytes { return a }",
        &crate::test_address_policy(),
    );
    s.userfunc_signs.insert(calc_func_sign("k"));
    reject(
        take_rv64im_func(&mut s, &crate::test_address_policy()),
        "duplicate rv64im function 'k' signature",
    );
    let tokens = session(
        "contract D { function rv64im k(a:Missing)->bytes { return a } }",
        &crate::test_address_policy(),
    )
    .tokens;
    reject(
        kernel_struct_env_for_kernel(&tokens, "k", crate::lang::syntax::GuardLevel::L2),
        "parameter type 'Missing' is not a declared struct",
    );
}

#[test]
fn diagnose_struct_field_grammar() {
    for (source, needle) in [
        ("struct S {", "struct 'S' is not closed"),
        ("struct S { x u8 }", "expected ':' after struct field 'x'"),
        (
            "struct S { x:ref S }",
            "a struct field cannot be `ref <Name>`",
        ),
        (
            "struct S { x:map }",
            "a struct field cannot be a container or tuple",
        ),
        ("struct S { x:nil }", "unsupported struct field type"),
        ("struct S { x:1 }", "struct field type format invalid"),
    ] {
        reject(
            parse_struct_decl(&mut session(source, &crate::test_address_policy())),
            needle,
        );
    }
    assert!(
        parse_struct_decl(&mut session(
            "struct S { x:u8 }",
            &crate::test_address_policy()
        ))
        .is_ok()
    );
}

#[test]
fn build_and_inspection_share_the_trailer_check() {
    let source = "contract D {} 1";
    let reason = "after contract/lockscript end";
    reject(
        crate::fitshc::compile(source, &crate::test_address_policy()),
        reason,
    );
    reject(
        crate::fitshc::compile_only_fn_at(
            "probe.fitsh",
            source,
            "f",
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        ),
        reason,
    );
}

#[test]
fn template_placeholders_cover_every_scalar_declaration() {
    for ty in [
        "u8", "u16", "u32", "u64", "u128", "bool", "bytes", "address",
    ] {
        let mut state = session(&format!("const X:{ty}"), &crate::test_address_policy());
        state.placeholder_missing_consts = true;
        parse_const_item(&mut state, &crate::test_address_policy()).unwrap();
        assert_eq!(state.placeholder_consts, ["X"]);
        assert_eq!(state.idx, state.max);
    }
    let mut state = session("const X:list", &crate::test_address_policy());
    state.placeholder_missing_consts = true;
    reject(
        parse_const_item(&mut state, &crate::test_address_policy()),
        "const type invalid",
    );
    assert!(state.placeholder_consts.is_empty());
}
