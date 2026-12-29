//! LOG1..LOG4 reference bytes for the standalone HVM event codec.
use field::{Address, Encode};
use vmwire::{receipt::VmLog, rt::Value, ChainPolicy, Signer};

#[test]
fn log_payloads_decode_exactly_and_round_trip() {
    let policy = ChainPolicy::from_bits(1, Signer::Version(0)).unwrap();
    let samples = [
        "0000000000000000000000000000000000000000000221000000080004540057ff",
        "00000000000000000000000000000000000000000002210301010000080004540057ff",
        "00000000000000000000000000000000000000000002210301010900000000000000000000000000000000000000000000080004540057ff",
        "00000000000000000000000000000000000000000002210301010900000000000000000000000000000000000000000006ffffffffffffffffffffffffffffffff080004540057ff",
    ];
    let topics = [
        Value::U8(33),
        Value::U16(257),
        Value::Address(Address::default()),
        Value::U128(u128::MAX),
    ];
    for (i, hex) in samples.iter().enumerate() {
        let raw = (0..hex.len())
            .step_by(2)
            .map(|j| u8::from_str_radix(&hex[j..j + 2], 16).unwrap())
            .collect::<Vec<_>>();
        let mut items = topics[..=i].to_vec();
        items.push(Value::Bytes(vec![0x54, 0, 0x57, 0xff]));
        let expected = VmLog::new(Address::default(), items).unwrap();
        let actual = VmLog::from_bytes(&raw, policy.context()).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.encode(), raw);
        for end in 0..raw.len() {
            assert!(VmLog::from_bytes(&raw[..end], policy.context()).is_err());
        }
        let mut trailing = raw;
        trailing.push(0);
        assert!(VmLog::from_bytes(&trailing, policy.context()).is_err());
    }
}
