use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*, ItrErrCode, verify_bytecodes};

    fn bc(inst: Bytecode) -> u8 {
        inst as u8
    }
    fn rej(c: &[u8], w: ItrErrCode, d: &str) {
        let e = verify_bytecodes(c).unwrap_err();
        assert_eq!(e.0, w, "{}: want {:?}, got {:?}: {}", d, w, e.0, e.1);
    }

    #[test]
    fn s1_add() {
        rej(&[bc(ADD), bc(RET)], ItrErrCode::StackError, "ADD");
    }
    #[test]
    fn s2_sub() {
        rej(&[bc(SUB), bc(RET)], ItrErrCode::StackError, "SUB");
    }
    #[test]
    fn s4_swap() {
        rej(&[bc(SWAP), bc(RET)], ItrErrCode::StackError, "SWAP");
    }
    #[test]
    fn s6_insert() {
        rej(&[bc(INSERT), bc(RET)], ItrErrCode::StackError, "INSERT");
    }
    #[test]
    fn s7_snew() {
        rej(&[bc(SNEW), bc(RET)], ItrErrCode::StackError, "SNEW");
    }
    #[test]
    fn s7_sedit() {
        rej(&[bc(SEDIT), bc(RET)], ItrErrCode::StackError, "SEDIT");
    }
    #[test]
    fn s7_sdel() {
        rej(&[bc(SDEL), bc(RET)], ItrErrCode::StackError, "SDEL");
    }
    #[test]
    fn s_mul() {
        rej(&[bc(MULDIV), bc(RET)], ItrErrCode::StackError, "MULDIV");
    }
    #[test]
    fn s_mod() {
        rej(&[bc(ADDMOD), bc(RET)], ItrErrCode::StackError, "ADDMOD");
    }

    #[test]
    fn s3_dup_rt() {
        assert_eq!(
            execute_bytecode(&[bc(DUP), bc(RET)]).unwrap_err().0,
            ItrErrCode::StackError
        );
    }
    #[test]
    fn s_sload_rt() {
        assert_eq!(
            execute_bytecode(&[bc(SLOAD), bc(RET)]).unwrap_err().0,
            ItrErrCode::StackError
        );
    }

    #[test]
    fn s5_packlist_0() {
        match execute_bytecode(&[bc(P0), bc(PACKLIST), bc(RET)]) {
            Ok(v) => eprintln!("PACKLIST 0 items: {:?}", v),
            Err(e) => eprintln!("PACKLIST 0 items: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn t1_tis_255() {
        rej(
            &[bc(PU8), 42, bc(TIS), 255, bc(RET)],
            ItrErrCode::InstParamsErr,
            "TIS 255",
        );
    }
    #[test]
    fn t1_tis_7() {
        rej(
            &[bc(PU8), 42, bc(TIS), 7, bc(RET)],
            ItrErrCode::InstParamsErr,
            "TIS 7",
        );
    }
    #[test]
    fn t1_tis_u8_ok() {
        assert!(verify_bytecodes(&[bc(PU8), 42, bc(TIS), 2, bc(RET)]).is_ok());
    }
    #[test]
    fn t2_cto_0() {
        rej(
            &[bc(PU8), 42, bc(CTO), 0, bc(RET)],
            ItrErrCode::InstParamsErr,
            "CTO->",
        );
    }
    #[test]
    fn t2_cto_u64_ok() {
        assert!(
            verify_bytecodes(&[bc(PBUF), 8, 0, 0, 0, 0, 0, 0, 0, 42, bc(CTO), 5, bc(RET)]).is_ok()
        );
    }

    #[test]
    fn f_fin2_255() {
        rej(
            &[bc(P0), bc(P0), bc(FIN2), 255, bc(END)],
            ItrErrCode::InstParamsErr,
            "FIN2 255",
        );
    }
    #[test]
    fn f_finp3_255() {
        rej(
            &[bc(P0), bc(P0), bc(P0), bc(FINP3), 255, bc(END)],
            ItrErrCode::InstParamsErr,
            "FINP3 255",
        );
    }
    #[test]
    fn f_finpow3_255() {
        rej(
            &[bc(P0), bc(P0), bc(P0), bc(FINPOW3), 255, bc(END)],
            ItrErrCode::InstParamsErr,
            "FINPOW3 255",
        );
    }
    #[test]
    fn f_valid_fin2() {
        let mut c = vec![];
        for v in [10u128, 2u128] {
            c.extend_from_slice(&[bc(PBUF), 16]);
            c.extend_from_slice(&v.to_be_bytes());
            c.push(bc(CU128));
        }
        c.extend_from_slice(&[bc(FIN2), 0, bc(RET)]);
        assert!(verify_bytecodes(&c).is_ok());
    }

    #[test]
    fn a_action_1_ok() {
        assert!(verify_bytecodes(&[bc(ACTION), 1, bc(PU8), 42, bc(RET)]).is_ok());
    }
    #[test]
    fn a_action_255() {
        rej(
            &[bc(ACTION), 255, bc(RET)],
            ItrErrCode::InstParamsErr,
            "ACTION 255",
        );
    }
    #[test]
    fn a_actview_255() {
        rej(
            &[bc(ACTVIEW), 255, bc(RET)],
            ItrErrCode::InstParamsErr,
            "ACTVIEW 255",
        );
    }
    #[test]
    fn a_actenv_255() {
        rej(
            &[bc(ACTENV), 255, bc(RET)],
            ItrErrCode::InstParamsErr,
            "ACTENV 255",
        );
    }

    #[test]
    fn v_add_ret() {
        assert!(verify_bytecodes(&[bc(PU8), 1, bc(PU8), 2, bc(ADD), bc(RET)]).is_ok());
    }
    #[test]
    fn v_snew_ret() {
        assert!(
            verify_bytecodes(&[
                bc(PBUF),
                1,
                b'k',
                bc(PBUF),
                1,
                b'v',
                bc(PU8),
                100,
                bc(SNEW),
                bc(P0),
                bc(RET)
            ])
            .is_ok()
        );
    }
    #[test]
    fn v_pushend() {
        assert!(verify_bytecodes(&[bc(PNIL), bc(END)]).is_ok());
    }
}
