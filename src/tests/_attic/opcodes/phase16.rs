
use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::{execute_bytecode, execute_lang_with_params};
    use vm::rt::{Bytecode, Bytecode::*};

    fn bc(i: Bytecode) -> u8 {
        i as u8
    }
    fn elf(src: &str, params: &str) -> Result<String, String> {
        execute_lang_with_params(src, params)
            .map(|v| format!("{:?}", v))
            .map_err(|e| format!("{:?}: {}", e.0, e.1))
    }

    #[test]
    fn cast_1_u8_widen() {
        let cases = [(CU16, "u16"), (CU32, "u32"), (CU64, "u64"), (CU128, "u128")];
        for &(op, name) in &cases {
            let c = vec![bc(PU8), 42, bc(CBYTES), op as u8, bc(RET)];
            eprintln!("u8->{}: {:?}", name, execute_bytecode(&c));
        }
    }

    #[test]
    fn cast_2_u128_to_u64() {

        let c = vec![bc(PU8), 42, bc(CBYTES), bc(CU128), bc(CU64), bc(RET)];
        eprintln!("u128->u64: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cast_3_u64_bytes_rt() {
        let c = vec![bc(PU8), 42, bc(CBYTES), bc(CU64), bc(RET)];
        eprintln!("u8->bytes->u64: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cast_5_bool_u64_rt() {
        let c = vec![bc(PTRUE), bc(CTO), 5, bc(CTO), 1, bc(RET)];
        eprintln!("bool->u64->bool: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cast_6_compo_bytes() {
        let c = vec![
            bc(PU8),
            1,
            bc(PU8),
            2,
            bc(PU8),
            2,
            bc(PACKLIST),
            bc(CBYTES),
            bc(RET),
        ];
        eprintln!("compo->bytes: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cast_7_nil_bytes() {
        let c = vec![bc(PNIL), bc(CBYTES), bc(TNIL), bc(RET)];
        eprintln!("nil->bytes->nil: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cast_8_tid_types() {
        for (val, expect) in [
            ("nil", 0),
            ("true", 1),
            ("42 as u8", 2),
            ("42 as u16", 3),
            ("42 as u32", 4),
            ("42 as u64", 5),
            ("42 as u128", 6),
        ] {
            let r = elf(&format!("return type_id({}) as u64", val), "0:u64");
            eprintln!("TID({})={:?} (expect {})", val, r, expect);
        }
    }

    #[test]
    fn cast_4_addr_bytes_roundtrip() {

        let addr_bytes = [1u8; 21];
        let mut c = vec![bc(PBUF), 21];
        c.extend_from_slice(&addr_bytes);
        c.extend_from_slice(&[bc(CTO), 9, bc(CBYTES), bc(CTO), 9, bc(RET)]);
        eprintln!("addr->bytes->addr: {:?}", execute_bytecode(&c));
    }

    #[test]
    fn cmp_1_nil_eq_nil() {
        eprintln!("nil==nil: {:?}", elf("return nil==nil", "0:u64"));
    }
    #[test]
    fn cmp_2_bool_eq() {
        eprintln!("true==true: {:?}", elf("return true==true", "0:u64"));
        eprintln!("true==false: {:?}", elf("return true==false", "0:u64"));
    }
    #[test]
    fn cmp_3_bytes_eq() {
        eprintln!("0x01==0x01: {:?}", elf("return 0x01==0x01", "0:u64"));
    }
    #[test]
    fn cmp_4_bytes_neq() {
        eprintln!("0x01==0x0102: {:?}", elf("return 0x01==0x0102", "0:u64"));
    }
    #[test]
    fn cmp_5_addr_bytes_eq() {
        let r = elf(
            r#"var a=0x010101010101010101010101010101010101010101;var b=0x010101010101010101010101010101010101010101;return a==b"#,
            "0:u64",
        );
        eprintln!("21-byte eq: {:?}", r);
    }
    #[test]
    fn cmp_6_mixed_eq() {
        eprintln!("42==\"hello\": {:?}", elf("return 42==\"hello\"", "0:u64"));
    }

    #[test]
    fn ser_1_u64() {
        let r = elf(
            "var k=\"uk\";var v=storage_load(k);if v is nil{storage_new(k,42 as bytes,100)};var r=storage_load(k);return r as u64",
            "0:u64",
        );
        eprintln!("u64 store: {:?}", r);
    }
    #[test]
    fn ser_3_bytes_null() {
        let r = elf(
            r#"var k="nk";var v=storage_load(k);if v is nil{storage_new(k,0x000102,100)};var r=storage_load(k);return size(r)as u64"#,
            "0:u64",
        );
        eprintln!("null bytes: {:?}", r);
    }
    #[test]
    fn ser_5_bool() {
        let r = elf(
            r#"var k="bk";var v=storage_load(k);if v is nil{storage_new(k,true as bytes,100)};var r=storage_load(k);return r as u64"#,
            "0:u64",
        );
        eprintln!("bool store: {:?}", r);
    }
    #[test]
    fn ser_6_compo() {
        let r = elf(
            r#"var li=[10,20,30];var k="lk";var o=storage_load(k);if o is nil{storage_new(k,length(li)as bytes,100)};var r=storage_load(k);return r as u64"#,
            "0:u64",
        );
        eprintln!("compo len: {:?}", r);
    }
}
