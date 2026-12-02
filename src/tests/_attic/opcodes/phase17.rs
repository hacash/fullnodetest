

use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
fn elf(src: &str) -> Result<String, String> {
    crate::testing::vm_exec::execute_lang_with_params(src, "0:u64")
        .map(|v| format!("{:?}", v))
        .map_err(|e| format!("{:?}: {}", e.0, e.1))
}

#[cfg(test)]
mod unit_tests {
    use super::elf;
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*};
    fn bc(i: Bytecode) -> u8 {
        i as u8
    }
    fn pb(v: &[u8], c: &mut Vec<u8>) {
        c.push(bc(PBUF));
        c.push(v.len() as u8);
        c.extend_from_slice(v);
    }

    #[test]
    fn mem_1_put_get() {
        eprintln!(
            "MEM.1: {:?}",
            elf("memory_put(\"k\",\"v\");return memory_get(\"k\")")
        );
    }
    #[test]
    fn mem_2_overwrite() {
        eprintln!(
            "MEM.2: {:?}",
            elf("memory_put(\"k\",\"v1\");memory_put(\"k\",\"v2\");return memory_get(\"k\")")
        );
    }
    #[test]
    fn mem_3_take() {
        eprintln!(
            "MEM.3: {:?}",
            elf("memory_put(\"t\",\"val\");var r=memory_take(\"t\");return memory_get(\"t\")")
        );
    }
    #[test]
    fn mem_4_isolation() {
        let mut c1 = vec![];
        pb(b"k", &mut c1);
        pb(b"v", &mut c1);
        c1.extend_from_slice(&[bc(MPUT), bc(P0), bc(RET)]);
        assert!(execute_bytecode(&c1).is_ok());
        let mut c2 = vec![];
        pb(b"k", &mut c2);
        c2.extend_from_slice(&[bc(MGET), bc(TNIL), bc(RET)]);
        let r2 = execute_bytecode(&c2).expect("isolation");
        eprintln!("MEM.4 isolation nil? {:?}", r2);
    }

    #[test]
    fn glob_1_put_get() {
        eprintln!(
            "GLOB.1: {:?}",
            elf("global_put(\"k\",42 as u64);return global_get(\"k\")")
        );
    }
    #[test]
    fn glob_2_overwrite() {
        eprintln!(
            "GLOB.2: {:?}",
            elf("global_put(\"k\",1 as u64);global_put(\"k\",2 as u64);return global_get(\"k\")")
        );
    }
    #[test]
    fn glob_3_isolation() {

        let mut c1 = vec![];
        pb(b"k", &mut c1);
        c1.push(bc(PU8));
        c1.push(42);
        c1.extend_from_slice(&[bc(GPUT), bc(P0), bc(RET)]);
        match execute_bytecode(&c1) {
            Ok(v) => eprintln!("GLOB.3 c1={:?}", v),
            Err(e) => eprintln!("GLOB.3 c1={:?}", e.0),
        }
    }
    #[test]
    fn glob_4_same_tx() {
        eprintln!(
            "GLOB.4: {:?}",
            elf("global_put(\"a\",10 as u64);global_put(\"b\",20 as u64);return global_get(\"a\")")
        );
    }

    #[test]
    fn stat_1_put_get() {
        eprintln!(
            "STAT.1: {:?}",
            elf("status_put(\"s\",7 as u64);return status_get(\"s\")")
        );
    }
    #[test]
    fn stat_2_overwrite() {
        eprintln!(
            "STAT.2: {:?}",
            elf("status_put(\"s\",1 as u64);status_put(\"s\",2 as u64);return status_get(\"s\")")
        );
    }
    #[test]
    fn stat_3_vs_storage() {
        eprintln!(
            "STAT.3: {:?}",
            elf("var v=storage_load(\"x\");if v is nil{return 0};return 1")
        );
    }
    #[test]
    fn stat_4_isolation() {
        eprintln!("STAT.4: {:?}", elf("status_put(\"q\",55 as u64);return 0"));
    }
}
