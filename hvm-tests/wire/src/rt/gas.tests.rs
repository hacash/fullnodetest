#[cfg(test)]
mod tests {
    use super::*;

    /// Default tier is 1 and the pinned tiers match the old table.
    #[test]
    fn tiers_match_old_table() {
        let gst = GasTable::new(0);
        assert_eq!(gst.gas(0x00), 48, "ACTION");
        assert_eq!(gst.gas(Bytecode::ACTENV as u8), 28);
        assert_eq!(gst.gas(Bytecode::ACTVIEW as u8), 32);
        assert_eq!(gst.gas(Bytecode::ADD as u8), 2);
        assert_eq!(gst.gas(Bytecode::MUL as u8), 4);
        assert_eq!(gst.gas(Bytecode::POW as u8), 6);
        assert_eq!(gst.gas(Bytecode::MULMOD as u8), 10);
        assert_eq!(gst.gas(Bytecode::MULDIVUP as u8), 12);
        assert_eq!(gst.gas(Bytecode::FINPOW3 as u8), 32);
        assert_eq!(gst.gas(Bytecode::FIN4 as u8), 18);
        assert_eq!(gst.gas(Bytecode::SPUT as u8), 128);
        assert_eq!(gst.gas(Bytecode::SLOAD as u8), 32);
        assert_eq!(gst.gas(Bytecode::SNEW as u8), 64);
        assert_eq!(gst.gas(Bytecode::CALL as u8), 24);
        assert_eq!(gst.gas(Bytecode::CODE_CALL as u8), 16);
        assert_eq!(gst.gas(Bytecode::LOG4 as u8), 32);
        assert_eq!(
            gst.gas(Bytecode::NOP as u8),
            1,
            "unlisted opcodes stay at 1"
        );
    }
}
