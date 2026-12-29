use super::*;
use crate::fitshc::diagnostics::{reject, session};

#[test]
fn diagnose_flavor_structure() {
    for (source, needle) in [
        (
            "contract D { function debug f(a:u8) {} function release f(a:u16) {} }",
            "signatures differ token by token",
        ),
        (
            "contract D { define m()",
            "macro definition has no '{' body",
        ),
        ("contract D { define m() {", "macro body not closed"),
        (
            "contract D { function debug f() = 1 }",
            "marked function requires an inline",
        ),
        ("contract D { function f() {", "function body not closed"),
        (
            "contract D { function f() { if true } }",
            "if statement missing '{' block",
        ),
        (
            "contract D { function f() { if true {} else } }",
            "else branch missing '{' block",
        ),
        (
            "contract D { function f() { while true } }",
            "while statement missing '{' block",
        ),
    ] {
        let s = session(source, &crate::test_address_policy());
        reject(
            strip_for_flavor(s.tokens, s.spans, Flavor::Debug, None),
            needle,
        );
    }
}

#[test]
fn diagnose_flavor_bracket_types() {
    let s = session("(a", &crate::test_address_policy());
    let mut stripper = Stripper {
        toks: &s.tokens,
        spans: &s.spans,
        out: vec![],
        out_spans: vec![],
        flavor: Flavor::Debug,
        file: None,
        files: vec![],
        info: FlavorInfo::default(),
        marked: vec![],
        contract: String::new(),
    };
    reject(
        stripper.copy_balanced(0, '<'),
        "internal: unsupported bracket",
    );
    reject(
        stripper.copy_balanced(0, '('),
        "bracket not closed (missing ')')",
    );
}
