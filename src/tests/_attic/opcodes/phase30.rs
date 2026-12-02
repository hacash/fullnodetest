

use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::{execute_bytecode, execute_lang_with_params};
    use vm::rt::{Bytecode, Bytecode::*, GasTable};
    fn bc(i: Bytecode) -> u8 {
        i as u8
    }

    #[test]
    fn log_1() {
        let c = vec![bc(PBUF), 1, b't', bc(PU8), 42, bc(LOG1), bc(P0), bc(RET)];
        eprintln!("LOG1: {:?}", execute_bytecode(&c));
    }
    #[test]
    fn log_2() {
        let c = vec![
            bc(PBUF),
            1,
            b'h',
            bc(PBUF),
            1,
            b'l',
            bc(PU8),
            99,
            bc(LOG2),
            bc(P0),
            bc(RET),
        ];
        eprintln!("LOG2: {:?}", execute_bytecode(&c));
    }
    #[test]
    fn log_3() {
        let c = vec![
            bc(PBUF),
            1,
            b'a',
            bc(PBUF),
            1,
            b'b',
            bc(PBUF),
            1,
            b'c',
            bc(PU8),
            77,
            bc(LOG3),
            bc(P0),
            bc(RET),
        ];
        eprintln!("LOG3: {:?}", execute_bytecode(&c));
    }
    #[test]
    fn log_4() {
        let c = vec![
            bc(PBUF),
            1,
            b'w',
            bc(PBUF),
            1,
            b'x',
            bc(PBUF),
            1,
            b'y',
            bc(PBUF),
            1,
            b'z',
            bc(PU8),
            55,
            bc(LOG4),
            bc(P0),
            bc(RET),
        ];
        eprintln!("LOG4: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn log_6_small() {
        eprintln!(
            "LOG small: {:?}",
            execute_lang_with_params(r#"log("t",1 as u64);return 0"#, "0:u64")
        );
    }
    #[test]
    fn log_6_big() {
        eprintln!(
            "LOG big: {:?}",
            execute_lang_with_params(
                r#"var s="";var i=0;while i<200{s=s++"A";i=i+1};log("b",s);return 0"#,
                "0:u64"
            )
        );
    }

    #[test]
    fn log_7_multi() {
        let mut s = String::new();
        for i in 0..10 {
            s.push_str(&format!("log(\"t{}\",{} as u64);", i, i));
        }
        s.push_str("return 0");
        eprintln!("10 LOGs: {:?}", execute_lang_with_params(&s, "0:u64"));
    }

    #[test]
    fn log_8_api() {
        eprintln!("LOG.8: vm_logs_read/del via HTTP");
    }

    #[test]
    fn log_gas() {
        let g = GasTable::new(1);
        assert_eq!(g.gas(LOG1 as u8), 20);
        assert_eq!(g.gas(LOG2 as u8), 24);
        assert_eq!(g.gas(LOG3 as u8), 28);
        assert_eq!(g.gas(LOG4 as u8), 32);
    }
}
