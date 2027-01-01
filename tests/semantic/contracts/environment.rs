use super::*;
use Value::{Bool, Bytes, U8, U16, U64, U128};
use field::{
    AssetAmt, AssetSmelt, BlockHeight, BytesW1, BytesW4, Decode, DiamondInscript, DiamondNumber,
    DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt, DiamondSto, Fold64, Inscripts, Uint8,
};
use protocol::{
    guard::{Blob, Message, RequiredSigners},
    mainnet::state::MintStateRead,
    transfer::{TransferAssetFromTo, TransferHacdFromTo},
};
const H: u64 = 812542;

// Public mint metadata for records 1..161. These are the 0x0f records of
// strict.812542.bin in the local 812542 replay. Whole-snapshot SHA-256:
// f1990fa963e104abec7f0af594d120ec7dd6d9e78dad21df1969d0619e0e6923.
// The detached parent independently assigns the ownership under test.
fn smelts() -> Vec<DiamondSmelt> {
    rows(include_str!("env_mint.tsv"))
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let raw = hex::decode(row[1]).unwrap();
            let item = DiamondSmelt::decode(&raw, mainnet::params::address_policy().context())
                .unwrap()
                .0;
            assert_eq!(item.encode(), raw);
            assert_eq!(item.number.uint(), (i + 1) as u32);
            item
        })
        .collect()
}
fn visual(m: &DiamondSmelt) -> Vec<u8> {
    let alphabet = b"WTYUIAHXVMEKBSZN";
    let mut nibbles = m
        .diamond
        .as_ref()
        .iter()
        .map(|x| alphabet.iter().position(|c| c == x).unwrap() as u8)
        .collect::<Vec<_>>();
    nibbles.extend(m.life_gene.as_ref()[20..31].iter().map(|n| n & 15));
    nibbles.push(0);
    let mut out = vec![m.life_gene.as_ref()[31]];
    out.extend(nibbles.chunks_exact(2).map(|p| (p[0] << 4) | p[1]));
    out
}
fn rights(base: &Snap, a: Address, b: Address, items: &[DiamondSmelt], inscribe: bool) -> Snap {
    use base::corestate::*;
    let mut next = base.fork();
    let mut totals = MintStateRead::wrap(&reader(base)).get_mint_total().unwrap();
    totals.minted_diamond = DiamondNumber::from(items.len() as u32);
    for (i, m) in items.iter().enumerate() {
        let owner = if inscribe && i == 1 { b } else { a };
        let ins = if inscribe && i == 0 {
            totals.dia_insc_push = Uint8::from(2);
            totals.dia_insc_live_diamond = Uint8::from(1);
            totals.diamond_engraved = Uint8::from(2);
            [b"a".to_vec(), b"bc".to_vec()]
                .into_iter()
                .map(|data| DiamondInscript {
                    engraved_type: 0.into(),
                    content: BytesW1::from(data).unwrap(),
                })
                .collect()
        } else {
            vec![]
        };
        let data = DiamondSto {
            status: 1.into(),
            address: owner,
            prev_engraved_height: BlockHeight::from(if ins.is_empty() { 0 } else { H - 1 }),
            inscripts: Inscripts::from(ins).unwrap(),
        };
        next.set(&diamond_key(&m.diamond), data.encode());
        next.set(&diamond_smelt_key(&m.diamond), m.encode());
        next.set(&diamond_name_key(m.number), m.diamond.encode());
    }
    next.set(&latest_diamond_key(), items.last().unwrap().encode());
    next.set(MintStateRead::TOTAL_KEY, totals.encode());
    for (owner, group) in if inscribe {
        vec![(a, &items[..1]), (b, &items[1..])]
    } else {
        vec![(a, items)]
    } {
        let names = group
            .iter()
            .flat_map(|m| m.diamond.encode())
            .collect::<Vec<_>>();
        let mut bal = CoreStateRead::wrap(&reader(base))
            .balance(&owner)
            .unwrap()
            .unwrap_or_default();
        bal.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(group.len() as u32));
        next.set(&balance_key(&owner), bal.encode());
        next.set(
            &diamond_owned_key(&owner),
            DiamondOwnedForm {
                names: BytesW4::from(names).unwrap(),
            }
            .encode(),
        );
    }
    next.freeze().unwrap().0
}
fn fold(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
fn issue(base: &Snap, a: Address, groups: &[(Address, u64)]) -> Snap {
    let supply = groups.iter().map(|(_, n)| n).sum::<u64>();
    let asset = AssetSmelt {
        issuer: a,
        serial: fold(1025),
        supply: fold(supply),
        decimal: 2.into(),
        ticket: BytesW1::from(vec![b'X']).unwrap(),
        name: BytesW1::from(b"TokenX".to_vec()).unwrap(),
    };
    let mut out = set(
        base,
        &base::corestate::asset_key(&asset.serial),
        asset.encode(),
    );
    let mut mint = MintStateRead::wrap(&reader(base)).get_mint_total().unwrap();
    mint.created_asset = 1.into();
    mint.asset_issue_burn_238 = 80_000_000_000u128.into();
    out = set(&out, MintStateRead::TOTAL_KEY, mint.encode());
    let mut rec = HacReconciliation::read(&reader(base)).unwrap();
    rec.protocol_burn = rec.protocol_burn.add_exact(&Amount::mei(8)).unwrap();
    out = set(&out, HacReconciliation::KEY, rec.encode());
    for &(who, n) in groups {
        let mut bal = CoreStateRead::wrap(&reader(&out))
            .balance(&who)
            .unwrap()
            .unwrap_or_default();
        bal.assets
            .push(AssetAmt {
                serial: fold(1025),
                amount: fold(n),
            })
            .unwrap();
        out = set(&out, &base::corestate::balance_key(&who), bal.encode());
    }
    out
}
fn send(src: Address, dst: Address, n: u64) -> Action {
    Action::TransferAssetFromTo(TransferAssetFromTo::new(
        src.into(),
        dst.into(),
        AssetAmt {
            serial: fold(1025),
            amount: fold(n),
        },
    ))
}
fn amount(p: &Snap, a: Address) -> u64 {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
        .asset(fold(1025))
        .map_or(0, |v| v.amount.uint())
}
fn setup(f: &Fixture, images: &[ContractSto]) -> Snap {
    let chain = Chain::new(addr(&account("environment setup miner")));
    let mut base = fund(
        &chain.parent(if images.is_empty() { H } else { H - 1 }),
        f.p,
        100_000_000_000,
    );
    if !images.is_empty() {
        let txs = images
            .iter()
            .enumerate()
            .map(|(i, record)| f.deployment(i as u32 + 1, record))
            .collect::<Vec<_>>();
        base = chain.block(&base, &txs).unwrap();
    }
    fund(&base, f.p, 10_000_000_000)
}
fn blob(d: Vec<u8>) -> Action {
    Action::Blob(Blob::new(BytesW2::from(d).unwrap()))
}
fn msg(d: &[u8]) -> Action {
    Action::Message(Message::new(BytesW1::from(d.to_vec()).unwrap()))
}
fn concatenate(a: Address, bytes: &[u8]) -> Vec<u8> {
    [a.as_bytes(), bytes].concat()
}
fn asset(a: Address) -> Vec<u8> {
    concatenate(a, &fold(1025).encode())
}
fn query_results(rep: &meter::Report) -> Vec<Value> {
    let mut reads = [ACTENV, ACTVIEW, NTFUNC, NTCTL, NTENV]
        .into_iter()
        .flat_map(|op| sites(rep, op))
        .collect::<Vec<_>>();
    reads.sort_by_key(|s| s.ordinal);
    reads
        .into_iter()
        .filter_map(|s| s.resumed.as_ref().and_then(|v| v.last()).cloned())
        .collect()
}

struct Queries {
    body: Vec<u8>,
    c: i64,
    r: i64,
    expected: Vec<Value>,
    stop: &'static str,
}
impl Queries {
    fn new() -> Self {
        Self {
            body: vec![],
            c: 48,
            r: 0,
            expected: vec![],
            stop: "-",
        }
    }
    fn literal(&mut self, data: &[u8]) {
        if data.len() < 256 {
            put_literal(&mut self.body, data);
        } else {
            self.body.extend(bc![PBUFL, data.len() >> 8, data.len()]);
            self.body.extend(data);
        }
        self.c += 1;
        self.r += data.len().div_ceil(32) as i64;
    }
    fn op(&mut self, bytes: Vec<u8>, c: i64, r: i64) {
        self.body.extend(bytes);
        self.c += c;
        self.r += r;
    }
    fn env(&mut self, id: u8, value: Value) {
        self.op(bc![ACTENV, id], 28, value.val_size().div_ceil(12) as i64);
        self.expected.push(value);
    }
    fn view(&mut self, id: u8, req: Vec<u8>, value: Value) {
        if req.is_empty() {
            self.op(bc![PNIL], 1, 0);
        } else if req.len() > 1280 {
            let mut start = 0;
            for end in [1051, 2101, 3151, req.len()] {
                self.literal(&req[start..end]);
                start = end;
            }
            self.op(bc![PU8, 4, PACKLIST], 9, 3);
        } else {
            self.literal(&req);
        }
        self.op(bc![ACTVIEW, id], 32, req.len().div_ceil(12) as i64);
        match value {
            Value::Nil => self.stop = "error:ActCallError",
            _ if value.val_size() > 1280 => self.stop = "error:OutOfValueSize",
            _ => {
                self.r += value.val_size().div_ceil(12) as i64;
                self.expected.push(value);
            }
        }
    }
    fn native(&mut self, id: u8, r: i64, value: Value) {
        self.op(bc![NTFUNC, id], 16, r);
        self.expected.push(value);
    }
}
include!("env_next.rs");
fn first(f: &Fixture, id: usize, history: &[DiamondSmelt]) {
    if id == 5 {
        for skip in [false, true] {
            note(format!("ENV-R02 full payload control zero cap={skip}"));
            first_variant(f, id, history, Some(skip));
        }
    }
    if id == 23 {
        note("ENV-R06 alternate t transfer, then the frozen q transfer");
        first_variant(f, id, history, Some(true));
    }
    first_variant(f, id, history, None);
}
fn first_variant(f: &Fixture, id: usize, history: &[DiamondSmelt], control: Option<bool>) {
    let other = control == Some(true);
    let (m, a, b, c) = (
        f.p,
        addr(&f.other),
        addr(&account("environment recipient")),
        f.c(1),
    );
    let mut base = if id == 13 {
        setup(
            f,
            &[image(&[], &[], vec![], vec![no_args(1, bc![P0, RET])])],
        )
    } else {
        setup(f, &[])
    };
    if id == 15 {
        // B sponsors the independent settlement read after M pays A.
        base = fund(&base, b, 100_000_000);
    }
    let mut actions = Vec::new();
    let mut tail = Vec::new();
    let mut q = Queries::new();
    let mut j = 0;
    let mut movement = 0;
    let mut cosign = false;
    let slice =
        |start: u16, end: u16| [&[0][..], &start.to_be_bytes(), &end.to_be_bytes()].concat();
    let set = |keys: &[Address]| {
        let mut data = vec![keys.len() as u8];
        for key in keys {
            data.extend(key.as_bytes());
        }
        data
    };
    let coin = |value: Amount| Bytes([vec![0; 12], value.encode()].concat());
    let mut fallback = false;
    if matches!(id, 8 | 16 | 18 | 20..=22) {
        base = issue(
            &base,
            a,
            &[(
                a,
                match id {
                    8 => 9,
                    18 => 1000,
                    _ => 7,
                },
            )],
        );
    }
    let count = match id {
        16 => 3,
        23 => 5,
        24 => 1,
        25 => 51,
        26 => 2,
        27 => 160,
        28 => 26,
        29 => 161,
        30 => 129,
        31 => 41,
        _ => 0,
    };
    if count > 0 {
        base = rights(&base, a, b, &history[..count], id == 26);
    }
    let names = |indices: &[usize]| {
        indices
            .iter()
            .flat_map(|i| history[i - 1].diamond.encode())
            .collect::<Vec<_>>()
    };
    let batch = |indices: &[usize]| [vec![indices.len() as u8], names(indices)].concat();
    let empty = Value::Nil;
    match id {
        1 | 2 => {
            let top = Action::EnvHeight(vmwire::envfunc::EnvHeight {});
            let nested = Action::BalanceCoin(vmwire::envfunc::BalanceCoin { addr: a });
            actions = if id == 1 {
                vec![top, main_raw(bc![END])]
            } else {
                vec![s11(vec![main_raw(bc![END]), nested])]
            };
            let tx = f.tx(501, 99, c, actions);
            let error = f.chain.block(&base, &[tx]).err().expect("call-only origin");
            note(&error);
            assert!(error.to_lowercase().contains("call"), "{error}");
            next_env(f, id, &base, history, 0);
            return;
        }
        3 | 4 => {
            actions.push(msg(b"a"));
            if id == 3 {
                q.op(bc![PU8, 9], 1, 0);
                q.env(1, U64(H));
                q.view(0x22, vec![], Bytes(vec![0x61]));
            } else {
                q.view(0x22, vec![0], empty);
            }
        }
        5 => {
            let n = if other { 0 } else { 1 };
            actions.extend([msg(b"A"), blob(vec![0]), select(n, n, vec![msg(b"C")])]);
            j = if other { 0 } else { 40 };
            tail.extend([blob(vec![0xff, 0xee]), msg(b"B")]);
            q.env(4, U8(2));
            q.env(5, U8(2));
            for i in 0..2 {
                q.view(0x21, vec![i], Bytes(vec![65 + i]));
                q.view(0x24, vec![i], U16(i as u16 + 1));
                if control.is_some() {
                    q.view(
                        0x23,
                        vec![i, 0, 0, 0, i + 1],
                        Bytes(if i == 0 { vec![0] } else { vec![255, 238] }),
                    );
                }
            }
        }
        6 => {
            actions.extend([msg(b"A"), msg(b"A")]);
            q.view(0x22, vec![], empty);
            fallback = true;
        }
        7 => {
            actions.extend([msg(b""), blob(vec![0, 255, 1])]);
            q.env(4, U8(1));
            q.view(0x22, vec![], Bytes(vec![]));
            q.view(0x24, vec![0], U16(3));
            q.view(0x23, slice(1, 3), Bytes(vec![255, 1]));
            q.view(0x23, slice(3, 3), Bytes(vec![]));
        }
        8 => {
            cosign = true;
            actions.extend([blob(vec![0, 1, 2]), send(a, b, 4)]);
            j = 423;
            q.view(0x23, slice(1, 4), empty);
        }
        9 | 10 => {
            let data = if id == 9 {
                [vec![0; 1279], vec![0xaa, 0xbb]].concat()
            } else {
                vec![255; 1281]
            };
            actions.push(blob(data.clone()));
            q.view(0x24, vec![0], U16(1281));
            if id == 9 {
                q.view(0x23, slice(0, 1280), Bytes(data[..1280].to_vec()));
                q.view(0x23, slice(1280, 1281), Bytes(vec![0xbb]));
            } else {
                q.view(0x23, slice(0, 1281), Bytes(data));
            }
        }
        11 => {
            actions.push(Action::RequiredSigners(
                RequiredSigners::create_by_addrs(vec![a]).unwrap(),
            ));
            cosign = true;
            q.view(9, a.encode(), Bool(true));
            q.view(9, b.encode(), Bool(false));
            let keys = set(&[b, m, a]);
            q.view(10, keys.clone(), U8(2));
            for n in [2, 3] {
                q.view(11, [keys.clone(), vec![n]].concat(), Bool(n == 2));
            }
        }
        12 => q.view(11, [set(&[m, b, b]), vec![1]].concat(), empty),
        13 => {
            q.view(9, c.to_addr().encode(), Bool(false));
            q.view(10, set(&[m, c.to_addr()]), empty);
        }
        14 => {
            let mut keys = vec![m];
            keys.extend((1..200).map(|i| addr(&account(&format!("non-signing candidate {i}")))));
            let req = set(&keys);
            q.view(10, req.clone(), U8(1));
            q.view(11, [req, vec![200]].concat(), Bool(false));
        }
        15 => {
            let locked = 10_000_000_000 - 111_911 * 500;
            q.view(1, m.encode(), coin(zhu(locked)));
            let mut action = payment_body(None, a, 1);
            action.pop();
            q.op(action, 49, 3);
            q.view(1, m.encode(), coin(zhu(locked - 100_000_000)));
            q.view(1, a.encode(), coin(Amount::mei(1)));
            movement = -100_000_000;
        }
        16 => {
            base = fund(&base, a, 200_000_000);
            for serial in [3, 10] {
                q.view(2, concatenate(a, &[serial]), U64(0));
            }
            let mut req = concatenate(a, &[5, 3, 2, 1]);
            req.extend(fold(1025).encode());
            req.push(3);
            let mut result = vec![5];
            for x in [3u64, 0, 200_000_000, 7, 3] {
                result.extend(x.to_be_bytes());
            }
            q.view(6, req, Bytes(result));
        }
        17 => {
            let mut balance = field::Balance::default();
            balance.hacash = Amount::small(15, 239);
            base = s::set(&base, &base::corestate::balance_key(&a), balance.encode());
            q.view(1, a.encode(), coin(balance.hacash));
            q.op(bc![LDROP, 12, DUP], 2, 2);
            q.native(58, 8, Bool(false));
            q.op(bc![POP], 1, 0);
            q.native(53, 8, U128(1));
            q.view(3, concatenate(a, &[1]), empty);
        }
        18 => {
            cosign = true;
            actions.push(send(a, b, 7));
            j = 423;
            let raw = [vec![2], 1000_u64.to_be_bytes().to_vec(), a.encode()].concat();
            q.view(4, fold(1025).encode(), Bytes(raw));
            q.op(bc![DUP], 1, 1);
            q.native(
                77,
                13,
                Value::Tuple(
                    vmwire::rt::TupleItem::new(vec![U8(2), U64(1000), Value::Address(a)]).unwrap(),
                ),
            );
            q.op(bc![POP, P2, PU16, 3, 225, CU64], 4, 0);
            q.literal(a.as_bytes());
            q.op(bc![CTO, ValueTy::Address, PU8, 4, PACKTUPLE], 10, 2);
            q.native(78, 16, Bool(false));
        }
        19 => {
            q.view(2, concatenate(a, &fold(1026).encode()), U64(0));
            q.view(4, fold(1026).encode(), empty);
        }
        20 | 21 => {
            if id == 20 {
                q.view(6, concatenate(a, &[0]), Bytes(vec![0]));
                q.view(5, concatenate(a, &[0]), Bool(true));
            }
            let mut req = concatenate(a, &[2]);
            req.extend(fold(1025).encode());
            req.push(6);
            req.extend(if id == 20 {
                fold(1025).encode()
            } else {
                vec![4]
            });
            req.push(if id == 20 { 7 } else { 0 });
            q.view(5, req, if id == 20 { Bool(false) } else { empty });
            fallback = id == 21;
        }
        22 => {
            for n in [32, 33] {
                let mut req = concatenate(a, &[n]);
                req.extend(fold(1025).encode().repeat(n as usize));
                q.view(
                    6,
                    req,
                    if n == 32 {
                        Bytes([vec![32], 7u64.to_be_bytes().repeat(32)].concat())
                    } else {
                        Value::Nil
                    },
                );
            }
        }
        23 | 26 => {
            cosign = true;
            let item = history[if other {
                4
            } else if id == 23 {
                1
            } else {
                0
            }]
            .diamond;
            let list = field::DiamondNameListMax200::from(vec![item]).unwrap();
            let act = Action::TransferHacdFromTo(TransferHacdFromTo::new(a.into(), b.into(), list));
            actions.push(act);
            if id == 23 {
                q.view(
                    0x14,
                    batch(&[2, 5, 1]),
                    Bytes(if other {
                        [a.encode(), b.encode(), a.encode()].concat()
                    } else {
                        [b.encode(), a.encode(), a.encode()].concat()
                    }),
                );
            } else {
                q.view(0x11, names(&[1]), U8(2));
                q.view(0x11, names(&[2]), U8(0));
                q.view(0x12, [names(&[1]), vec![1]].concat(), Bytes(b"bc".to_vec()));
                q.view(0x14, batch(&[1]), Bytes(b.encode()));
            }
        }
        24 => {
            q.literal(&[]);
            q.op(bc![P0, SWAP, P2, PACKTUPLE], 11, 3);
            q.native(80, 13, Bool(true));
            q.view(0x14, vec![0], empty);
        }
        25 => {
            q.view(
                0x14,
                batch(&(1..=50).rev().collect::<Vec<_>>()),
                Bytes(a.encode().repeat(50)),
            );
            q.view(0x14, batch(&(1..=51).rev().collect::<Vec<_>>()), empty);
        }
        27..=31 => smelt_query(&mut q, history, id, id != 27),
        _ => unreachable!(),
    }
    q.body.push(END as u8);
    if q.stop == "-" {
        q.c += 1;
    }
    let main = main_raw(q.body);
    if fallback {
        actions.push(s11(vec![main, main_raw(bc![END])]));
        j += 40;
    } else {
        actions.push(main);
    }
    actions.extend(tail);
    let tx = f.multi(540, 99, &[c], actions, cosign);
    let plan = Prediction::new([q.c, q.r, 0, j], q.stop).movement(movement);
    let out = run(f, &base, &[tx], "", &[plan], true);
    let report = &out.reports[0];
    assert_eq!(query_results(report), q.expected);
    if id == 3 {
        assert_eq!(
            sites(report, ACTVIEW)[0].resumed.as_ref().unwrap(),
            &[U8(9), U64(H), Bytes(vec![0x61])]
        );
    }
    if id == 18 {
        assert_eq!((amount(&out.snap, a), amount(&out.snap, b)), (993, 7));
    }
    if id == 8 {
        assert_eq!((amount(&out.snap, a), amount(&out.snap, b)), (9, 0));
    }
    if id == 15 {
        assert_eq!(zbal(&out.snap, a), 100_000_000);
    }
    if matches!(id, 23 | 26) {
        let owner = MintStateRead::wrap(&reader(&out.snap))
            .diamond(&history[if other { 4 } else { usize::from(id == 23) }].diamond)
            .unwrap()
            .unwrap();
        assert_eq!(owner.address, b);
    }
    if !matches!(id, 5 | 23) {
        next_env(f, id, &out.snap, history, out.gas);
    }
    if matches!(id, 5 | 23) {
        // New signed transaction on the child. Only the holdings and their
        // current order persist. The old payload projection must be gone.
        let mut next = Queries::new();
        if id == 5 {
            next.env(4, U8(0));
            next.env(5, U8(0));
        } else {
            let received = if other { 5 } else { 2 };
            next.view(3, concatenate(a, &[3]), U64(4));
            next.view(3, concatenate(b, &[3]), U64(1));
            for i in 1..=5 {
                let item = MintStateRead::wrap(&reader(&out.snap))
                    .diamond(&history[i - 1].diamond)
                    .unwrap()
                    .unwrap();
                assert_eq!(item.address, if i == received { b } else { a });
            }
        }
        next.op(bc![END], 1, 0);
        let child = f.tx(541, 99, c, vec![main_raw(next.body)]);
        let follow = run(
            f,
            &out.snap,
            &[child],
            "",
            &[Prediction::new([next.c, next.r, 0, 0], "-")],
            true,
        );
        assert_eq!(query_results(&follow.reports[0]), next.expected);
        note(format!(
            "ENV id={id} control={control:?} payloads={:?} successor={:?}",
            q.expected, next.expected
        ));
    }
}
#[test]
fn queries() {
    let f = Fixture::new();
    let history = smelts();
    for row in cases("ENV").iter().take(31) {
        verify(row[0], "BLOCK", || first(&f, index(row[0]) + 1, &history));
    }
    finish();
}

fn balance_checks(who: &[Address]) -> Vec<u8> {
    let mut b = Vec::new();
    for a in who {
        put_literal(&mut b, &asset(*a));
        b.extend(bc![ACTVIEW, 3, POP]);
    }
    b
}
fn context(f: &Fixture, id: usize) {
    let (l, k, c) = (f.c(1), f.c(2), f.c(3));
    let (m, a, b) = (f.p, addr(&f.other), addr(&account("environment recipient")));
    let (kc, cc) = (k.to_addr(), c.to_addr());
    let empty = || image(&[], &[], vec![], vec![no_args(1, bc![P0, RET])]);
    let mut images = [empty(), empty(), empty()];
    let mut actions = Vec::new();
    let mut bill = Bill(
        if matches!(id, 36 | 37) {
            64
        } else if id >= 41 {
            0
        } else {
            48
        },
        0,
    );
    let mut want = Vec::new();
    let mut j = 0;
    let mut funding = vec![];
    let stop = match id {
        33 | 35 => "disabled",
        34 => "error:ActDisabled",
        37 => "error:CallOtherInP2sh",
        40 => "error:PayableAsset return error code 1",
        41 => "CallInAbst",
        _ => "-",
    };
    let memory = bc![PBUF, 1, b'k', NTCTL, 81];
    let ctxt = bc![NTENV, 1, POP, ACTENV, 2, POP];
    let ident = [ctxt.clone(), bc![ACTENV, 3, POP]].concat();
    let balance = balance_checks(&[cc, kc]);
    match id {
        32 => {
            let library = [ident.clone(), bc![P0, RET]].concat();
            let caller = [ident.clone(), bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1, RET]].concat();
            let main = [
                ident,
                bc![
                    PNIL,
                    CALLEXTVIEW,
                    1,
                    0,
                    0,
                    0,
                    1,
                    POP,
                    PNIL,
                    CALLUSEVIEW,
                    2,
                    0,
                    0,
                    0,
                    1,
                    POP,
                    END
                ],
            ]
            .concat();
            for who in [m, cc, cc, m] {
                want.extend([
                    Value::Address(who),
                    Value::Address(m),
                    Value::Address(f.chain.miner),
                ]);
            }
            bill.add(&library);
            bill.add(&library);
            bill.add(&caller);
            bill.add(&main);
            images[0] = image(&[], &[], vec![], vec![no_args(1, library)]);
            images[2] = image(&[], &[l], vec![], vec![no_args(1, caller)]);
            actions.push(main_raw(main));
        }
        33 => {
            let library = bc![
                PU8, 101, CU64, PU8, 25, CU64, P2, PACKTUPLE, NTFUNC, 111, POP, NTENV, 1, POP, P0,
                RET
            ];
            let main = bc![PNIL, CALLUSEPURE, 2, 0, 0, 0, 1, POP, END];
            bill.add(through(&main, CALLUSEPURE));
            bill.add(through(&library, NTENV));
            bill.1 += 8 + 1 + 1 + 1 - 8;
            want.push(U64(102));
            images[0] = image(&[], &[], vec![], vec![no_args(1, library)]);
            actions.extend([msg(b"m"), main_raw(main)]);
        }
        34 => {
            let main = bc![PNIL, CALL, 20, 1, 0, 0, 0, 1, POP, END];
            bill.add(through(&main, CALL));
            bill.0 += 28;
            images[2] = image(&[], &[], vec![], vec![no_args(1, bc![ACTENV, 4, RET])]);
            actions.extend([msg(b"m"), main_raw(main)]);
        }
        35 => {
            let caller = [bc![PNIL, NTCTL, 26, POP], memory.clone(), bc![POP, P0, RET]].concat();
            let main = bc![PNIL, CALLEXTVIEW, 1, 0, 0, 0, 1, POP, END];
            bill.add(through(&main, CALLEXTVIEW));
            bill.add(&caller[..caller.len() - 3]);
            bill.1 -= 31;
            want.push(Bool(false));
            images[2] = image(&[], &[], vec![], vec![no_args(1, caller)]);
            actions.push(main_raw(main));
        }
        36 | 37 => {
            let visit = [
                bc![NTENV, 1, POP, ACTENV, 2, POP],
                memory.clone(),
                bc![POP, NTENV, 1, PBUF, 2, 0x24, 1, CAT, ACTVIEW, 3, POP],
            ]
            .concat();
            assert_eq!(fold(1025).encode(), [0x24, 1]);
            let lib = [visit.clone(), bc![P0, RET]].concat();
            let lock = if id == 36 {
                [visit, bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, POP, END]].concat()
            } else {
                bc![PNIL, CALLEXT, 0, 0, 0, 0, 1, POP, END]
            };
            let (s, w) = script(lock.clone(), &[l], 0xaa);
            images[0] = image(&[], &[], vec![], vec![no_args(1, lib.clone())]);
            if id == 36 {
                for first in [true, false] {
                    want.extend([
                        Value::Address(s),
                        Value::Address(m),
                        Bool(first),
                        Value::Address(s),
                        U64(5),
                    ]);
                }
                bill.add(&lib);
                bill.add(&lock);
                bill.1 -= 21;
                j = 423;
            } else {
                bill.add(through(&lock, CALLEXT));
            }
            funding.push((s, 9));
            actions.extend([w, send(s, b, 4)]);
        }
        38..=40 => {
            let permit = if id == 38 {
                [ctxt.clone(), balance.clone(), bc![END]].concat()
            } else {
                bc![END]
            };
            let payable = match id {
                38 => permit.clone(),
                39 => [memory.clone(), bc![RET]].concat(),
                _ => bc![ACTENV, 4, RET],
            };
            let f0 = [memory, bc![RET]].concat();
            let mut actions19 = Vec::new();
            put_literal(&mut actions19, &send(cc, kc, 4).encode()[2..]);
            actions19.extend(bc![ACTION, 19]);
            bill.0 += 160;
            bill.add(&permit);
            bill.add(&payable);
            bill.add(&actions19);
            if id == 38 {
                let post = [ctxt, balance, bc![END]].concat();
                bill.add(&post);
                bill.1 += 423;
                for who in [cc, kc, m] {
                    want.extend([Value::Address(who), Value::Address(m), U64(5), U64(5)]);
                }
                actions19.extend(post);
                actions.push(main_raw(actions19));
            } else {
                actions19.push(END as u8);
                j = 40;
                let retry = if id == 39 {
                    let code = [balance, bc![PNIL, CALLEXT, 3, 0, 0, 0, 1, AST, END]].concat();
                    bill.add(&code);
                    bill.add(&f0);
                    bill.0 += 48;
                    j += 40;
                    want.extend([Bool(true), U64(9), U64(1), Bool(true)]);
                    code
                } else {
                    actions.push(msg(b"m"));
                    want.push(U8(1));
                    bill.1 -= 1;
                    bc![END]
                };
                actions.push(s11(vec![main_raw(actions19), main_raw(retry)]));
            }
            images[1] = image(
                &[],
                &[],
                vec![hook(68, payable)],
                vec![user(1, true, false, true, f0)],
            );
            images[2] = image(&[], &[], vec![hook(58, permit)], vec![]);
            funding.extend([(cc, 9), (kc, 1)]);
        }
        41 => {
            let pay = [
                balance_checks(&[kc]),
                bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 1, POP, END],
            ]
            .concat();
            bill.0 += 80;
            bill.add(through(&pay, CALLEXTVIEW));
            want.push(U64(2));
            images[1] = image(&[], &[l], vec![hook(68, pay)], vec![]);
            funding.push((a, 7));
            actions.push(send(a, kc, 2));
        }
        42 => {
            let defer = bc![PNIL, NTCTL, 1, POP, END];
            let callback = [bc![NTENV, 1, POP], balance_checks(&[cc, kc, b]), bc![END]].concat();
            images[1] = image(
                &[],
                &[],
                vec![
                    hook(50, callback.clone()),
                    hook(58, bc![END]),
                    hook(68, defer.clone()),
                ],
                vec![],
            );
            images[2] = image(
                &[],
                &[],
                vec![hook(50, callback.clone()), hook(58, defer.clone())],
                vec![],
            );
            bill.0 += 401;
            bill.add(&defer);
            bill.add(&defer);
            bill.add(&callback);
            bill.add(&callback);
            want.extend([Value::Nil, Value::Nil]);
            for who in [kc, cc] {
                want.extend([Value::Address(who), U64(5), U64(3), U64(2)]);
            }
            funding.extend([(cc, 9), (kc, 1)]);
            actions.extend([send(cc, kc, 4), send(kc, b, 2)]);
            j = 846;
        }
        _ => unreachable!(),
    }
    let mut base = setup(f, &images);
    if !funding.is_empty() {
        base = issue(&base, a, &funding);
    }
    if matches!(id, 32 | 33 | 36) {
        bill.1 += load(&images[0]);
    }
    if id >= 38 {
        bill.1 += load(&images[1]);
    }
    if matches!(id, 32 | 34 | 35 | 38..=40 | 42) {
        bill.1 += load(&images[2]);
    }
    let tx = f.multi(541, 99, &[c, l, k], actions.clone(), id == 41);
    let out = run(
        f,
        &base,
        &[tx],
        "",
        &[Prediction::new(bill.price(0, j), stop)],
        true,
    );
    assert_eq!(query_results(&out.reports[0]), want);
    for (im, contract) in images.iter().zip([l, k, c]) {
        check_record(&out.snap, contract, im, &[], 0);
    }
    let atoms = |a| amount(&out.snap, a);
    match id {
        36 => assert_eq!((atoms(funding[0].0), atoms(b)), (5, 4)),
        37 => assert_eq!((atoms(funding[0].0), atoms(b)), (9, 0)),
        38 => assert_eq!((atoms(cc), atoms(kc)), (5, 5)),
        39 | 40 => assert_eq!((atoms(cc), atoms(kc)), (9, 1)),
        41 => assert_eq!((atoms(a), atoms(kc)), (7, 0)),
        42 => assert_eq!((atoms(cc), atoms(kc), atoms(b)), (5, 3, 2)),
        _ => (),
    }
    next_context(
        f,
        id,
        &out.snap,
        &images,
        actions,
        bill,
        funding.first().map(|r| r.0),
    );
}
#[test]
fn frame_queries() {
    let f = Fixture::new();
    for row in cases("ENV").iter().skip(31) {
        verify(row[0], "BLOCK", || context(&f, index(row[0]) + 1));
    }
    finish();
}
