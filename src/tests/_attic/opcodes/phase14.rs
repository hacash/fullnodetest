
use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*, ItrErrCode};
    use vm::value::Value;
    fn bc(inst: Bytecode) -> u8 {
        inst as u8
    }
    fn pu64(v: u64, c: &mut Vec<u8>) {
        c.extend_from_slice(&[bc(PBUF), 8]);
        c.extend_from_slice(&v.to_be_bytes());
        c.push(bc(CU64));
    }
    #[test]
    fn op1_p1() {
        let mut c = vec![bc(PBUF), 1, b'k', bc(PBUF), 1, b'v'];
        pu64(1, &mut c);
        c.extend_from_slice(&[bc(SNEW), bc(P0), bc(RET)]);
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op1_max() {
        let mut c = vec![bc(PBUF), 1, b'k', bc(PBUF), 1, b'v'];
        pu64(u64::MAX, &mut c);
        c.extend_from_slice(&[bc(SNEW), bc(P0), bc(RET)]);
        match execute_bytecode(&c) {
            Err(e) => assert_eq!(e.0, ItrErrCode::StoragePeriodErr),
            Ok(v) => eprintln!("max ok: {:?}", v),
        }
    }
    #[test]
    fn op3_el() {
        let mut c = vec![bc(PBUF), 1, b'k', bc(PBUF), 1, b'v'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[bc(PBUF), 1, b'k', bc(PBUFL)]);
        c.extend_from_slice(&(100u16).to_be_bytes());
        c.resize(c.len() + 100, 0x42);
        c.extend_from_slice(&[bc(SEDIT), bc(P0), bc(RET)]);
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op3_es() {
        let mut c = vec![bc(PBUF), 1, b'k', bc(PBUF), 3, b'b', b'i', b'g'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[
            bc(PBUF),
            1,
            b'k',
            bc(PBUF),
            1,
            b'x',
            bc(SEDIT),
            bc(P0),
            bc(RET),
        ]);
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op4_dr() {
        let mut c = vec![bc(PBUF), 1, b'r', bc(PBUF), 1, b'v'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[bc(PBUF), 1, b'r', bc(SDEL), bc(POP)]);
        c.extend_from_slice(&[bc(PBUF), 1, b'r', bc(PBUF), 1, b'n']);
        pu64(100, &mut c);
        c.extend_from_slice(&[bc(SNEW), bc(P0), bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("dr ok: {:?}", v),
            Err(e) => eprintln!("dr err: {:?}: {}", e.0, e.1),
        }
    }
    #[test]
    fn op5_se() {
        let mut c = vec![bc(PBUF), 1, b's', bc(PBUF), 1, b'v'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[bc(PBUF), 1, b's', bc(SSTAT), bc(TNIL), bc(RET)]);
        assert_eq!(execute_bytecode(&c).unwrap(), Value::Bool(false));
    }
    #[test]
    fn op5_sm() {
        let c = vec![bc(PBUF), 1, b'z', bc(SSTAT), bc(TNIL), bc(RET)];
        assert_eq!(execute_bytecode(&c).unwrap(), Value::Bool(true));
    }
    #[test]
    fn op6_rl() {
        let mut c = vec![bc(PBUF), 1, b'r', bc(PBUF), 1, b'v'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[bc(PBUF), 1, b'r']);
        pu64(50, &mut c);
        c.extend_from_slice(&[bc(SRENT), bc(P0), bc(RET)]);
        assert!(execute_bytecode(&c).is_ok());
    }
    #[test]
    fn op6_rm() {
        let mut c = vec![bc(PBUF), 1, b'n'];
        pu64(50, &mut c);
        c.extend_from_slice(&[bc(SRENT), bc(P0), bc(RET)]);
        match execute_bytecode(&c) {
            Err(e) => eprintln!("rm: {:?}", e.0),
            Ok(v) => eprintln!("rm ok: {:?}", v),
        }
    }
    #[test]
    fn op8_alt() {
        let mut c = vec![bc(PBUF), 1, b'k', bc(PBUF), 1, b'v'];
        pu64(100, &mut c);
        c.push(bc(SNEW));
        c.extend_from_slice(&[bc(PBUF), 1, b'k', bc(PBUF), 2, b'v', 2u8, bc(SEDIT)]);
        c.extend_from_slice(&[bc(PBUF), 1, b'k', bc(PBUF), 2, b'v', 3u8, bc(SEDIT)]);
        c.extend_from_slice(&[bc(PBUF), 1, b'k', bc(SLOAD), bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("alt val: {:?}", v),
            Err(e) => eprintln!("alt err: {:?}: {}", e.0, e.1),
        }
    }
}
