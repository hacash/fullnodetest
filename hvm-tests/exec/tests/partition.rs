//! Frozen opcode partition including IRLIST (0xfa) from VMIR-SPEC §1.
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
        b"IIIIIIIIIII..xxx", // 0xf0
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
    assert_eq!(counts, [66, 11, 38, 141]);
}

/// One byte exposes the dispatch boundary even for instructions whose
/// operands are missing. Reserved bytes fail before settlement, while IR
/// bytes reach local settlement before the interpreter reports InstInvalid.
#[cfg(feature = "builtin")]
#[test]
fn dispatch_preserves_pc_and_settlement_order() {
    use hvm_exec::{
        rt::{GasTable, ItrErr, ItrErrCode, SpaceCap},
        Builtin, Executor, Poll, Prices, Rules, Run, Stop, Work,
    };
    let rules = Rules {
        policy: &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        cap: &SpaceCap::new(0),
        table: &GasTable::new(0),
        prices: &Prices::default(),
        fitsh: false,
        diagnostics: true,
    };
    for byte in 0u8..=255 {
        for reject_cost in [false, true] {
            let code = [byte];
            let mut poll = Poll::new(None);
            let mut work = Work::new(vec![], 64, 64);
            let mut costs = vec![];
            let mut run = Run::new(&code, rules, &mut poll, |cost| {
                costs.push(cost.into_parts());
                if reject_cost {
                    return Err(ItrErr::code(ItrErrCode::OutOfGas));
                }
                Ok(())
            });
            let result = Builtin.resume(&(), &mut work, &mut run);
            let (result, trap) = run.finish(result);
            let error = result.as_ref().err().map(|e| e.0);
            match Bytecode::try_from_u8(byte) {
                Err(_) => {
                    assert_eq!(error, Some(ItrErrCode::InstInvalid), "{byte:#04x}");
                    assert_eq!(work.pc, 0);
                    assert!(costs.is_empty());
                }
                Ok(op) if is_host(op) => {
                    assert!(matches!(result, Ok(Stop::Host)), "{op:?}");
                    assert_eq!(work.pc, 0);
                    assert!(costs.is_empty());
                }
                Ok(op) => {
                    assert_eq!(work.pc, 1, "{op:?}");
                    let resource = match op {
                        Bytecode::ROLL0 => 1,
                        Bytecode::SWAP => 2,
                        _ => 0,
                    };
                    assert_eq!(costs, [(rules.table.gas(byte), resource)], "{op:?}");
                    if reject_cost {
                        assert_eq!(error, Some(ItrErrCode::OutOfGas), "{op:?}");
                        assert!(trap.is_none(), "{op:?}");
                    } else {
                        assert_eq!(
                            error == Some(ItrErrCode::InstInvalid),
                            op.is_ir_node(),
                            "{op:?}"
                        );
                    }
                }
            }
        }
    }
}
