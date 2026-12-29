#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_decode;

    #[test]
    fn block_splits_into_intro_and_coinbase() {
        let block = hex_decode(GENESIS_BLOCK_HEX);
        assert_eq!(block.len(), 131);
        let intro = hex_decode(GENESIS_INTRO_HEX);
        let coinbase = hex_decode(GENESIS_COINBASE_TX_HEX);
        assert_eq!(intro.len(), 89);
        assert_eq!(coinbase.len(), 42);
        assert_eq!(&block[..89], &intro[..]);
        assert_eq!(&block[89..], &coinbase[..]);
    }

    #[test]
    fn intro_fields_match_documented_values() {
        let intro = hex_decode(GENESIS_INTRO_HEX);
        assert_eq!(intro[0], 1);
        assert_eq!(&intro[1..6], &[0, 0, 0, 0, 0], "height 0");
        assert_eq!(&intro[6..11], &hex_decode("005c57b08c"), "timestamp");
        assert_eq!(&intro[11..43], &[0u8; 32], "prev hash all zeros");
        assert_eq!(&intro[43..75], &hex_decode(GENESIS_MRKL_ROOT_HEX));
        assert_eq!(&intro[75..79], &[0, 0, 0, 1], "tx count 1");
        assert_eq!(&intro[79..83], &hex_decode("098b3445"), "nonce 160117829");
        assert_eq!(&intro[83..87], &[0, 0, 0, 0], "difficulty 0");
        assert_eq!(&intro[87..89], &GENESIS_WITNESS_STAGE);
    }

    #[test]
    fn coinbase_fields_match_documented_values() {
        let coinbase = hex_decode(GENESIS_COINBASE_TX_HEX);
        assert_eq!(coinbase[0], 0, "coinbase ty");
        assert_eq!(&coinbase[1..22], &hex_decode(GENESIS_REWARD_ADDRESS_HEX));
        assert_eq!(&coinbase[22..25], &hex_decode(GENESIS_COINBASE_REWARD_HEX));
        assert_eq!(&coinbase[25..41], &hex_decode(GENESIS_COINBASE_MESSAGE_HEX));
        assert_eq!(coinbase[41], 0, "exist flag");
        assert_eq!(
            core::str::from_utf8(&coinbase[25..41]),
            Ok(GENESIS_COINBASE_MESSAGE)
        );
    }

    #[test]
    fn header_consts_match_intro_bytes() {
        assert_eq!(GENESIS_HEIGHT, 0);
        assert_eq!(GENESIS_TIMESTAMP, 1_549_250_700);
        assert_eq!(GENESIS_NONCE, 160_117_829);
        assert_eq!(GENESIS_DIFFICULTY, 0);
        assert_eq!(hex_decode(GENESIS_HASH_HEX).len(), 32);
    }
}
