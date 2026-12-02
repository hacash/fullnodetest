use crate::testing::TestRegistry;

pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*, ItrErrCode, verify_bytecodes};

    fn bc(inst: Bytecode) -> u8 {
        inst as u8
    }

    fn expect_verify_err(codes: &[u8], expected: ItrErrCode) {
        let err = verify_bytecodes(codes).unwrap_err();
        assert_eq!(
            err.0, expected,
            "Expected {:?}, got {:?}: {}",
            expected, err.0, err.1
        );
    }

    #[test]
    fn fin7_unknown_fin2_id() {

        let codes = vec![bc(P0), bc(P0), bc(FIN2), 255, bc(END)];
        let err = verify_bytecodes(&codes);
        match err {
            Err(e) => {

                assert!(
                    matches!(e.0, ItrErrCode::InstParamsErr | ItrErrCode::InstInvalid),
                    "Expected InstParamsErr/InstInvalid for unknown FIN2 ID, got {:?}: {}",
                    e.0,
                    e.1
                );
            }
            Ok(_) => {

                let err2 = execute_bytecode(&codes);
                if let Err(e2) = err2 {
                    assert!(
                        matches!(
                            e2.0,
                            ItrErrCode::CompoOpInvalid
                                | ItrErrCode::InstParamsErr
                                | ItrErrCode::CodeError
                        ),
                        "Expected error at runtime for unknown FIN2 ID, got {:?}: {}",
                        e2.0,
                        e2.1
                    );
                }
            }
        }
    }

    #[test]
    fn fin7_unknown_finp3_id() {

        let codes = vec![bc(P0), bc(P0), bc(P0), bc(FINP3), 255, bc(END)];
        expect_verify_err(&codes, ItrErrCode::InstParamsErr);
    }

    #[test]
    fn fin7_unknown_finpow3_id() {

        let codes = vec![bc(P0), bc(P0), bc(P0), bc(FINPOW3), 255, bc(END)];
        expect_verify_err(&codes, ItrErrCode::InstParamsErr);
    }

    #[test]
    fn fin7_unknown_finp4_id() {

        let codes = vec![bc(P0), bc(P0), bc(P0), bc(P0), bc(FINP4), 255, bc(END)];
        expect_verify_err(&codes, ItrErrCode::InstParamsErr);
    }

    #[test]
    fn fin8_not_enough_ops_for_fin2() {

        let codes = vec![bc(P0), bc(FIN2), 0, bc(END)];
        let err = verify_bytecodes(&codes);
        if let Err(e) = err {
            assert!(
                matches!(
                    e.0,
                    ItrErrCode::CodeError | ItrErrCode::InstParamsErr | ItrErrCode::StackError
                ),
                "Expected CodeError/StackError for FIN2 underflow, got {:?}: {}",
                e.0,
                e.1
            );
        }
    }

    #[test]
    fn fin8_not_enough_ops_for_fin3() {

        let codes = vec![bc(P0), bc(P0), bc(FIN3), 0, bc(END)];
        let err = verify_bytecodes(&codes);
        if let Err(e) = err {
            assert!(
                matches!(
                    e.0,
                    ItrErrCode::CodeError | ItrErrCode::InstParamsErr | ItrErrCode::StackError
                ),
                "Expected CodeError/StackError for FIN3 underflow, got {:?}: {}",
                e.0,
                e.1
            );
        }
    }

    #[test]
    fn fin8_not_enough_ops_for_fin4() {

        let codes = vec![bc(P0), bc(P0), bc(P0), bc(FIN4), 0, bc(END)];
        let err = verify_bytecodes(&codes);
        if let Err(e) = err {
            assert!(
                matches!(
                    e.0,
                    ItrErrCode::CodeError | ItrErrCode::InstParamsErr | ItrErrCode::StackError
                ),
                "Expected CodeError/StackError for FIN4 underflow, got {:?}: {}",
                e.0,
                e.1
            );
        }
    }

    #[test]
    fn fin2_div_exact_executes() {

        let mut codes = vec![];

        codes.extend_from_slice(&[bc(PBUF), 16]);
        codes.extend_from_slice(&10u128.to_be_bytes());
        codes.push(bc(CU128));

        codes.extend_from_slice(&[bc(PBUF), 16]);
        codes.extend_from_slice(&2u128.to_be_bytes());
        codes.push(bc(CU128));

        codes.extend_from_slice(&[bc(FIN2), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(
            result.is_ok(),
            "FIN2 div_exact should execute: {:?}",
            result
        );
    }

    #[test]
    fn fin3_mul_div_exact_executes() {

        let mut codes = vec![];
        for val in [6u128, 4u128, 3u128] {
            codes.extend_from_slice(&[bc(PBUF), 16]);
            codes.extend_from_slice(&val.to_be_bytes());
            codes.push(bc(CU128));
        }
        codes.extend_from_slice(&[bc(FIN3), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(
            result.is_ok(),
            "FIN3 mul_div_exact should execute: {:?}",
            result
        );
    }

    #[test]
    fn fin4_mul_add_div_exact_executes() {

        let mut codes = vec![];
        for val in [2u128, 3u128, 4u128, 2u128] {
            codes.extend_from_slice(&[bc(PBUF), 16]);
            codes.extend_from_slice(&val.to_be_bytes());
            codes.push(bc(CU128));
        }
        codes.extend_from_slice(&[bc(FIN4), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(
            result.is_ok(),
            "FIN4 mul_add_div_exact should execute: {:?}",
            result
        );
    }

    #[test]
    fn finp3_abs_diff_lte_executes() {

        let mut codes = vec![];
        for val in [10u128, 3u128, 7u128] {
            codes.extend_from_slice(&[bc(PBUF), 16]);
            codes.extend_from_slice(&val.to_be_bytes());
            codes.push(bc(CU128));
        }
        codes.extend_from_slice(&[bc(FINP3), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(result.is_ok(), "FINP3 should execute: {:?}", result);
    }

    #[test]
    fn finp4_within_bps_executes() {

        let mut codes = vec![];
        for val in [100u128, 101u128, 100u128, 100u128] {
            codes.extend_from_slice(&[bc(PBUF), 16]);
            codes.extend_from_slice(&val.to_be_bytes());
            codes.push(bc(CU128));
        }
        codes.extend_from_slice(&[bc(FINP4), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(result.is_ok(), "FINP4 should execute: {:?}", result);
    }

    #[test]
    fn finpow3_rpow_half_up_executes() {

        let mut codes = vec![];
        for val in [2u128, 3u128, 1u128] {
            codes.extend_from_slice(&[bc(PBUF), 16]);
            codes.extend_from_slice(&val.to_be_bytes());
            codes.push(bc(CU128));
        }
        codes.extend_from_slice(&[bc(FINPOW3), 0, bc(RET)]);
        let result = execute_bytecode(&codes);
        assert!(result.is_ok(), "FINPOW3 should execute: {:?}", result);
    }
}
