#[cfg(test)]
mod zbb_tests;

#[cfg(test)]
mod rvc_trap_tests {
    use super::*;
    use crate::rt::calc::{CALC_PROFILE_RV64IM, CALC_PROFILE_RV64IMC};

    #[test]
    fn rvc_unimp_and_ebreak_are_trap() {
        let (inst, len) = decode_at(&[0x00, 0x00], 0, CALC_PROFILE_RV64IMC).unwrap();
        assert_eq!(inst, Inst::Trap);
        assert_eq!(len, 2);
        let (inst, len) = decode_at(&[0x02, 0x90], 0, CALC_PROFILE_RV64IMC).unwrap();
        assert_eq!(inst, Inst::Trap);
        assert_eq!(len, 2);
        // 0x8002 is C.JR with rs1=0, a different reserved encoding.
        let e = decode_at(&[0x02, 0x80], 0, CALC_PROFILE_RV64IMC).unwrap_err();
        assert!(e.to_string().contains("c.jr rs1=0 reserved"), "{e}");
    }

    #[test]
    fn rvc_trap_encodings_stay_rejected_without_c() {
        // No RVC profile: every compressed encoding is rejected, including
        // C.EBREAK. The 32-bit trap encodings remain available there.
        assert!(decode_at(&[0x00, 0x00, 0x00, 0x00], 0, CALC_PROFILE_RV64IM).is_err());
        assert!(decode_at(&[0x02, 0x90, 0x02, 0x90], 0, CALC_PROFILE_RV64IM).is_err());
        assert_eq!(
            decode_at(&[0x73, 0x00, 0x10, 0x00], 0, CALC_PROFILE_RV64IM)
                .unwrap()
                .0,
            Inst::Trap
        );
    }
}
