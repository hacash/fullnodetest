use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*};
    fn bc(i: Bytecode) -> u8 {
        i as u8
    }

    #[test]
    fn heap_1_grow_basic() {
        let c = vec![bc(HGROW), 1, bc(P0), bc(RET)];
        let r = execute_bytecode(&c);
        assert!(r.is_ok(), "HGROW 1 should succeed: {:?}", r);
    }

    #[test]
    fn heap_1b_grow_16() {
        let c = vec![bc(HGROW), 16, bc(P0), bc(RET)];
        let r = execute_bytecode(&c);
        assert!(r.is_ok(), "HGROW 16 should succeed: {:?}", r);
    }

    #[test]
    fn heap_4_writex_offset0() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'A']);
        c.extend_from_slice(&[bc(HWRITEX), 0]);
        c.extend_from_slice(&[bc(HREADU), 0]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.4 writex(0)='A' read={:?}", v),
            Err(e) => eprintln!("HEAP.4: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_4b_writex_offset5() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'X']);
        c.extend_from_slice(&[bc(HWRITEX), 5]);
        c.extend_from_slice(&[bc(HREADU), 5]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.4b writex(5)='X' read={:?}", v),
            Err(e) => eprintln!("HEAP.4b: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_5_writexl_offset256() {
        let mut c = vec![bc(HGROW), 32];
        c.extend_from_slice(&[bc(PBUF), 1, b'Z']);

        c.extend_from_slice(&[bc(HWRITEXL), 0, 20]);

        c.extend_from_slice(&[bc(HREADUL), 0, 20]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.5 writexl(20)='Z' readul={:?}", v),
            Err(e) => eprintln!("HEAP.5: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_6_readu() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'r']);
        c.extend_from_slice(&[bc(HWRITEX), 10]);
        c.extend_from_slice(&[bc(HREADU), 10]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.6 readu(10) = {:?}", v),
            Err(e) => eprintln!("HEAP.6: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_7_readul() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 2, 0xAB, 0xCD]);
        c.extend_from_slice(&[bc(HWRITEXL), 0, 30]);
        c.extend_from_slice(&[bc(HREADUL), 0, 30]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.7 readul(30) = {:?}", v),
            Err(e) => eprintln!("HEAP.7: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_8_overwrite() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'O']);
        c.extend_from_slice(&[bc(HWRITEX), 7]);
        c.extend_from_slice(&[bc(PBUF), 1, b'N']);
        c.extend_from_slice(&[bc(HWRITEX), 7]);
        c.extend_from_slice(&[bc(HREADU), 7]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.8 overwrite result = {:?} (expect 'N'=78)", v),
            Err(e) => eprintln!("HEAP.8: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_3_write_read_dynamic() {
        let mut c = vec![bc(HGROW), 2];

        c.extend_from_slice(&[bc(PBUF), 3, b'h', b'i', b'!']);
        c.push(bc(PU8));
        c.push(40);
        c.extend_from_slice(&[bc(HWRITE)]);

        c.push(bc(PU8));
        c.push(3);
        c.push(bc(PU8));
        c.push(40);
        c.extend_from_slice(&[bc(HREAD)]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.3 dynamic read = {:?} (expect hi!)", v),
            Err(e) => eprintln!("HEAP.3: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_9_boundary() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'B']);
        c.extend_from_slice(&[bc(HWRITEX), 9]);
        c.extend_from_slice(&[bc(HREADU), 9]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.9 boundary(9) = {:?}", v),
            Err(e) => eprintln!("HEAP.9: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_10_oob_read() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(HREADU), 255]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.10 OOB returned: {:?}", v),
            Err(e) => eprintln!("HEAP.10: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn heap_2_write_read_fixed() {
        let mut c = vec![bc(HGROW), 1];
        c.extend_from_slice(&[bc(PBUF), 1, b'F']);
        c.extend_from_slice(&[bc(HWRITEX), 0]);
        c.extend_from_slice(&[bc(HREADU), 0]);
        c.push(bc(RET));
        let r = execute_bytecode(&c);
        match r {
            Ok(v) => eprintln!("HEAP.2 fixed(0) = {:?} (expect 'F')", v),
            Err(e) => eprintln!("HEAP.2: {:?}: {}", e.0, e.1),
        }
    }
}
