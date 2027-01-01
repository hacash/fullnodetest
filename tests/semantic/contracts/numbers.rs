use super::*;
use Value::{Bool, U8, U16, U32, U64, U128};

// Wire operands and expected typed outputs are separate. The special operand
// t always comes from the actual payment bytes in the first local.
fn quote(id: usize) -> (Vec<Vec<u8>>, Vec<Value>) {
    let high = 1_u128 << 127;
    let word = 1_u128 << 64;
    let max = u128::MAX;
    fn wide(n: &[u8], tag: vmwire::rt::Bytecode) -> Vec<u8> {
        let mut code = Vec::new();
        put_literal(&mut code, n);
        code.push(tag as u8);
        code
    }
    macro_rules! op {
        (t) => {
            bc![GET0, P2, BYTE]
        };
        (amount) => {
            bc![GET0]
        };
        (v) => {
            bc![GET0]
        };
        (yes) => {
            bc![PTRUE]
        };
        (nil) => {
            bc![PNIL]
        };
        (ff) => {
            bc![PBUF, 3, 0, 0, 255]
        };
        (($n:expr,16)) => {
            wide(&($n as u16).to_be_bytes(), CU16)
        };
        (($n:expr,32)) => {
            wide(&($n as u32).to_be_bytes(), CU32)
        };
        (($n:expr,64)) => {
            wide(&($n as u64).to_be_bytes(), CU64)
        };
        (($n:expr,128)) => {
            wide(&($n as u128).to_be_bytes(), CU128)
        };
        (m) => {
            op!((max, 128))
        };
        (w) => {
            op!((word, 128))
        };
        (h) => {
            op!((high, 128))
        };
        (a) => {
            op!((max - 2, 128))
        };
        (b) => {
            op!((max - 1, 128))
        };
        (($op:ident : $i:literal)) => {
            bc![$op, $i]
        };
        ($n:literal) => {
            bc![PU8, $n]
        };
        ($inst:ident) => {
            bc![$inst]
        };
    }
    macro_rules! x {($($arg:tt),*)=>{[$(op!($arg)),*].concat()}}
    macro_rules! expressions {($($($arg:tt),+);+)=>{vec![$(x!($($arg),+)),+]}}
    let predicate = x![t,9,2,(FINP3:0)];
    let flags = |v: &[bool]| v.iter().copied().map(Bool).collect::<Vec<_>>();
    let bytes = |v: &[u8]| v.iter().copied().map(U8).collect::<Vec<_>>();
    let large = |v: &[u128]| v.iter().copied().map(U128).collect::<Vec<_>>();
    match id {
        1 => (
            expressions![255,(1,16),ADD;(256,16),(256,64),EQ;t,(1,32),MIN],
            vec![U16(256), Bool(true), U32(1)],
        ),
        2 => (expressions![255, 1, ADD], vec![]),
        3 => (
            expressions![(248,32),t,ADD;255,t,(FIN2:9)],
            bytes(&[255, 255]),
        ),
        4 => (expressions![(249, 32), t, ADD], vec![]),
        5 => (
            expressions![129,(1,64),BSHL;129,(256,16),BOR;129,t,BSHR],
            vec![U8(2), U16(385), U8(1)],
        ),
        6 => (expressions![129, (word + 1, 128), BSHR], vec![]),
        7 => (
            expressions![ff,CU8,yes,CU16,ADD;amount,CU32;nil,CU8],
            vec![U16(256), U32(16_253_191), U8(0)],
        ),
        8 => (expressions![11,t,yes,(FIN3:1)], vec![]),
        9 => (vec![predicate, x![v, 1, EQ]], flags(&[true])),
        10 => (
            expressions![m,m,t,ADDMOD;m,m,t,MULMOD;m,2,m,MULSUB],
            large(&[6, 2, max]),
        ),
        11 => (expressions![1, (4294967296u64, 64), POW], vec![]),
        12 => (
            expressions![5,2,(FIN2:1);5,2,(FIN2:2);5,2,(FIN2:3);5,2,(FIN2:4);t,2,(FIN2:4);6,2,(FIN2:0)],
            bytes(&[2, 3, 3, 2, 4, 3]),
        ),
        13 => (expressions![5,2,(FIN2:4);5,2,(FIN2:0)], bytes(&[2])),
        14 => (
            expressions![m,a,(FIN2:5);m,a,(FIN2:6);m,m,(FIN2:6)],
            large(&[max - 2, max - 1, max]),
        ),
        15 => (
            expressions![t,10,(FIN2:10);251,10,(FIN2:7);251,10,(FIN2:8)],
            bytes(&[0, 250]),
        ),
        16 => (
            expressions![251,(10,16),(FIN2:7);251,(10,16),(FIN2:8);251,10,(FIN2:9);251,(10,16),(FIN2:9);t,(10,16),(FIN2:10)],
            vec![U16(250), U16(260), U8(255), U16(261), U16(0)],
        ),
        17 => (
            expressions![m,m,m,(FIN3:0);t,3,2,(FIN3:10);t,3,2,(FIN3:11);t,3,2,(FIN3:4)],
            vec![U128(max), U8(11), U8(10), U8(10)],
        ),
        18 => (
            expressions![21,24,100,(FIN3:5);21,24,100,(FIN3:6);21,24,100,(FIN3:7);11,3,10,(FIN3:14);11,3,10,(FIN3:15);11,3,10,(FIN3:16);11,3,10,(FIN3:17)],
            bytes(&[12, 13, 12, 14, 15, 8, 7]),
        ),
        19 => (
            expressions![m,m,128,(FIN3:12);m,m,128,(FIN3:13);m,m,(256,16),(FIN3:12);m,m,(256,16),(FIN3:13);m,0,(256,16),(FIN3:13)],
            large(&[max - 1, max, 0, 1, 0]),
        ),
        20 => (
            expressions![m,m,m,(FIN3:18);m,m,m,(FIN3:19);25,3,11,(FIN3:20);25,3,11,(FIN3:21)],
            vec![U128(high - 1), U128(high), U8(9), U8(10)],
        ),
        21 => (expressions![0,t,t,(FIN3:20)], vec![]),
        22 => (expressions![250,(3,64),(2,32),(FIN3:22)], vec![]),
        23 => (
            expressions![(250,16),(3,64),(2,32),(FIN3:22);w,1,t,(FIN3:22)],
            vec![U16(256), U128(word + 7)],
        ),
        24 => (
            expressions![w,w,1,h,(FIN4:1);w,w,1,h,(FIN4:2);w,w,1,h,(FIN4:6);w,w,1,h,(FIN4:7);w,(1u64<<63,64),w,h,(FIN4:10)],
            large(&[2, 3, 1, 2, word]),
        ),
        25 => (
            expressions![a,m,b,m,(FIN4:16);a,m,b,m,(FIN4:19);10,t,1,2,(FIN4:23);10,t,1,2,(FIN4:24)],
            vec![U128(max - 2), U128(max - 1), U8(9), U8(8)],
        ),
        26 => (expressions![t,0,t,0,(FIN4:19)], vec![]),
        27 => (
            expressions![m,a,b,b,(FINP4:1);m,a,b,b,(FINP4:2);m,a,b,b,(FINP4:3);m,t,t,m,(FINP4:3);t,9,2,(FINP3:0)],
            flags(&[true, false, false, true, true]),
        ),
        28 | 29 => (vec![predicate], flags(&[true])),
        30 => (
            expressions![(1197,16),(1200,16),25,(10000,16),(FINP4:0);(1200,16),(1197,16),25,(10000,16),(FINP4:0);(1204,16),(1200,16),25,(10000,16),(FINP4:0)],
            flags(&[true, false, false]),
        ),
        31 => (
            expressions![15,4,10,(FINPOW3:0);10,(4294967296u64,64),10,(FINPOW3:0);0,0,10,(FINPOW3:0)],
            vec![U8(53), U64(10), U8(10)],
        ),
        32 => (expressions![0,0,0,(FINPOW3:0)], vec![]),
        _ => unreachable!(),
    }
}
fn number(f: &Fixture, row: &Row) {
    let id = index(row[0]) + 1;
    let (ops, values) = quote(id);
    let mut funcs = Vec::new();
    let mut receive = bc![PU8, 0x70, P1, SPUT, ALLOC, 1, P1, ITEMGET, PUT, 0];
    let mut bill = Bill(80, 0);
    bill.add(&receive);
    let mut storage = 64;
    let mut kv = vec![(0x70, U8(1))];
    for (i, expression) in ops.iter().enumerate() {
        let mut code = bc![ALLOC, 1, PUT, 0];
        code.extend(expression);
        let fail = i >= values.len();
        let prior = id == 9 && i == 1;
        bill.add(&code);
        code.push(RET as u8);
        if !fail || id == 4 {
            bill.0 += 1;
        }
        let slot = i as u8 + 1;
        let mut fun = u(slot, false, code);
        let result = match (id, i) {
            (2, 0) => Some(ValueTy::U16),
            (3 | 4, 0) => Some(ValueTy::U8),
            _ => None,
        };
        fun.pmdf = FuncArgvTypes::from_types(
            result,
            vec![if prior { ValueTy::Bool } else { ValueTy::Bytes }],
        )
        .unwrap();
        funcs.push(fun);
        let mut stmt = bc![PU8, slot];
        if prior {
            stmt.extend(bc![P1, SGET]);
            storage += 8;
        } else {
            stmt.push(GET0 as u8);
        }
        stmt.extend(bc![CALLSELFPURE, 0, 0, 0, slot]);
        bill.add(&stmt);
        stmt.push(SPUT as u8);
        if !fail {
            bill.0 += 128;
            storage += 32 * (1 + values[i].val_size() as i64);
            kv.push((slot, values[i].clone()));
        }
        receive.extend(stmt);
    }
    let tail = match id {
        28 | 30 => bc![PU8, values.len(), SGET, RET],
        29 => bc![P1, SGET, CU8, RET],
        _ => bc![PFALSE, RET],
    };
    if id == 31 {
        bill.0 += 25 + 265;
    }
    if values.len() == ops.len() {
        bill.add(&tail);
        if (28..=30).contains(&id) {
            storage += 8;
        }
    }
    receive.extend(tail);
    let mut reader_code = Vec::new();
    for (k, v) in &kv {
        reader_code.extend(bc![PU8, *k, SGET, TIS, v.ty(), AST]);
    }
    reader_code.extend(bc![P0, RET]);
    funcs.push(no_args(15, reader_code));
    let image = image(&[], &[], vec![hook(65, receive)], funcs);
    let issuer = account("prior numeric contract deployment");
    let c = ContractAddress::calculate(
        &addr(&issuer),
        &1.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap();
    let setup = Chain::new(addr(&account("prior numeric contractor miner")));
    let parent = fund(&setup.parent(899_999), addr(&issuer), 100_000_000_000);
    let tx = signed(
        3,
        &[&issuer],
        &[],
        zhu(10_000),
        99,
        NOW - 2_000,
        vec![Action::ContractDeploy(vmwire::contract::ContractDeploy {
            protocol_cost: zhu((image.size() as u64 + 64) * 5_000_000),
            nonce: 1.into(),
            contract: image.clone(),
            marks: Default::default(),
            construct_argv: Default::default(),
        })],
    );
    let base = fund(&setup.block(&parent, &[tx]).unwrap(), f.p, 11_000_000_000);
    let tx = f.tx(
        823,
        99,
        c,
        vec![s11(vec![
            pay(f.p, c.to_addr(), 7),
            pay(f.p, addr(&f.other), 3),
        ])],
    );
    let stop = if row[8] == "ACCEPT" {
        "-"
    } else {
        match id {
            4 => "error:CallArgvTypeFail",
            8 => "error:CastFail",
            29 => "Payable",
            _ => "error:Arithmetic",
        }
    };
    let keep = stop == "-" && id != 28;
    let credit = if id == 28 {
        300_000_000
    } else if keep {
        700_000_000
    } else {
        0
    };
    bill.1 += load(&image);
    let p = Prediction::new(bill.price(storage, if id == 28 { 80 } else { 40 }), stop)
        .movement(-credit);
    let out = run(f, &base, &[tx], "", &[p], true);
    assert_eq!(writes(&out.reports[0]), kv);
    check_record(
        &out.snap,
        c,
        &image,
        if keep { &kv } else { &[] },
        if keep { 700_000_000 } else { 0 },
    );
    assert_eq!(
        zbal(&out.snap, addr(&f.other)),
        if id == 28 { 300_000_000 } else { 0 }
    );
    if keep {
        let check = f.tx(
            824,
            99,
            c,
            vec![main_raw(bc![PNIL, CALLEXTVIEW, 1, 0, 0, 0, 15, POP, END])],
        );
        assert!(f.chain.block(&out.snap, &[check]).is_ok());
    }
}
#[test]
fn arithmetic() {
    let f = Fixture::new();
    for c in cases("NUM") {
        verify(c[0], "BLOCK", || number(&f, &c));
    }
    finish();
}
