//! Frozen from the decoder and service dispatch before the shared classifier.
use hvm_exec::{host_kind, is_host, rt::Bytecode, HostKind::*};

#[test]
fn opcode_partition() {
    let rows = [
        b"A.....AANNN.....", // 0x0
        b"..UUUUUUUUUUU...", // 0x10
        b"xxxxxxxxxxxx....", // 0x20
        b"xxxxx.xxxxxxx...", // 0x30
        b"xxxxxxxxxxxxxxxx", // 0x40
        b"xxx.....xxxxxxxx", // 0x50
        b"xxxxxxxxxxxxxx..", // 0x60
        b"VVVVVVV..xxxxxxx", // 0x70
        b"xxxx.....xxxxxxx", // 0x80
        b"LLLL..SSDDDDDDDD", // 0x90
        b"xxxxxxxxx..xxxxx", // 0xa0
        b"xxxxxxxxxxxxxx..", // 0xb0
        b"xxxxxxxx..xxxxxx", // 0xc0
        b"................", // 0xd0
        b"xxxxxxx...xxxxxx", // 0xe0
        b"IIIIIIIIII...xxx", // 0xf0
    ];
    let mut counts = [0; 4];
    for byte in 0u8..=255 {
        let actual = match Bytecode::try_from_u8(byte) {
            Err(_) => {
                counts[0] += 1;
                b'.'
            }
            Ok(op) if op.is_ir_node() => {
                assert!(!is_host(op));
                counts[1] += 1;
                b'I'
            }
            Ok(op) => {
                counts[if is_host(op) { 2 } else { 3 }] += 1;
                match host_kind(op) {
                    None => b'x',
                    Some(Action) => b'A',
                    Some(UserCall) => b'U',
                    Some(Native) => b'N',
                    Some(Volatile) => b'V',
                    Some(Log) => b'L',
                    Some(Status) => b'S',
                    Some(Storage) => b'D',
                }
            }
        };
        assert_eq!(
            actual,
            rows[(byte >> 4) as usize][(byte & 15) as usize],
            "opcode {byte:#04x}"
        );
    }
    assert_eq!(counts, [67, 10, 38, 141]);
}
