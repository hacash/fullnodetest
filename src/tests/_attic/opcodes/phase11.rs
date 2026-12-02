use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::{execute_bytecode, execute_lang_with_params};
    use vm::rt::{Bytecode, Bytecode::*};

    fn bc(i: Bytecode) -> u8 {
        i as u8
    }

    fn pbytes(data: &[u8], c: &mut Vec<u8>) {
        c.push(bc(PBUF));
        c.push(data.len() as u8);
        c.extend_from_slice(data);
    }

    fn exec_fn(src: &str, params: &str) -> Result<String, String> {
        execute_lang_with_params(src, params)
            .map(|v| format!("{:?}", v))
            .map_err(|e| format!("{:?}: {}", e.0, e.1))
    }

    #[test]
    fn npure_mei_to_hac_0() {
        eprintln!(
            "mei_to_hac(0) = {:?}",
            exec_fn("var b=mei_to_hac(0);return size(b)as u64", "0:u64")
        );
    }
    #[test]
    fn npure_zhu_to_hac_0() {
        eprintln!(
            "zhu_to_hac(0) = {:?}",
            exec_fn("var b=zhu_to_hac(0);return size(b)as u64", "0:u64")
        );
    }
    #[test]
    fn npure_fold64_rt() {
        eprintln!(
            "fold64(42) = {:?}",
            exec_fn(
                "var f=u64_to_fold64(42);var b=fold64_to_u64(f);return b",
                "0:u64"
            )
        );
    }

    #[test]
    fn nhash_empty_sha2() {
        eprintln!("sha2('') = {:?}", exec_fn("return sha2(\"\")", "0:u64"));
    }
    #[test]
    fn nhash_empty_sha3() {
        eprintln!("sha3('') = {:?}", exec_fn("return sha3(\"\")", "0:u64"));
    }
    #[test]
    fn nhash_empty_ripemd() {
        eprintln!(
            "ripemd('') = {:?}",
            exec_fn("return ripemd160(\"\")", "0:u64")
        );
    }
    #[test]
    fn nhash_empty_keccak() {
        eprintln!(
            "keccak('') = {:?}",
            exec_fn("return keccak256(\"\")", "0:u64")
        );
    }
    #[test]
    fn nhash_empty_blake2s() {
        eprintln!(
            "blake2s('') = {:?}",
            exec_fn("return blake2s256(\"\")", "0:u64")
        );
    }
    #[test]
    fn nhash_empty_blake2b() {
        eprintln!(
            "blake2b('') = {:?}",
            exec_fn("return blake2b256(\"\")", "0:u64")
        );
    }
    #[test]
    fn nhash_1b_sha2() {
        eprintln!("sha2('a') = {:?}", exec_fn("return sha2(\"a\")", "0:u64"));
    }
    #[test]
    fn nhash_1b_sha3() {
        eprintln!("sha3('a') = {:?}", exec_fn("return sha3(\"a\")", "0:u64"));
    }

    #[test]
    fn nhash_1kb_sha2() {
        eprintln!(
            "sha2(1KB) = {:?}",
            exec_fn(
                r#"var s=""as bytes;var i=0;while i<500{s=s++"A";i=i+1};var h=sha2(s);return size(h)as u64"#,
                "0:u64"
            )
        );
    }

    #[test]
    fn nhash_binary_sha2() {
        eprintln!(
            "sha2(binary) = {:?}",
            exec_fn(
                r#"param{data};var h=sha2(data);return size(h)as u64"#,
                "0x000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:bytes"
            )
        );
    }

    #[test]
    fn nsig_empty_sig() {
        let mut c = vec![];
        pbytes(b"msg", &mut c);
        pbytes(b"", &mut c);

        let addr = field::Address::from_readable("18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K").unwrap();
        c.extend_from_slice(&[bc(PBUF), field::Address::SIZE as u8]);
        c.extend_from_slice(&addr.into_vec());
        c.push(bc(CTO));
        c.push(9);
        c.push(bc(PU8));
        c.push(3);
        bc(PACKLIST);
        c.extend_from_slice(&[bc(NTFUNC), 104, bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("verify_sig(empty) = {:?}", v),
            Err(e) => eprintln!("verify_sig(empty): {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn nsig_zeros_sig() {
        let mut c = vec![];
        pbytes(b"msg", &mut c);

        let zeros = [0u8; 65];
        c.push(bc(PBUFL));
        c.extend_from_slice(&(zeros.len() as u16).to_be_bytes());
        c.extend_from_slice(&zeros);
        let addr = field::Address::from_readable("18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K").unwrap();
        c.extend_from_slice(&[bc(PBUF), field::Address::SIZE as u8]);
        c.extend_from_slice(&addr.into_vec());
        c.push(bc(CTO));
        c.push(9);
        c.push(bc(PU8));
        c.push(3);
        bc(PACKLIST);
        c.extend_from_slice(&[bc(NTFUNC), 104, bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("verify_sig(zeros65) = {:?}", v),
            Err(e) => eprintln!("verify_sig(zeros65): {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn nsig_wrong_key() {
        let mut c = vec![];
        pbytes(b"msg", &mut c);
        pbytes(b"deadbeef", &mut c);
        let addr = field::Address::from_readable("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9").unwrap();
        c.extend_from_slice(&[bc(PBUF), field::Address::SIZE as u8]);
        c.extend_from_slice(&addr.into_vec());
        c.push(bc(CTO));
        c.push(9);
        c.push(bc(PU8));
        c.push(3);
        bc(PACKLIST);
        c.extend_from_slice(&[bc(NTFUNC), 104, bc(RET)]);
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("verify_sig(wrong_key) = {:?}", v),
            Err(e) => eprintln!("verify_sig(wrong_key): {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn nenv_context_address() {
        let c = vec![bc(NTENV), 1, bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("context_address = {:?}", v),
            Err(e) => eprintln!("context_address: {:?}: {}", e.0, e.1),
        }
    }
}
