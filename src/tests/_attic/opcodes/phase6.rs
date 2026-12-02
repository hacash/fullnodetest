use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*};
    fn bc(inst: Bytecode) -> u8 {
        inst as u8
    }

    #[test]
    fn deploy_1_empty_contract() {
        match crate::testing::compile_fitsh_contract("pragma fitsh 1.0.0\ncontract Empty {}") {
            Ok(_) => eprintln!("empty contract compiles"),
            Err(e) => eprintln!("empty contract rejected: {}", e),
        }
    }

    #[test]
    fn deploy_3_same_name_diff_code() {
        let a = "pragma fitsh 1.0.0\ncontract D{function external ircode f()->u64{return 1}}";
        let b = "pragma fitsh 1.0.0\ncontract D{function external ircode g()->u64{return 2}}";
        assert!(crate::testing::compile_fitsh_contract(a).is_ok());
        assert!(crate::testing::compile_fitsh_contract(b).is_ok());
    }

    #[test]
    fn deploy_4_identical_source() {
        let s = "pragma fitsh 1.0.0\ncontract I{function external ircode p()->u64{return 1}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok());
        assert!(crate::testing::compile_fitsh_contract(s).is_ok());
    }

    #[test]
    fn integ_4_indep_contracts() {
        let a = "pragma fitsh 1.0.0\ncontract A{function external ircode w()->u64{var o=storage_load(\"k\");if o is nil{storage_new(\"k\",\"a\",100)}else{storage_edit(\"k\",\"a\")};return 1}}";
        let b = "pragma fitsh 1.0.0\ncontract B{function external ircode w()->u64{var o=storage_load(\"k\");if o is nil{storage_new(\"k\",\"b\",100)}else{storage_edit(\"k\",\"b\")};return 1}}";
        assert!(crate::testing::compile_fitsh_contract(a).is_ok());
        assert!(crate::testing::compile_fitsh_contract(b).is_ok());
    }

    #[test]
    fn integ_1_single_contract() {
        let s = "pragma fitsh 1.0.0\ncontract S{function external ircode p()->u64{return 42}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok());
    }

    #[test]
    fn isolation_memory() {
        let c1 = vec![
            bc(PBUF),
            1,
            b'k',
            bc(PBUF),
            1,
            b'v',
            bc(MPUT),
            bc(P0),
            bc(RET),
        ];
        assert!(execute_bytecode(&c1).is_ok());
        let c2 = vec![bc(PBUF), 1, b'k', bc(MGET), bc(TNIL), bc(RET)];
        let r2 = execute_bytecode(&c2).expect("mem get");
        eprintln!("memory isolation: {:?}", r2);
    }

    #[test]
    fn isolation_global() {
        let c1 = vec![bc(PBUF), 1, b'k', bc(PU8), 42, bc(GPUT), bc(P0), bc(RET)];
        assert!(execute_bytecode(&c1).is_ok());
        let c2 = vec![bc(PBUF), 1, b'k', bc(GGET), bc(TNIL), bc(RET)];
        let r2 = execute_bytecode(&c2).expect("global get");
        eprintln!("global isolation: {:?}", r2);
    }

    #[test]
    fn op_join_3() {
        let c = vec![
            bc(PBUFL),
            0,
            2,
            b'a',
            b'b',
            bc(PBUFL),
            0,
            1,
            b'c',
            bc(PBUFL),
            0,
            1,
            b'd',
            bc(JOIN),
            3,
            bc(RET),
        ];
        let r = execute_bytecode(&c).expect("JOIN 3");
        eprintln!("JOIN(ab,c,d) = {:?}", r);
    }

    #[test]
    fn op_join_5() {
        let mut c = vec![];
        for &b in b"abcde" {
            c.extend_from_slice(&[bc(PBUFL), 0, 1, b]);
        }
        c.extend_from_slice(&[bc(JOIN), 5, bc(RET)]);
        let r = execute_bytecode(&c).expect("JOIN 5");
        eprintln!("JOIN(a..e) = {:?}", r);
    }

    #[test]
    fn op_cut_mid() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(PU8),
            1,
            bc(PU8),
            3,
            bc(CUT),
            bc(RET),
        ];
        let r = execute_bytecode(&c).expect("CUT");
        eprintln!("CUT(hello,1,3) = {:?}", r);
    }

    #[test]
    fn op_cut_zero() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(P0),
            bc(PU8),
            2,
            bc(CUT),
            bc(RET),
        ];
        let r = execute_bytecode(&c).expect("CUT 0");
        eprintln!("CUT(hello,0,2) = {:?}", r);
    }

    #[test]
    fn op_left() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(LEFT),
            2,
            bc(RET),
        ];
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op_right() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(RIGHT),
            2,
            bc(RET),
        ];
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op_ldrop() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(LDROP),
            2,
            bc(RET),
        ];
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op_rdrop() {
        let c = vec![
            bc(PBUFL),
            0,
            5,
            b'h',
            b'e',
            b'l',
            b'l',
            b'o',
            bc(RDROP),
            2,
            bc(RET),
        ];
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op_byte() {
        let c = vec![
            bc(PBUFL),
            0,
            3,
            b'a',
            b'b',
            b'c',
            bc(PU8),
            1,
            bc(BYTE),
            bc(RET),
        ];
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op_byte_oob() {
        let c = vec![
            bc(PBUFL),
            0,
            3,
            b'a',
            b'b',
            b'c',
            bc(PU8),
            99,
            bc(BYTE),
            bc(RET),
        ];
        match execute_bytecode(&c) {
            Err(e) => eprintln!("BYTE OOB: {:?}: {}", e.0, e.1),
            Ok(v) => eprintln!("BYTE OOB returned: {:?}", v),
        }
    }

    #[test]
    fn op_join_2bufs() {
        let c = vec![
            bc(PBUFL),
            0,
            3,
            b'a',
            b'b',
            b'c',
            bc(PBUFL),
            0,
            2,
            b'd',
            b'e',
            bc(PBUFL),
            0,
            1,
            b'x',
            bc(JOIN),
            3,
            bc(RET),
        ];
        let r = execute_bytecode(&c).expect("JOIN 2+dummy");
        eprintln!("JOIN(abc,de,x) = {:?}", r);
    }
}
