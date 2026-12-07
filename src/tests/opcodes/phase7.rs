use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {

    #[test]
    fn compile_1_deep_nesting() {
        let mut s =
            "pragma fitsh 1.0.0\ncontract D{\nfunction external ircode f()->u64{\nvar x=0\n"
                .to_string();
        for i in 0..35 {
            s.push_str(&format!("if x=={} {{\n", i));
        }
        s.push_str("return 1\n");
        for _ in 0..35 {
            s.push_str("}\n");
        }
        s.push_str("}\n}\n");
        match crate::testing::compile_fitsh_contract(&s) {
            Ok(_) => eprintln!("COMPILE.1: compiled"),
            Err(e) => eprintln!("COMPILE.1: rejected: {}", e),
        }
    }

    #[test]
    fn compile_2_circular_lib() {
        for (src, name) in [
            (
                "pragma fitsh 1.0.0\ncontract A{library[X:{{B}}]\nfunction external ircode f()->u64{return 1}}",
                "A",
            ),
            (
                "pragma fitsh 1.0.0\ncontract B{library[X:{{A}}]\nfunction external ircode g()->u64{return 1}}",
                "B",
            ),
        ] {
            match crate::testing::compile_fitsh_contract(src) {
                Ok(_) => eprintln!("COMPILE.2: {} compiled", name),
                Err(e) => eprintln!("COMPILE.2: {}: {}", name, e),
            }
        }
    }

    #[test]
    fn compile_3_dup_inherit_lib() {
        let s = "pragma fitsh 1.0.0\ncontract X{inherit[Z:{{B}}]library[Z:{{B}}]\nfunction external ircode f()->u64{return 1}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("COMPILE.3: not caught"),
            Err(e) => eprintln!("COMPILE.3: {}", e),
        }
    }

    #[test]
    fn compile_4_256_inherits() {
        let a: Vec<String> = (0..256).map(|i| format!("I{}:{{X{}}}", i, i)).collect();
        let s = format!(
            "pragma fitsh 1.0.0\ncontract M{{inherit[{}]\nfunction external ircode f()->u64{{return 1}}}}",
            a.join(",")
        );
        match crate::testing::compile_fitsh_contract(&s) {
            Ok(_) => eprintln!("COMPILE.4: compiled"),
            Err(e) => eprintln!("COMPILE.4: {}", e),
        }
    }

    #[test]
    fn compile_5_256_libs() {
        let l: Vec<String> = (0..256).map(|i| format!("L{}:{{X{}}}", i, i)).collect();
        let s = format!(
            "pragma fitsh 1.0.0\ncontract M{{library[{}]\nfunction external ircode f()->u64{{return 1}}}}",
            l.join(",")
        );
        match crate::testing::compile_fitsh_contract(&s) {
            Ok(_) => eprintln!("COMPILE.5: compiled"),
            Err(e) => eprintln!("COMPILE.5: {}", e),
        }
    }

    #[test]
    fn compile_6_dup_func() {
        let s = "pragma fitsh 1.0.0\ncontract C{\nfunction external ircode f()->u64{return 1}\nfunction external ircode f()->u64{return 2}\n}";
        let r = crate::testing::compile_fitsh_contract(s);
        match r {
            Ok(_) => panic!("expected failure"),
            Err(e) => assert!(
                e.to_string().contains("duplicate"),
                "expected duplicate error: {}",
                e
            ),
        }
    }

    #[test]
    fn compile_6b_dup_const() {
        let s = "pragma fitsh 1.0.0\ncontract C{\nconst A = 1\nconst A = 2\nfunction external ircode f()->u64{return 1}\n}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("COMPILE.6b: not caught"),
            Err(e) => eprintln!("COMPILE.6b: {}", e),
        }
    }

    #[test]
    fn lang_stack_1_if_else() {
        let s = "pragma fitsh 1.0.0\ncontract SB{\nfunction external ircode f(x:u64)->u64{\nif x==0{\nreturn 10\n}else{\nreturn 20\n}\n}\n}";
        let r = crate::testing::compile_fitsh_contract(s);
        match r {
            Ok(_) => eprintln!("if/else compiled"),
            Err(e) => eprintln!("if/else error: {}", e),
        }
    }

    #[test]
    fn lang_stack_2_while_break() {
        let s = "pragma fitsh 1.0.0\ncontract LB{function external ircode f(n:u64)->u64{var i=0;while i<n{if i==5{break};i=i+1};return i}}";
        assert!(
            crate::testing::compile_fitsh_contract(s).is_ok(),
            "while+break"
        );
    }

    #[test]
    fn lang_stack_3_block() {
        let s = "pragma fitsh 1.0.0\ncontract BL{function external ircode f()->u64{var x=10;var y=x+5;return y}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok(), "block");
    }

    #[test]
    fn lang_stack_4_choose_nil() {
        let s = "pragma fitsh 1.0.0\ncontract CH{function external ircode f(c:u64)->u64{var r=choose(c==0,nil,42);if r is nil{return 0};return r as u64}}";
        assert!(
            crate::testing::compile_fitsh_contract(s).is_ok(),
            "choose nil"
        );
    }

    #[test]
    fn compile_return_top() {
        match crate::testing::compile_fitsh_contract(
            "pragma fitsh 1.0.0\ncontract T{return 1\nfunction external ircode f()->u64{return 1}}",
        ) {
            Ok(_) => eprintln!("return top: OK"),
            Err(e) => eprintln!("return top: {}", e),
        }
    }

    #[test]
    fn compile_bad_const() {
        match crate::testing::compile_fitsh_contract(
            "pragma fitsh 1.0.0\ncontract B{const X: bad = 42\nfunction external ircode f()->u64{return 1}}",
        ) {
            Ok(_) => eprintln!("bad const: OK"),
            Err(e) => eprintln!("bad const: {}", e),
        }
    }

    #[test]
    fn compile_no_pragma() {
        match crate::testing::compile_fitsh_contract(
            "contract NP{function external ircode f()->u64{return 1}}",
        ) {
            Ok(_) => eprintln!("no pragma: OK"),
            Err(e) => eprintln!("no pragma: {}", e),
        }
    }

    #[test]
    fn compile_dup_inherit_name() {
        let s = "pragma fitsh 1.0.0\ncontract C{inherit[A:{{X}},A:{{Y}}]\nfunction external ircode f()->u64{return 1}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("dup inherit: OK"),
            Err(e) => eprintln!("dup inherit: {}", e),
        }
    }

    #[test]
    fn compile_type_annotated_var() {
        let s = "pragma fitsh 1.0.0\ncontract T{function external ircode f()->u64{var x:u64=42;return x}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("typed var: OK"),
            Err(e) => eprintln!("typed var: {}", e),
        }
    }

    #[test]
    fn compile_cast_as_bytes() {
        let s = "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var x=42 as u64;return x}}";
        match crate::testing::compile_fitsh_contract(s) {
            Ok(_) => eprintln!("as cast: OK"),
            Err(e) => eprintln!("as cast: {}", e),
        }
    }

    #[test]
    fn compile_tuple_index() {
        let s = "pragma fitsh 1.0.0\ncontract T{function external ircode f()->u64{var t=tuple { 10,20 };var v=item_get(t,1);return v as u64}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok(), "tuple");
    }

    #[test]
    fn compile_list_ops() {
        let s = "pragma fitsh 1.0.0\ncontract L{function external ircode f()->u64{var li=[];append(li,1);append(li,2);return length(li)as u64}}";
        assert!(
            crate::testing::compile_fitsh_contract(s).is_ok(),
            "list ops"
        );
    }
}
