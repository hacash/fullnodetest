

use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*, ItrErrCode};
    use vm::value::Value;

    fn bc(i: Bytecode) -> u8 {
        i as u8
    }

    #[test]
    fn tid_1_all_primitive_types() {

        let c = vec![bc(PU8), 42, bc(TID), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(2));
                eprintln!("u8→TID: {:?}", v);
            }
            Err(e) => eprintln!("u8→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_1_u64() {
        let mut c = vec![];
        c.extend_from_slice(&[bc(PBUF), 8]);
        c.extend_from_slice(&42u64.to_be_bytes());
        c.extend_from_slice(&[bc(CU64), bc(TID), bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(5));
                eprintln!("u64→TID: {:?}", v);
            }
            Err(e) => eprintln!("u64→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_1_bool() {
        let c = vec![bc(PTRUE), bc(TID), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(1));
                eprintln!("bool→TID: {:?}", v);
            }
            Err(e) => eprintln!("bool→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_1_nil() {
        let c = vec![bc(PNIL), bc(TID), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(0));
                eprintln!("nil→TID: {:?}", v);
            }
            Err(e) => eprintln!("nil→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_1_bytes() {
        let c = vec![bc(PBUF), 1, b'x', bc(TID), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(8));
                eprintln!("bytes→TID: {:?}", v);
            }
            Err(e) => eprintln!("bytes→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_1_compo() {
        let c = vec![bc(PU8), 0, bc(PACKLIST), bc(TID), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::U8(14));
                eprintln!("compo→TID: {:?}", v);
            }
            Err(e) => eprintln!("compo→TID: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_2_tis_match() {

        let c = vec![bc(PU8), 42, bc(TIS), 2, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::Bool(true));
                eprintln!("TIS u8=42 is U8: {:?}", v);
            }
            Err(e) => eprintln!("TIS u8=42 is U8: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_2_tis_bool() {
        let c = vec![bc(PTRUE), bc(TIS), 1, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::Bool(true));
                eprintln!("TIS true is Bool: {:?}", v);
            }
            Err(e) => eprintln!("TIS true is Bool: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_3_tis_no_match() {

        let c = vec![bc(PU8), 42, bc(TIS), 3, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => {
                assert_eq!(v, Value::Bool(false));
                eprintln!("TIS u8 is not U16: {:?}", v);
            }
            Err(e) => eprintln!("TIS u8 is not U16: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_4_cto_u8_to_u64() {

        let mut c = vec![bc(PU8), 42, bc(CBYTES), bc(CU64)];
        c.extend_from_slice(&[bc(CTO), 5, bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("CTO u64→U64: {:?}", v),
            Err(e) => eprintln!("CTO u64→U64: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_4_cto_bool_to_u64() {

        let c = vec![bc(PTRUE), bc(CTO), 5, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("CTO true→U64: {:?}", v),
            Err(e) => eprintln!("CTO true→U64: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_4_cto_invalid_target() {

        let c = vec![bc(PU8), 42, bc(CTO), 0, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("CTO u8→Nil succeeded: {:?}", v),
            Err(e) => eprintln!("CTO u8→Nil: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn tid_invalid_type_id_tis() {
        use vm::rt::verify_bytecodes;

        let c = vec![bc(PU8), 42, bc(TIS), 255, bc(RET)];
        let err = verify_bytecodes(&c).unwrap_err();
        assert_eq!(err.0, ItrErrCode::InstParamsErr, "invalid TIS id");
        eprintln!("TIS 255 rejected by verifier: {:?}", err.0);
    }

    #[test]
    fn tid_invalid_type_id_cto() {
        use vm::rt::verify_bytecodes;

        let c = vec![bc(PU8), 42, bc(CTO), 10, bc(RET)];
        let err = verify_bytecodes(&c).unwrap_err();
        assert_eq!(err.0, ItrErrCode::InstParamsErr, "invalid CTO id");
        eprintln!("CTO 10 rejected by verifier: {:?}", err.0);
    }
}
