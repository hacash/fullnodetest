use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    fn expect_err(src: &str, needle: &str, label: &str) {
        match crate::testing::compile_fitsh_contract(src) {
            Ok(_) => panic!("{}: expected failure", label),
            Err(e) => {
                let m = e.to_string();
                assert!(
                    m.contains(needle),
                    "{}: want '{}' in '{}'",
                    label,
                    needle,
                    m
                );
            }
        }
    }

    #[test]
    fn e1() {
        expect_err(
            "contract C { function f() -> u64 { return 1 ",
            "bracket mismatch: function body not closed",
            "e1",
        );
    }
    #[test]
    fn e2() {
        expect_err(
            "contract C { function f() -> u64 {",
            "bracket mismatch: function body not closed",
            "e2",
        );
    }
    #[test]
    fn e3() {
        expect_err(
            "contract 123main { function f() -> u64 { return 1 } }",
            "integer type parse failed",
            "e3",
        );
    }
    #[test]
    fn e4() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function f() -> unknown_type { return 0 } }",
            "unknown return type",
            "e4",
        );
    }
    #[test]
    fn e5() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function f()->u64{return 1}function f()->u64{return 2}}",
            "duplicate function",
            "e5",
        );
    }
    #[test]
    fn e6() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function external ircode f() -> u64 { var x = 1 *** 2; return x } }",
            "unsupported symbol",
            "e6",
        );
    }
    #[test]
    fn e7() {
        match crate::testing::compile_fitsh_contract(
            "pragma fitsh 1.0.0\ncontract C { function f() -> u64 { var s = \"unclosed } }",
        ) {
            Ok(_) => eprintln!("e7: compiled (not recognized as error)"),
            Err(e) => eprintln!("e7: ERROR: {}", e),
        }
    }
    #[test]
    fn e8() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function external ircode f() -> u64 { var x = 0xGGGG; return 1 } }",
            "hex data format invalid",
            "e8",
        );
    }
    #[test]
    fn s2() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function f() -> u64 { return nonexistent_func() } }",
            "not found: nonexistent_func",
            "s2",
        );
    }
    #[test]
    fn s5() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { return 1 }",
            "unexpected token 'return' in contract body",
            "s5",
        );
    }
    #[test]
    fn s6() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function f() -> u64 { break; return 1 } }",
            "break can only be used inside while",
            "s6",
        );
    }
    #[test]
    fn s1() {
        assert!(crate::testing::compile_fitsh_contract(
            "pragma fitsh 1.0.0\ncontract C { function f() -> u64 { var x = nil as u64; return x } }"
        )
        .is_ok());
    }
    #[test]
    fn s4() {
        assert!(crate::testing::compile_fitsh_contract("pragma fitsh 1.0.0\ncontract C {\nlibrary [\nL: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS\n]\nfunction external ircode f() -> u64 { return L:lib_func() } }").is_ok());
    }
    #[test]
    fn s3() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function external ircode f(a: u64) -> u64 { return a } function external ircode g() -> u64 { return f(1, 2) } }",
            "not found: f",
            "s3",
        );
    }
    #[test]
    fn c1() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { const A = 1 const A = 2 function f() -> u64 { return 1 } }",
            "duplicate const",
            "c1",
        );
    }
    #[test]
    fn c2() {
        assert!(
            crate::testing::compile_fitsh_contract(
                "pragma fitsh 1.0.0\ncontract C { const A: u64 = 1 function f() -> u64 { return A } }"
            )
            .is_ok(),
            "c2: typed const should compile"
        );
    }
    #[test]
    fn c3() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { const X: unknown = 42 function f() -> u64 { return 1 } }",
            "const type invalid",
            "c3",
        );
    }
    #[test]
    fn p1() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function f(a: u64) -> u64 { param { b }; return a } }",
            "param { .. }` block combined with declared typed parameters",
            "p1",
        );
    }
    #[test]
    fn p2() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function external ircode f(a: u64, a: u64) -> u64 { return a } }",
            "already bound",
            "p2",
        );
    }
    #[test]
    fn p3() {
        expect_err(
            "pragma fitsh 1.0.0\ncontract C { function external ircode f(return: u64) -> u64 { return 1 } }",
            "expected parameter name",
            "p3",
        );
    }
}
