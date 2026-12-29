use super::*;
use crate::fitshc::diagnostics::{reject, session};

#[test]
fn diagnose_container_annotation() {
    for (source, needle) in [
        (
            "list<",
            "unexpected end of input: expected container element",
        ),
        (
            "list<ref Point>",
            "`ref Point` cannot be used as a container element",
        ),
        ("list<list<u8>>", "nested container/tuple type"),
        ("list<nil>", "`nil` is not a valid container element"),
        ("map<bool,u8>", "`bool` is not a valid map key"),
        ("list<Missing>", "unknown container element type 'Missing'"),
        ("list<3>", "expected container element type in"),
        ("list<u8>>", "unexpected '>>' closing"),
        ("list<u8,u16>", "takes exactly one element type argument"),
        ("list<u8", "expected '>' to close"),
        ("ref list", "`ref` is exclusive to struct types"),
        ("ref Missing", "'Missing' is not a declared struct"),
        ("ref 1", "expected a declared struct name after"),
        ("tuple<u8>", "generic annotation is not supported"),
        ("map<u8 u16>", "expected ',' between key and value"),
    ] {
        reject(
            parse_type(&mut session(source, &crate::test_address_policy())),
            needle,
        );
    }
    assert_eq!(
        parse_type(&mut session("map<u8,u16>", &crate::test_address_policy())).unwrap(),
        Some(ValueTy::Compo)
    );
}

#[test]
fn diagnose_function_signature() {
    for (source, needle) in [
        ("f(", "args list not closed"),
        ("f(a u8)", "expected ':' or ',' after parameter 'a'"),
        ("f(a: Missing)", "unknown type for parameter 'a'"),
        ("f()->", "expected return type"),
        ("f()->Missing", "unknown return type"),
        ("f()->(u8", "expected ')' after return type"),
    ] {
        reject(
            parse_func_sig(&mut session(source, &crate::test_address_policy())),
            needle,
        );
    }
    reject(
        parse_func_body_tokens_spans(&mut session("{ return 1", &crate::test_address_policy())),
        "function body not closed",
    );
    assert!(parse_func_sig(&mut session("f(a:u8)->(u8)", &crate::test_address_policy())).is_ok());
}

#[test]
fn diagnose_function_modifiers() {
    for (source, needle) in [
        ("inner f", "reserved function modifier 'inner'"),
        ("view f", "reserved function modifier 'view'"),
        (
            "ircode bytecode f",
            "code modifier must appear at most once",
        ),
    ] {
        reject(
            parse_optional_code_modifier(
                &mut session(source, &crate::test_address_policy()),
                "function",
            ),
            needle,
        );
    }
    for (source, needle) in [
        ("function inner f()", "'function inner' is retired"),
        (
            "function inline inner f()",
            "'inline' and 'inner' never combine",
        ),
        (
            "function ircode external f()",
            "'external' must appear before code modifier",
        ),
        (
            "function external inline f()",
            "'inline' must appear directly after",
        ),
        ("function f(x:u8,y) { return x }", "mixes typed and untyped"),
        ("function bytecode f(x) { END }", "omits parameter types"),
    ] {
        reject(
            parse_function(
                &mut session(source, &crate::test_address_policy()),
                true,
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    reject(
        raw_bytecode_function(&[], Default::default()),
        "raw bytecode function body cannot be empty",
    );
    reject(
        asm_token_text(&Token::Character(b'x')),
        "in raw bytecode function",
    );
}

#[test]
fn diagnose_leaf_arguments() {
    for (source, needle) in [
        (
            "function external f()",
            "'function external' is not allowed in a lockscript",
        ),
        (
            "function f(a,b,c,d,e,g) { return 1 }",
            "at most 5 parameters",
        ),
        (
            "function f(a,b,c,d:u8) { return 1 }",
            "parameter 'd' is an asset payload",
        ),
        (
            "function f(a,b,c,d) { return 1 }",
            "requires a comparison on 'b'",
        ),
    ] {
        let mut s = session(source, &crate::test_address_policy());
        s.in_lockscript = true;
        reject(
            parse_function(&mut s, true, &crate::test_address_policy()),
            needle,
        );
    }
}

#[test]
fn diagnose_inline_declarations() {
    for (source, needle) in [
        ("function f()", "expected 'inline'"),
        ("function inline external f()", "'inline' cannot combine"),
        (
            "function inline f(a) {}",
            "parameter 'a' must declare its type",
        ),
        ("function inline f()", "requires an inline"),
    ] {
        reject(
            parse_inline_function(&mut session(source, &crate::test_address_policy())),
            needle,
        );
    }
    let mut s = session(
        "function inline f() {} function inline f() {}",
        &crate::test_address_policy(),
    );
    parse_inline_function(&mut s).unwrap();
    reject(
        parse_inline_function(&mut s),
        "already declared as a function or inline",
    );
    let mut s = session("function inline f() {}", &crate::test_address_policy());
    s.consts.push(("f".into(), crate::ir::push_num(1)));
    reject(parse_inline_function(&mut s), "already declared as a const");
    let mut s = session("function inline f() {}", &crate::test_address_policy());
    s.macros.push(crate::fitshc::state::MacroDef {
        name: "f".into(),
        params: vec![],
        body: vec![],
    });
    reject(parse_inline_function(&mut s), "already declared as a macro");
}

#[test]
fn diagnose_kernel_parameters() {
    for (source, needle) in [
        ("k(a:u8)", "parameter type must be bytes"),
        ("k(a:bytes,b:bytes)", "params must be empty or one bytes"),
        ("k()->u8", "return type must be bytes"),
        ("k(", "args list not closed"),
        ("k(a)", "expected ':' after arg name"),
        ("k() = ABSENT", "unknown const 'ABSENT'"),
        ("k() = 1", "requires bytes literal or const"),
    ] {
        reject(
            parse_rv64im_function(
                &mut session(source, &crate::test_address_policy()),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
    let many = (0..=crate::MAX_FUNC_PARAM_LEN)
        .map(|n| format!("x{n}:bytes"))
        .collect::<Vec<_>>()
        .join(",");
    reject(
        parse_rv64im_function(
            &mut session(&format!("k({many})"), &crate::test_address_policy()),
            &crate::test_address_policy(),
        ),
        "takes at most",
    );
    for (placeholder, needle) in [
        (false, "const 'K' is not bytes"),
        (true, "uses the value-less const 'K'"),
    ] {
        let mut s = session("k() = K", &crate::test_address_policy());
        s.consts.push(("K".into(), crate::ir::push_num(1)));
        s.placeholder_missing_consts = placeholder;
        if placeholder {
            s.placeholder_consts.push("K".into());
        }
        reject(
            parse_rv64im_function(&mut s, &crate::test_address_policy()),
            needle,
        );
    }
}
