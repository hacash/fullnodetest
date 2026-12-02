
use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::{Bytecode, Bytecode::*, GasTable};
    fn bc(i: Bytecode) -> u8 {
        i as u8
    }

    fn cg(op: Bytecode, want: i64) {
        let got = GasTable::new(1).gas(op as u8);
        assert_eq!(got, want, "GasTable {:?}: want {} got {}", op, want, got);
    }

    #[test]
    fn ga_addsub() {
        cg(ADD, 2);
        cg(SUB, 2);
        cg(MAX, 2);
        cg(MIN, 2);
        cg(INC, 2);
        cg(DEC, 2);
    }
    #[test]
    fn ga_muldiv() {
        cg(MUL, 4);
        cg(DIV, 4);
        cg(MOD, 4);
        cg(ABSDIFF, 4);
    }
    #[test]
    fn ga_arithx() {
        cg(DIVUP, 6);
        cg(DIVEXACT, 6);
        cg(POW, 6);
        cg(ADDMOD, 6);
        cg(CLAMP, 6);
        cg(FIN2, 6);
    }
    #[test]
    fn ga_mulpip() {
        cg(MULADD, 8);
        cg(MULSUB, 8);
        cg(MULMOD, 10);
        cg(MULDIV, 12);
        cg(MULDIVUP, 12);
    }
    #[test]
    fn ga_sqr() {
        cg(SQRT, 5);
        cg(SQRTUP, 5);
    }
    #[test]
    fn ga_logc() {
        cg(AND, 2);
        cg(OR, 2);
        cg(EQ, 2);
        cg(NEQ, 2);
        cg(LT, 2);
        cg(GT, 2);
        cg(LE, 2);
        cg(GE, 2);
        cg(NOT, 2);
    }
    #[test]
    fn ga_bitw() {
        cg(BSHR, 3);
        cg(BSHL, 3);
        cg(BXOR, 3);
        cg(BOR, 3);
        cg(BAND, 3);
    }
    #[test]
    fn ga_stor() {
        cg(SLOAD, 32);
        cg(SSTAT, 32);
        cg(SDEL, 28);
        cg(ACTION, 48);
        cg(ACTVIEW, 32);
        cg(ACTENV, 28);
    }
    #[test]
    fn ga_maps() {
        cg(MGET, 5);
        cg(GGET, 5);
        cg(MPUT, 10);
        cg(GPUT, 10);
    }
    #[test]
    fn ga_calls() {
        cg(CALLTHIS, 16);
        cg(CALLSELF, 10);
        cg(CALL, 24);
        cg(CALLEXT, 24);
        cg(CALLEXTVIEW, 20);
        cg(CODECALL, 16);
    }
    #[test]
    fn ga_fins() {
        cg(FIN2, 6);
        cg(FIN3, 10);
        cg(FIN4, 18);
        cg(FINP3, 10);
        cg(FINP4, 10);
        cg(FINPOW3, 32);
    }
    #[test]
    fn ga_cons() {
        cg(NEWLIST, 5);
        cg(NEWMAP, 5);
        cg(APPEND, 4);
        cg(INSERT, 4);
        cg(REMOVE, 4);
        cg(CLONE, 8);
        cg(MERGE, 8);
        cg(KEYS, 6);
        cg(VALUES, 6);
        cg(CLEAR, 6);
    }
    #[test]
    fn ga_logs() {
        cg(LOG1, 20);
        cg(LOG2, 24);
        cg(LOG3, 28);
        cg(LOG4, 32);
    }
    #[test]
    fn ga_nts() {
        cg(NTENV, 16);
        cg(NTCTL, 16);
        cg(NTFUNC, 16);
    }
    #[test]
    fn ga_jmps() {
        cg(BRL, 2);
        cg(BRS, 2);
        cg(BRSL, 2);
        cg(BRSLN, 2);
    }

    #[test]
    fn gb_burn() {
        let c = vec![bc(BURN), 0, 100, bc(P0), bc(RET)];
        assert!(execute_bytecode(&c).is_ok(), "BURN 100");
    }
    #[test]
    fn gb_burn_max() {

        let c = vec![bc(BURN), 0xFF, 0xFF, bc(P0), bc(RET)];
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("BURN max succeeded: {:?}", v),
            Err(e) => eprintln!("BURN max correctly rejected: {:?}", e.0),
        }
    }
    #[test]
    fn gb_simple() {
        assert!(execute_bytecode(&[bc(PU8), 42, bc(RET)]).is_ok());
    }

    #[test]
    fn ga_extra_build() {
        let g = vm::rt::GasExtra::new(1);
        eprintln!("GasExtra: main_call_base={}", g.main_call_base);
        assert!(g.main_call_base > 0);
    }
}
