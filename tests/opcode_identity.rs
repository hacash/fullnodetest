//! Signed instruction and byte-identity controls on a disposable strict Mainnet branch.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;

use field::AddrOrPtr;
use protocol::transfer::TransferHacTo;
use s::*;
use serde_json::json;
use vmwire::rt::{Bytecode::*, Value};

const HEIGHT: u64 = 900_000;
const BALANCE: u64 = 10_000_000_000;
const FEE: u64 = 10_000;

macro_rules! op { ($($x:expr),* $(,)?)=>{ vec![$($x as u8),*] } }

struct Fixture {
    chain: Chain,
    payer: sys::Account,
    sink: field::Address,
    parent: Snap,
    list: Vec<field::Address>,
}

impl Fixture {
    fn new() -> Self {
        let payer = account("opcode identity payer");
        let sink = addr(&account("opcode identity recipient"));
        let chain = Chain::new(addr(&account("opcode identity miner")));
        let parent = fund(&chain.parent(HEIGHT), addr(&payer), BALANCE);
        Self {
            chain,
            payer,
            sink,
            parent,
            list: vec![],
        }
    }

    fn check(&self, byte: u8, ir: bool, code: Vec<u8>, accept: bool) -> meter::Report {
        let mut call = maincall(code.clone());
        if ir {
            let Act::ContractMainCall(body) = &mut call else {
                unreachable!()
            };
            body.codeconf = 1.into();
        }
        let amount = u64::from(byte) + 1;
        let actions = vec![
            Act::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(self.sink), zhu(amount))),
            call,
        ];
        let txs = [signed(
            3,
            &[&self.payer],
            &self.list,
            zhu(FEE),
            99,
            NOW - 1,
            actions,
        )];
        let parent = &self.parent;
        let strict = self.chain.execute(parent, &txs);
        let report = meter::trace(&self.chain, parent, &txs, 0);
        let frames = report.frames.iter().map(|f|json!({
            "program":hex::encode(&f.code), "returned":format!("{:?}",f.returned),
            "stop":f.stopped_pc,
            "sites":f.sites.iter().map(|x|json!([x.pc,format!("{:?}",x.operands)])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>();
        note(format!(
            "PROGRAM {}",
            json!({"byte":byte,"ir":ir,"code":hex::encode(&code),
            "frames":frames,"cost":report.cost,"exit":format!("{:?}",report.exit),
            "error":format!("{:?}",report.error)})
        ));
        assert_eq!(zbal(parent, self.sink), 0);
        if accept {
            let out = strict.unwrap();
            assert!(report.error.is_none());
            assert_eq!(zbal(&out.snapshot, self.sink), amount);
            let receipt = &out.step.receipts().unwrap().transactions[1];
            assert_eq!(receipt.gas_used as i64, report.used());
            if (0x90..=0x93).contains(&byte) {
                contracts::log_event(self, byte, &txs, &out.snapshot);
            }
            if (0x96..=0x9f).contains(&byte) {
                contracts::storage(self, byte, &out.snapshot);
            }
            if byte == 0 {
                let to = field::Address::from(<[u8; 21]>::try_from(&code[2..23]).unwrap());
                assert_eq!(zbal(&out.snapshot, to), 100_000_000);
            }
        } else {
            let err = strict.err().expect("candidate unexpectedly accepted");
            assert_eq!(report.error.as_ref().unwrap().msg, err);
        }
        report
    }
}

fn catalog() -> std::collections::BTreeMap<&'static str, u8> {
    let entries = include_str!("../semantics/catalog/opcodes.tsv")
        .lines()
        .skip(1);
    let names = entries
        .map(|line| {
            let mut cols = line.split('\t');
            let byte = u8::from_str_radix(&cols.next().unwrap()[2..], 16).unwrap();
            let name = cols.next().unwrap();
            assert_eq!(
                format!("{:?}", vmwire::rt::Bytecode::try_from_u8(byte).unwrap()),
                name
            );
            (name, byte)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(names.len(), 190);
    names
}

fn test_id(byte: u8) -> String {
    format!("CONTROL.OPCODE.{byte:02x}")
}

fn error_code(report: &meter::Report, code: u16) {
    let err = report.error.as_ref().unwrap();
    assert_eq!(err.code as u16, code, "{err:?}");
}

#[test]
fn signed_byte_admission() {
    let f = Fixture::new();
    let names = catalog();
    for byte in 0..=255 {
        if names.values().any(|x| *x == byte) {
            continue;
        }
        verify(&test_id(byte), "BLOCK", || {
            note("UNASSIGNED");
            f.check(byte, false, op![NOP, END], true);
            let bad = f.check(byte, false, op![byte, END], false);
            error_code(&bad, 221);
            assert!(
                bad.error
                    .unwrap()
                    .msg
                    .contains(&format!("bytecode 0x{byte:02x} is invalid"))
            );
            assert!(bad.frames.is_empty());
            assert_eq!(bad.cost, [0; 4]);
        });
    }
    finish();
}

fn assemble(name: &str, text: &str) -> (u8, usize, Vec<u8>) {
    let names = catalog();
    let byte = names[name];
    let mut pc = None;
    let raw = text
        .split_whitespace()
        .enumerate()
        .map(|(i, token)| {
            if let Some(word) = token.strip_prefix('@') {
                assert_eq!(name, word);
                assert!(pc.replace(i).is_none());
                return byte;
            }
            token.parse().unwrap_or_else(|_| names[token])
        })
        .collect();
    (byte, pc.unwrap(), raw)
}

fn expected(token: &str) -> Value {
    match token {
        "t" => Value::Bool(true),
        "f" => Value::Bool(false),
        "n" => Value::Nil,
        _ => {
            let (width, n) = token.split_once(':').unwrap();
            match width {
                "u8" => Value::U8(n.parse().unwrap()),
                "u16" => Value::U16(n.parse().unwrap()),
                "u32" => Value::U32(n.parse().unwrap()),
                "u64" => Value::U64(n.parse().unwrap()),
                "u128" => Value::U128(n.parse().unwrap()),
                "b" => Value::Bytes(hex::decode(n).unwrap()),
                _ => panic!("unexpected type {width}"),
            }
        }
    }
}

// Compare both type and content. A single NOT inverts the last condition
// on the sibling that must fail. The diagnostic stack is sampled before
// the first check with an ordinary, read-only TxMainAddr yield.
fn asserted(program: &[u8], stack: &[Value], correct: bool) -> Vec<u8> {
    let mut out = program.to_vec();
    out.extend(op![ACTENV, 2, POP]);
    for (i, item) in stack.iter().enumerate().rev() {
        if *item == Value::Nil {
            out.push(TNIL as u8);
        } else {
            out.extend(op![DUP, TIS, item.ty_num(), AST]);
            match item {
                Value::Bool(v) => out.push(if *v { PTRUE } else { PFALSE } as u8),
                Value::U8(v) => out.extend(op![PU8, *v]),
                Value::U16(v) => out.extend(op![PU16, *v >> 8, *v]),
                Value::U32(_) | Value::U64(_) | Value::U128(_) => {
                    let value = item.extract_u128().unwrap();
                    let raw = value.to_be_bytes();
                    let start = raw.iter().position(|x| *x != 0).unwrap_or(15);
                    out.extend(op![PBUF, 16 - start]);
                    out.extend_from_slice(&raw[start..]);
                    out.extend(op![CTO, item.ty_num()]);
                }
                Value::Bytes(bytes) => {
                    out.extend(op![PBUF, bytes.len()]);
                    out.extend(bytes);
                }
                _ => unreachable!(),
            }
            out.push(EQ as u8);
        }
        if !correct && i == 0 {
            out.push(NOT as u8);
        }
        out.push(AST as u8);
    }
    out.push(END as u8);
    out
}

fn probe(f: &Fixture, byte: u8, body: &[u8], stack: &[Value]) -> meter::Report {
    let test = |ok| {
        let code = asserted(body, stack, ok);
        let report = f.check(byte, false, code.clone(), ok);
        let main = &report.frames[0];
        assert_eq!(main.code, code);
        let point = main.sites.last().unwrap();
        assert_eq!(point.pc, body.len());
        assert_eq!(point.operands, stack);
        if ok {
            assert_eq!(main.returned, Some(Value::Nil));
        } else {
            error_code(&report, 652);
            assert!(format!("{:?}", report.exit).contains("Assert"));
            assert_eq!(main.stopped_pc, code.len() - 1);
        }
        report
    };
    let accepted = test(true);
    test(false);
    accepted
}

#[test]
fn signed_value_oracles() {
    let f = Fixture::new();
    for row in include_str!("semantic/opcode_identity/values.tsv")
        .lines()
        .skip(1)
    {
        let mut cols = row.split('\t');
        let name = cols.next().unwrap();
        let stack = cols.next().unwrap();
        let (byte, pc, body) = assemble(name, cols.next().unwrap());
        verify(&test_id(byte), "BLOCK", || {
            let want: Vec<_> = stack.split(',').map(expected).collect();
            note(format!("VALUE {pc} {stack}"));
            let rep = probe(&f, byte, &body, &want);
            if matches!(name, "NOP" | "BURN" | "ROLL0") {
                let mut no_op = body.clone();
                no_op.drain(pc..pc + if name == "BURN" { 3 } else { 1 });
                let base = f.check(byte, false, asserted(&no_op, &want, true), true);
                let delta = std::array::from_fn::<_, 4, _>(|i| rep.cost[i] - base.cost[i]);
                note(format!("Increment {delta:?}"));
                assert_eq!(
                    delta,
                    [
                        1,
                        match name {
                            "BURN" => 67,
                            "ROLL0" => 1,
                            _ => 0,
                        },
                        0,
                        0
                    ]
                );
            }
        });
    }
    finish();
}

fn control_program(name: &str, tokens: &str) -> Vec<u8> {
    let names = catalog();
    if tokens.contains('@') {
        assemble(name, tokens).2
    } else {
        tokens
            .split_whitespace()
            .map(|w| w.parse().unwrap_or_else(|_| names[w]))
            .collect()
    }
}

#[test]
fn signed_flow_and_lowering() {
    let f = Fixture::new();
    let names = catalog();
    for line in include_str!("semantic/opcode_identity/control.tsv")
        .lines()
        .skip(1)
    {
        let [name, yes, no, why] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let byte = names[name];
        let ir = name.starts_with("IR");
        verify(&test_id(byte), "BLOCK", || {
            note(format!("{} {why}", if ir { "LOWER" } else { "FLOW" }));
            assert!(yes.contains('@') || no.contains('@'));
            let good = f.check(byte, ir, control_program(name, yes), true);
            let bad = f.check(byte, ir, control_program(name, no), false);
            assert_eq!(good.frames.len(), 1);
            assert_eq!(bad.frames.len(), 1);
            let actual = bad.exit.as_ref().unwrap();
            match why {
                "Never" => error_code(&bad, 224),
                "True" => {
                    assert_eq!(good.frames[0].returned, Some(Value::Bool(false)));
                    assert_eq!(bad.frames[0].returned, Some(Value::Bool(true)));
                    assert_eq!(actual.returned, Some(Value::Bool(true)));
                }
                _ => {
                    let trap = actual.trap.as_ref().unwrap();
                    assert_eq!(format!("{:?}", trap.kind), why);
                    let expected = match why {
                        "Require" => REQ,
                        "Throw" => ERR,
                        "Assert" => AST,
                        "Abort" => ABT,
                        _ => unreachable!(),
                    };
                    assert_eq!(bad.frames[0].code[trap.pc as usize], expected as u8);
                    error_code(&bad, if why == "Require" { 651 } else { 652 });
                    assert_eq!(
                        trap.value,
                        matches!(why, "Require" | "Throw").then_some(Value::U8(73))
                    );
                }
            }
            if ir {
                let raw = f.check(byte, false, op![byte, END], false);
                error_code(&raw, 221);
                assert!(raw.frames.is_empty());
                assert!(
                    raw.error
                        .unwrap()
                        .msg
                        .contains(&format!("IR bytecode {name} is not allowed"))
                );
            }
        });
    }
    finish();
}

#[path = "semantic/opcode_identity/contracts.rs"]
mod contracts;
