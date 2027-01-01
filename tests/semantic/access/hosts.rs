use super::*;
use base::{CoreStateRead, corestate::diamond_key};
use field::{DiamondInscript, Inscripts, SatoshiAuto};
use protocol::{
    mainnet::{inscription::HacdInscEdit, state::MintStateRead},
    transfer::*,
};
const GEM: DiamondName = DiamondName::from(*b"WTYUIA");
const ID: u64 = 1025;
fn seed(b: &Book, kind: u16) -> Snap {
    let mut p = parent(b);
    for a in [b.aa, b.bb] {
        let mut pos = bal(&p, a);
        pos.satoshi = SatoshiAuto::from_satoshi(&9u64.into()).unwrap();
        p = put(&p, a, pos)
    }
    p = add_asset(&p, ID, b.ww, 30, &[(b.aa, 15), (b.bb, 15)]);
    let src = if matches!(kind, 5 | 7 | 34) {
        b.aa
    } else {
        b.bb
    };
    p = title(&p, src, &[*b"WTYUIA"]);
    let mut gem = CoreStateRead::wrap(&reader(&p))
        .diamond(&GEM)
        .unwrap()
        .unwrap();
    gem.inscripts = Inscripts::from(vec![DiamondInscript {
        engraved_type: 1u8.into(),
        content: BytesW1::from(b"old".to_vec()).unwrap(),
    }])
    .unwrap();
    gem.prev_engraved_height = 800000u64.into();
    p = set(&p, &diamond_key(&GEM), gem.encode());
    let mut t = MintStateRead::wrap(&reader(&p)).get_mint_total().unwrap();
    t.diamond_engraved = 1u64.into();
    t.dia_insc_push = 1u64.into();
    t.dia_insc_live_diamond = 1u64.into();
    set(&p, MintStateRead::TOTAL_KEY, t.encode())
}
pub(super) fn action(b: &Book, kind: u16) -> Act {
    let (src, dst) = (AddrOrPtr::Addr(b.bb), AddrOrPtr::Addr(b.cc));
    let list = DiamondNameListMax200::from(vec![GEM]).unwrap();
    let atoms = asset(ID, 3);
    match kind {
        1 => pay(b.cc, zhu(3)),
        13 => from(b.bb, zhu(3)),
        14 => move_hac(b.bb, b.cc, zhu(3)),
        10 => Act::TransferSatTo(TransferSatTo::new(dst, 3u64.into())),
        11 => Act::TransferSatFrom(TransferSatFrom::new(src, 3u64.into())),
        12 => Act::TransferSatFromTo(TransferSatFromTo::new(src, dst, 3u64.into())),
        17 => Act::TransferAssetTo(TransferAssetTo::new(dst, atoms)),
        18 => Act::TransferAssetFrom(TransferAssetFrom::new(src, atoms)),
        19 => Act::TransferAssetFromTo(TransferAssetFromTo::new(src, dst, atoms)),
        5 => Act::TransferHacdSingleTo(TransferHacdSingleTo::new(GEM, dst)),
        6 => Act::TransferHacdFromTo(TransferHacdFromTo::new(src, dst, list)),
        7 => Act::TransferHacdTo(TransferHacdTo::new(dst, list)),
        8 => Act::TransferHacdFrom(TransferHacdFrom::new(src, list)),
        34 => Act::HacdInscEdit(HacdInscEdit {
            diamond: GEM,
            index: 0u8.into(),
            protocol_cost: Amount::coin(10, 246),
            engraved_type: 1u8.into(),
            engraved_content: BytesW1::from(b"new".to_vec()).unwrap(),
        }),
        _ => unreachable!(),
    }
}
pub(super) fn io(b: &Book, kind: u16) -> (Vec<u8>, Option<Value>) {
    use Value::{Bool, Bytes, U8, U16, U64};
    let who = |tail: &[u8]| [b.bb.as_bytes(), tail].concat();
    let names = [&[1u8][..], GEM.as_ref()].concat();
    let keys = [vec![2], b.aa.encode(), b.bb.encode()].concat();
    let number = 1u64.to_be_bytes().to_vec();
    let visual = vec![0x13, 0x01, 0x23, 0x45, 0x33, 0x33, 0x33, 0x33, 0x33, 0x30];
    let gene = vec![0x13; 32];
    let serial = fold(ID).encode();
    let (req, want) = match kind {
        0x701 => (vec![], U64(H0)),
        0x702 => (vec![], Value::Address(b.aa)),
        0x703 => (vec![], Value::Address(b.mm)),
        0x704 | 0x705 => (vec![], U8(1)),
        0x601 => (
            b.bb.encode(),
            Bytes(
                [
                    1u32.to_be_bytes().to_vec(),
                    9u64.to_be_bytes().to_vec(),
                    Amount::mei(40).encode(),
                ]
                .concat(),
            ),
        ),
        0x602 => (who(&serial), U64(15)),
        0x603 => (who(&[2]), U64(9)),
        0x604 => (
            serial,
            Bytes([vec![2], 30u64.to_be_bytes().to_vec(), b.ww.encode()].concat()),
        ),
        0x605 => (who(&[vec![1], serial, vec![15]].concat()), Bool(true)),
        0x606 => (
            who(&[2, 2, 3]),
            Bytes([vec![2], 9u64.to_be_bytes().to_vec(), number].concat()),
        ),
        0x609 => (b.aa.encode(), Bool(true)),
        0x60a => (keys, U8(1)),
        0x60b => ([keys, vec![1]].concat(), Bool(true)),
        0x611 => (GEM.encode(), U8(1)),
        0x612 => ([GEM.encode(), vec![0]].concat(), Bytes(b"old".to_vec())),
        0x614 => (names, Bytes(b.bb.encode())),
        0x615 => (names, Bytes([number, visual, gene].concat())),
        0x616 => (names, Bytes(number)),
        0x617 => (names, Bytes(visual)),
        0x618 => (names, Bytes(gene)),
        0x621 => (vec![0], Bytes(vec![0x61])),
        0x622 => (vec![], Bytes(vec![0x61])),
        0x623 => (vec![0, 0, 1, 0, 3], Bytes(vec![9, 8])),
        0x624 => (vec![0], U16(4)),
        _ => {
            let raw = action(b, kind).encode();
            assert_eq!(raw[..2], kind.to_be_bytes());
            return (raw[2..].to_vec(), None);
        }
    };
    (req, Some(want))
}
// Check the exact typed result AND an older stack cell. An unexpected Nil
// produced by ACTION or an extra operand retained by ACTVIEW fails the block.
fn program(kind: u16, req: &[u8], expected: &Option<Value>) -> Vec<u8> {
    let mut out = op![PU8, 119];
    if kind >> 8 != 7 {
        out.extend(if req.is_empty() {
            op![PNIL]
        } else {
            literal(req)
        })
    }
    out.extend(kind.to_be_bytes());
    if let Some(value) = expected {
        match value {
            Value::Bytes(v) => out.extend(literal(v)),
            Value::Address(x) => {
                out.extend(literal(x.as_bytes()));
                out.extend(op![CTO, ValueTy::Address])
            }
            Value::U8(v) => out.extend(op![PU8, *v]),
            Value::U16(v) => out.extend(op![PU16, *v >> 8, *v]),
            Value::U64(v) => {
                out.extend(literal(&v.to_be_bytes()));
                out.extend(op![CU64])
            }
            Value::Bool(true) => out.extend(op![PTRUE]),
            _ => unreachable!(),
        }
        out.extend(op![EQ, AST])
    }
    out.extend(op![PU8, 119, EQ, AST, P0, RET]);
    out
}
fn transfer_result(s: &Snap, b: &Book, k: u16) {
    let dst = if matches!(k, 8 | 11 | 13 | 18) {
        b.aa
    } else {
        b.cc
    };
    let src = if matches!(k, 1 | 5 | 7 | 10 | 17) {
        b.aa
    } else {
        b.bb
    };
    match k {
        1 | 13 | 14 => {
            assert_eq!(zbal(s, b.bb), 40 * ONE - if src == b.bb { 3 } else { 0 });
            assert_eq!(zbal(s, b.cc), u64::from(dst == b.cc) * 3);
        }
        10..=12 => {
            assert_eq!(bal(s, src).satoshi.uint(), 6);
            assert_eq!(bal(s, dst).satoshi.uint(), if dst == b.aa { 12 } else { 3 })
        }
        17..=19 => {
            assert_eq!(holding(s, src, ID), 12);
            assert_eq!(holding(s, dst, ID), if dst == b.aa { 18 } else { 3 })
        }
        5..=8 => {
            let v = reader(s);
            let view = CoreStateRead::wrap(&v);
            assert_eq!(view.diamond(&GEM).unwrap().unwrap().address, dst);
            assert_eq!(bal(s, src).diamond.uint(), 0);
            assert_eq!(bal(s, dst).diamond.uint(), 1);
            assert_eq!(
                view.diamond_owned(&dst).unwrap().unwrap().readable(),
                "WTYUIA"
            );
            assert!(view.diamond_owned(&src).unwrap().is_none());
        }
        34 => {
            let gem = CoreStateRead::wrap(&reader(s))
                .diamond(&GEM)
                .unwrap()
                .unwrap();
            assert_eq!(gem.inscripts.as_list()[0].content.as_ref(), b"new");
        }
        _ => unreachable!(),
    }
}
fn verify_host(b: &Book, r: &[&str]) {
    let site = r[1];
    let k = r[3].parse::<u16>().unwrap();
    let (req, value) = io(b, k);
    let code = program(k, &req, &value);
    let images = Images::new(site, code.clone());
    let sign = matches!(k, 6 | 8 | 11 | 12 | 13 | 14 | 18 | 19);
    let ctx = assemble(b, site, images, seed(b, k), sign);
    let (out, trace) = ctx.execute(b);
    let allowed = r[5] == "DISPATCH";
    if !allowed {
        failure(out, "ActDisabled");
    } else {
        let product = out.unwrap();
        let s = &product.snapshot;
        if k < 256 {
            transfer_result(s, b, k)
        } else {
            assert_eq!(zbal(s, b.cc), 0)
        }
        if let Some(a) = ctx.script {
            assert_eq!(zbal(s, a), 4)
        }
        if site.starts_with("A") && site != "A6" {
            assert_eq!(zbal(s, addr_of(b, A)), 1)
        }
    }
    let f = trace
        .frames
        .iter()
        .find(|frame| frame.code == code)
        .expect("probe entered");
    let e = f
        .sites
        .iter()
        .find(|p| f.code[p.pc..].starts_with(&k.to_be_bytes()))
        .expect("host reached");
    let mut stack = e.operands.clone();
    if k >> 8 != 7 {
        let input = stack.pop().unwrap();
        assert_eq!(
            input,
            if req.is_empty() {
                Value::Nil
            } else {
                Value::Bytes(req)
            }
        );
    }
    assert_eq!(stack.last(), Some(&Value::U8(119)));
    if allowed {
        if let Some(v) = value {
            stack.push(v)
        }
        assert_eq!(e.resumed, Some(stack));
        assert_eq!(f.returned, Some(Value::U8(0)));
    } else {
        assert!(e.resumed.is_none());
        assert!(f.returned.is_none())
    }
}
#[test]
fn host_policy_and_operands() {
    let b = Book::new();
    let mut counts = [0usize; 2];
    for r in table(include_str!("../../../semantics/hvm/permissions.tsv")) {
        counts[usize::from(r[5] == "DISPATCH")] += 1;
        verify(r[0], "BLOCK", || verify_host(&b, &r))
    }
    assert_eq!(counts, [369, 489]);
    finish()
}
