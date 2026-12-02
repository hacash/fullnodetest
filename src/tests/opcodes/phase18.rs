use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
fn many_funcs(n: u32) -> String {
    let mut s = "pragma fitsh 1.0.0\ncontract MF{\n".to_string();
    for i in 0..n {
        s.push_str(&format!(
            "function external ircode f{}()->u64{{return {}}}\n",
            i, i
        ));
    }
    s.push_str("}\n");
    s
}

#[cfg(test)]
mod unit_tests {

    #[test]
    fn depl_1_empty() {
        match crate::testing::compile_fitsh_contract("pragma fitsh 1.0.0\ncontract Empty{}") {
            Ok(_) => eprintln!("DEPL.1: empty compiles"),
            Err(e) => eprintln!("DEPL.1: rejected: {}", e),
        }
    }

    #[test]
    fn depl_2_one_vs_fifty() {
        let one = super::many_funcs(1);
        let fifty = super::many_funcs(50);
        assert!(
            crate::testing::compile_fitsh_contract(&one).is_ok(),
            "1 func"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&fifty).is_ok(),
            "50 funcs"
        );

        let s1 = format!(
            "{:?}",
            crate::testing::compile_fitsh_contract(&one)
                .unwrap()
                .0
                .into_sto()
        );
        let s2 = format!(
            "{:?}",
            crate::testing::compile_fitsh_contract(&fifty)
                .unwrap()
                .0
                .into_sto()
        );
        eprintln!("DEPL.2: 1-func={}bytes 50-func={}bytes", s1.len(), s2.len());
        assert!(s2.len() > s1.len(), "50 funcs should be larger than 1 func");
    }

    #[test]
    fn depl_3_large_body() {
        let small = format!(
            "pragma fitsh 1.0.0\ncontract C{{function external ircode f()->bytes{{return \"{}\"}}}}",
            "A".repeat(100)
        );
        assert!(
            crate::testing::compile_fitsh_contract(&small).is_ok(),
            "small body"
        );
        let big = format!(
            "pragma fitsh 1.0.0\ncontract C{{function external ircode f()->bytes{{return \"{}\"}}}}",
            "A".repeat(2000)
        );
        match crate::testing::compile_fitsh_contract(&big) {
            Ok(_) => eprintln!("DEPL.3: 2000B body compiled"),
            Err(e) => eprintln!("DEPL.3: 2000B: {}", e),
        }
    }

    #[test]
    fn depl_8_lib_addr() {
        let s = "pragma fitsh 1.0.0\ncontract C{library[H:emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]\nfunction external ircode f()->u64{return 1}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("DEPL.8: lib addr compiles"),
            Err(e) => eprintln!("DEPL.8: {}", e),
        }
    }

    #[test]
    fn depl_9_inherit_addr() {
        let s = "pragma fitsh 1.0.0\ncontract C{inherit[X:emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]\nfunction external ircode f()->u64{return 1}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("DEPL.9: inherit addr compiles"),
            Err(e) => eprintln!("DEPL.9: {}", e),
        }
    }

    #[test]
    fn depl_10_two_versions() {
        let v1 = "pragma fitsh 1.0.0\ncontract V{function external ircode v()->u64{return 1}}";
        let v2 = "pragma fitsh 1.0.0\ncontract V{function external ircode v()->u64{return 2}}";
        assert!(crate::testing::compile_fitsh_contract(v1).is_ok(), "V1");
        assert!(crate::testing::compile_fitsh_contract(v2).is_ok(), "V2");
        eprintln!("DEPL.10: V1 and V2 compile");
    }

    #[test]
    fn depl_11_same_src() {
        let src = "pragma fitsh 1.0.0\ncontract S{function external ircode f()->u64{return 1}}";
        let r1 = format!(
            "{:?}",
            crate::testing::compile_fitsh_contract(src)
                .unwrap()
                .0
                .into_sto()
        );
        let r2 = format!(
            "{:?}",
            crate::testing::compile_fitsh_contract(src)
                .unwrap()
                .0
                .into_sto()
        );
        assert_eq!(r1, r2, "same src ->same output");
        eprintln!("DEPL.11: identical output confirmed");
    }

    #[test]
    fn depl_12_five_libs() {
        let a = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
        let libs = (0..5)
            .map(|i| format!("L{}:{}", i, a))
            .collect::<Vec<_>>()
            .join(",");
        let s = format!(
            "pragma fitsh 1.0.0\ncontract C{{library[{}]\nfunction external ircode f()->u64{{return 1}}}}",
            libs
        );
        match crate::testing::compile_fitsh_contract(&s) {
            Ok(_) => eprintln!("DEPL.12: 5 libs compiles"),
            Err(e) => eprintln!("DEPL.12: {}", e),
        }
    }

    #[test]
    fn depl_13_inherit_3() {
        let a = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
        let b = "pragma fitsh 1.0.0
contract B{function external ircode bp()->u64{return 10}}";
        let c = format!(
            "pragma fitsh 1.0.0\ncontract C{{\ninherit[\nX:{}\n]\nfunction external ircode cp()->u64{{return 1}}}}",
            a
        );
        let g = format!(
            "pragma fitsh 1.0.0\ncontract G{{\ninherit[\nX:{}\n]\nfunction external ircode gp()->u64{{return 1}}}}",
            a
        );
        assert!(crate::testing::compile_fitsh_contract(&b).is_ok(), "B");
        assert!(crate::testing::compile_fitsh_contract(&c).is_ok(), "C");
        assert!(crate::testing::compile_fitsh_contract(&g).is_ok(), "G");
    }

    #[test]
    fn depl_14_const() {
        let s = "pragma fitsh 1.0.0\ncontract C{const X: u64 = 42\nfunction external ircode f()->u64{return X}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("DEPL.14: const compiles"),
            Err(e) => eprintln!("DEPL.14: {}", e),
        }
    }

    #[test]
    fn depl_15_no_pragma() {
        match crate::testing::compile_fitsh_contract(
            "contract NP{function external ircode f()->u64{return 1}}",
        ) {
            Ok(_) => eprintln!("DEPL.15: no pragma compiles"),
            Err(e) => eprintln!("DEPL.15: {}", e),
        }
    }
}
