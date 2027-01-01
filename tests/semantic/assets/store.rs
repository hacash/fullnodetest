//! Physical keys, status payload limits, context dispatch and rollback.
use super::{books::*, rent::*, *};
use field::BytesW2;
use hvm::state::ValueSto;
use vmwire::rt::{Bytecode::*, ContractAddrListW1, ContractAddress, ContractSto};
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
pub fn statuses(p: &Snap, v: ContractAddress, want: &[(Vec<u8>, Value)]) {
    let mut map = StatusMap::default();
    for (key, value) in want {
        map.set_or_remove(key.clone(), value.clone()).unwrap()
    }
    let actual = VMStateRead::wrap(&reader(p)).ctrtstatus(&v).unwrap();
    assert_eq!(actual.is_none(), want.is_empty());
    assert_eq!(
        actual
            .map(|s| s.to_status_map().unwrap())
            .unwrap_or_default(),
        map
    )
}
pub fn simple(p: &Snap, v: ContractAddress, want: &[(u8, u8)]) {
    statuses(
        p,
        v,
        &want
            .iter()
            .map(|&(k, x)| (vec![k], Value::U8(x)))
            .collect::<Vec<_>>(),
    )
}
pub fn send(a: Address, q: u64) -> Vec<u8> {
    [buf(&[a.encode(), zhu(q).encode()].concat()), bc![ACTION, 1]].concat()
}
pub fn script(body: Vec<u8>, lib: ContractAddress) -> (Address, Act) {
    let proof = vmwire::contract::P2SHScriptProve {
        argvkey: BytesW2::from(vec![1]).unwrap(),
        adrlibs: ContractAddrListW1::from(vec![lib]).unwrap(),
        codeconf: Default::default(),
        lockbox: BytesW2::from(body).unwrap(),
        merkels: Default::default(),
        marks: Default::default(),
    };
    let id = vmwire::rt::calc_scriptmh_from_lockbox(
        &proof.adrlibs,
        vmwire::rt::CodeConf::parse(0).unwrap(),
        &proof.lockbox,
        &proof.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    (id, Act::P2SHScriptProve(proof))
}
pub fn site_results(rep: &meter::Report, op: vmwire::rt::Bytecode) -> Vec<Value> {
    rep.frames
        .iter()
        .flat_map(|frame| {
            frame.sites.iter().filter_map(|s| {
                if frame.code[s.pc] == op as u8 {
                    s.resumed.as_ref().and_then(|v| v.last().cloned())
                } else {
                    None
                }
            })
        })
        .collect()
}
fn x() -> Vec<u8> {
    buf(b"ABCD")
}
fn y() -> Vec<u8> {
    buf(&[0x5a; 12])
}
fn new_x(key: Vec<u8>) -> Vec<u8> {
    [key, x(), bc![P1, SNEW]].concat()
}
fn create() -> Vec<u8> {
    new_x(bc![P1])
}
fn edit() -> Vec<u8> {
    [bc![P1], y(), bc![SEDIT]].concat()
}
fn set_z(pos: u8) -> Vec<u8> {
    [bc![PU8, pos], buf(&[0x5a; 127]), bc![SPUT]].concat()
}
fn custom(i: usize) -> Vec<u8> {
    let del = bc![P1, PNIL, SPUT];
    let key = buf(&[0x5a; 128]);
    let stat = bc![P1, SSTAT, POP];
    let read = bc![P1, SLOAD, POP];
    match i {
        1 => [
            buf(&[0, 1]),
            bc![
                PU8, 9, SPUT, P1, CU16, PU8, 7, SPUT, P1, CU128, PU8, 8, SPUT
            ],
            create(),
            bc![P1, SGET, POP],
            read,
        ]
        .concat(),
        2 => [del, set_z(2)].concat(),
        3 => [set_z(2), del].concat(),
        4 => [
            key.clone(),
            bc![PNBUF, SPUT],
            new_x(key.clone()),
            key.clone(),
            bc![SGET, POP],
            key,
            bc![SLOAD, POP],
        ]
        .concat(),
        5 => [bc![P1, P3, SPUT], new_x(buf(&[0x5a; 129]))].concat(),
        6 => (10..=12).flat_map(|s| new_x(buf(&vec![0x5a; s]))).collect(),
        9 | 10 => bc![P1, CODE_CALL, 0, 0, 0, 0, 1],
        11 => stat,
        14 => [stat.clone(), read, stat].concat(),
        15 => [stat, read].concat(),
        16 => [bc![P1], y(), bc![P2, SNEW], read].concat(),
        17 => [bc![P1, P2, SRECV], stat, bc![P1, P1, SRENT], read].concat(),
        18 => [bc![P1, P1, SRECV], stat].concat(),
        19 | 20 => [
            if i == 19 { bc![P1, SDEL] } else { read },
            bc![P1, SDEL, P1],
            y(),
            bc![P1, SNEW],
        ]
        .concat(),
        21 => [bc![P1, P1, SRENT], read].concat(),
        22 => [edit(), stat].concat(),
        23 => [bc![P1, PU8, 7, SEDIT], stat].concat(),
        24 => bc![P1, P1, SRENT],
        25 => [bc![P1, P1, SRENT], stat].concat(),
        26 => [bc![P1], x(), bc![PU16, 0x75, 0x30, SNEW]].concat(),
        27 => [
            bc![P1],
            x(),
            buf(&[2, 0, 1, 0, 1, 0, 2, b'x', b'y', 0, 3, 0, 0, 0, 1, b'!']),
            bc![SPATCH, POP],
            stat,
        ]
        .concat(),
        28 => [
            bc![P1],
            x(),
            buf(&[1, 0, 0, 0, 1, 0, 1, b'z']),
            bc![SPATCH, POP],
        ]
        .concat(),
        29 | 30 => bc![P1, P2, SPUT, P1, SDEL],
        31 => edit(),
        32 | 33 => [bc![P1], y(), bc![P1, SNEW]].concat(),
        _ => vec![],
    }
}
fn a_image(i: usize, p: ContractAddress, l: ContractAddress) -> ContractSto {
    let hooks = if (31..=33).contains(&i) {
        let deferred = if i == 31 {
            bc![P1, P1, SLOAD, SPUT, END]
        } else {
            bc![P1, SDEL, PTRUE, RET]
        };
        let paid = [
            create(),
            bc![PNIL, NTCTL, 1, POP],
            if i == 32 { bc![PTRUE, RET] } else { bc![END] },
        ]
        .concat();
        vec![(50, deferred), (65, paid)]
    } else {
        vec![]
    };
    let mut base = image(hooks);
    if i == 8 {
        base.inherit = ContractAddrListW1::from(vec![p, l]).unwrap();
        return base;
    }
    if matches!(i, 9 | 10) {
        base.library = ContractAddrListW1::from(vec![l]).unwrap()
    }
    let bytes = if matches!(i, 9 | 10) {
        custom(i)
    } else {
        wrap(custom(i))
    };
    methods(
        base,
        vec![
            ext(1, bytes),
            ext(2, wrap(create())),
            ext(3, wrap([create(), bc![P1, P1, SRECV]].concat())),
            ext(4, wrap([bc![P1], x(), bc![PU16, 11, 184, SNEW]].concat())),
            ext(5, wrap(bc![P1, PU16, 11, 184, SRENT])),
            ext(6, wrap(bc![P1, PU16, 11, 184, SRECV])),
            ext(7, wrap(set_z(1))),
            ext(8, wrap([buf(&[0x5a; 11]), bc![SDEL]].concat())),
            ext(9, wrap(bc![P1, P1, SRENT])),
            ext(10, wrap(edit())),
            ext(11, wrap(bc![P1, P1, SPUT])),
            ext(12, wrap(bc![P1, SGET, POP, P1, SLOAD, POP])),
            ext(13, wrap(bc![P1, SSTAT, POP])),
            ext(14, wrap(custom(2))),
            ext(15, wrap([buf(&[0x5a; 11]), bc![SLOAD, POP]].concat())),
            ext(16, wrap([buf(&[0x5a; 128]), bc![SGET, POP]].concat())),
        ],
    )
}
fn pair(l: u64, r: u64) -> Value {
    Value::pack_call_args(vec![Value::U64(l), Value::U64(r)]).unwrap()
}
pub fn record(h: u64, l: u64, r: u64, data: Value) -> Option<ValueSto> {
    Some(ValueSto::new(h, data, l, r).unwrap())
}
pub fn t() -> Option<ValueSto> {
    record(H, 2400, 2400, Value::Bytes(b"ABCD".to_vec()))
}
#[test]
fn stored_bytes() {
    let [m, w, coin, prior] = ["STORE M", "STORE W", "STORE miner", "prior M"].map(account);
    let c = Chain::new(addr(&coin));
    let earlier = Chain::new(addr(&prior));
    let [a, b, l, p] = [1, 2, 3, 4].map(|n| contract(&w, n));
    let (aa, mm) = (a.to_addr(), addr(&m));
    for r in cases("STORE").into_iter().take(33) {
        let i = serial(r[0]);
        verify(r[0], "BLOCK", || {
            let mut deploys = vec![];
            if i == 6 {
                deploys.push((
                    2,
                    methods(
                        image(vec![]),
                        vec![
                            ext(1, wrap(new_x(buf(&[0x5a; 11])))),
                            ext(15, wrap([buf(&[0x5a; 11]), bc![SLOAD, POP]].concat())),
                        ],
                    ),
                ))
            }
            if matches!(i, 8..=10 | 12 | 13) {
                let funcs = match i {
                    8 => vec![
                        ext(3, wrap(bc![P1, PU8, 7, SPUT])),
                        ext(4, wrap(bc![P1, PU8, 9, SPUT])),
                    ],
                    9 | 10 => vec![ext(
                        1,
                        wrap(if i == 9 {
                            bc![P1, SSTAT, POP]
                        } else {
                            bc![P1, SSTAT, POP, P1, SDEL]
                        }),
                    )],
                    12 => {
                        // A repeated proof must retain the same lockbox and
                        // address. Create only when SLOAD sees the opening Nil.
                        let create = create();
                        let code =
                            [bc![P1, SLOAD, TNIL, BRS, 2, JMPS, create.len()], create].concat();
                        vec![ext(1, wrap(code))]
                    }
                    _ => vec![ext(1, wrap(create()))],
                };
                deploys.push((3, methods(image(vec![]), funcs)));
                if i == 8 {
                    let mut parent = methods(
                        image(vec![]),
                        vec![ext(
                            1,
                            wrap(bc![
                                P1, CALL, 5, 0, 0, 0, 0, 3, POP, P1, CALLEXT, 0, 0, 0, 0, 4, POP
                            ]),
                        )],
                    );
                    parent.library = ContractAddrListW1::from(vec![l]).unwrap();
                    deploys.push((4, parent));
                }
            }
            if !matches!(i, 7 | 12 | 13) {
                deploys.push((1, a_image(i, p, l)))
            }
            let mut start = init(&earlier, H - 1, &[(&m, 100 * HAC), (&w, 1000 * HAC)]);
            let ds = deploys
                .iter()
                .map(|(id, o)| tx(3, &[&w], zhu(FEE), 99, *id as u64, vec![deployment(*id, o)]))
                .collect::<Vec<_>>();
            if !ds.is_empty() {
                start = decide(&earlier, &start, &ds, "ACCEPT", "")
            }
            let age = match i {
                9 | 10 => 10,
                14 | 24 => 99,
                15..=17 | 25 => 100,
                18 | 19 => 199,
                20 | 21 => 200,
                22 | 23 | 27..=30 => 1,
                _ => 0,
            };
            let full = matches!(i, 23..=25);
            let xv = Value::Bytes(b"ABCD".to_vec());
            let yv = Value::Bytes(vec![0x5a; 12]);
            let u = record(H, 72_000_000, 7_200_000, xv.clone());
            if age != 0 {
                let ops = if full {
                    vec![4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6]
                } else {
                    vec![3]
                };
                let prep = ops
                    .into_iter()
                    .enumerate()
                    .map(|(j, sel)| caller(&w, &[a], 99, j as u64 + 10, vec![call(sel)]))
                    .collect::<Vec<_>>();
                start = decide(&earlier, &start, &prep, "ACCEPT", "");
                slot(&start, aa, &[1], if full { u.clone() } else { t() })
            }
            if matches!(i, 2 | 3) {
                let pre = init(&earlier, H - 2, &[(&m, 100 * HAC), (&w, 1000 * HAC)]);
                let installed = decide(&earlier, &pre, &ds, "ACCEPT", "");
                start = decide(
                    &earlier,
                    &installed,
                    &[caller(&w, &[a], 99, 10, vec![call(7)])],
                    "ACCEPT",
                    "",
                )
            }
            let mut start = advance(&start, H + age);
            let (script, proof) = script(
                if i == 13 {
                    bc![P1, CALLEXT, 0, 0, 0, 0, 1, POP, END]
                } else {
                    bc![P1, CALL, 5, 0, 0, 0, 0, 1, POP, END]
                },
                l,
            );
            let mut txs = vec![];
            let mut libs = vec![a];
            let acts = match i {
                6 => {
                    libs.push(b);
                    vec![maincall(
                        [extcall(1, 1), extcall(2, 1), extcall(1, 8), bc![END]].concat(),
                    )]
                }
                7 => vec![maincall([create(), bc![P1, P1, SPUT, END]].concat())],
                9 | 10 => vec![maincall(bc![P1, CALLEXTVIEW, 1, 0, 0, 0, 1, POP, END])],
                11 => vec![select(
                    1,
                    1,
                    vec![
                        maincall(bc![P1, CALL, 20, 1, 0, 0, 0, 1, POP, END]),
                        call(2),
                    ],
                )],
                12 | 13 => {
                    start = fund(&start, script, 2 * HAC);
                    vec![
                        proof.clone(),
                        Act::TransferHacFrom(protocol::transfer::TransferHacFrom::new(
                            script.into(),
                            zhu(HAC),
                        )),
                    ]
                }
                15 => vec![select(1, 1, vec![call(1), call(9)])],
                28 => {
                    txs.push(caller(&m, &libs, 99, 41, vec![call(10)]));
                    vec![call(1)]
                }
                29 | 30 => vec![
                    call(11),
                    select(
                        1,
                        1,
                        vec![
                            maincall(
                                [
                                    extcall(1, 1),
                                    if i == 29 {
                                        bc![PTRUE, RET]
                                    } else {
                                        bc![P1, RET]
                                    },
                                ]
                                .concat(),
                            ),
                            call(12),
                        ],
                    ),
                ],
                31 => vec![maincall([send(aa, HAC), extcall(1, 1), bc![END]].concat())],
                32 | 33 => vec![select(
                    1,
                    1,
                    vec![maincall([send(aa, HAC), bc![END]].concat()), call(1)],
                )],
                _ => vec![call(1)],
            };
            txs.push(if matches!(i, 7 | 12 | 13) {
                tx(3, &[&m], zhu(FEE), 99, 43, acts)
            } else {
                caller(&m, &libs, 99, 43, acts)
            });
            let why = match i {
                3 => "557|valsize",
                5 => "552|keyinvalid",
                7 => "551|storageerror|contract",
                10 | 11 => "disabled",
                13 => "callotherinp2sh|p2sh",
                15 => fault("559"),
                16 => fault("560"),
                21 => fault("553"),
                24 => "556|period",
                26 => "gas",
                28 => "562|patchexpected",
                30 => "return|nonzero|exit",
                33 => "deferred|revert",
                _ => "",
            };
            let (out, rc) = verdict_with_receipts(&c, &start, &txs, r[8], why);
            let rep = measured(&c, &start, &txs, txs.len() - 1);
            assert_eq!(rep.error.is_none(), r[8] == "ACCEPT");
            let mut exp = if full {
                u
            } else if age != 0 {
                t()
            } else {
                None
            };
            let mut table = vec![];
            let mut gs = 0;
            if r[8] == "ACCEPT" {
                assert_eq!(rep.cost[2], counts(r[12])[0] as i64);
                let rebate = match i {
                    6 => 1048,
                    19 => 1024,
                    23 => 89999,
                    _ => 0,
                };
                assert_eq!(rep.rebate, rebate);
                gs = (rep.used() - rebate).max(0) as u64;
                exp = match i {
                    1 => record(H, 2400, 0, xv.clone()),
                    9 => record(H + 10, 2160, 2400, xv.clone()),
                    14 => record(H + 99, 24, 2400, xv.clone()),
                    17 => record(H + 100, 2400, 7200, xv.clone()),
                    18 => record(H + 199, 0, 2424, xv.clone()),
                    19 | 20 => record(H + age, 3200, 0, yv.clone()),
                    22 => record(H + 1, 2376, 2400, yv.clone()),
                    23 => record(H + 1, 63000000, 6300000, Value::U8(7)),
                    25 => record(H + 100, 72000000, 7200000, xv.clone()),
                    27 => record(H + 1, 2376, 2400, Value::Bytes(b"AxyC!D".to_vec())),
                    29 => record(H + 1, 2376, 2400, xv.clone()),
                    31 => record(H, 2400, 0, yv.clone()),
                    32 => record(H, 3200, 0, yv.clone()),
                    _ => None,
                };
                let stat = match i {
                    9 => vec![pair(90, 100)],
                    14 => vec![pair(1, 100); 2],
                    17 => vec![pair(0, 300)],
                    18 => vec![pair(0, 101)],
                    22 => vec![pair(75, 75)],
                    23 | 25 => vec![pair(3000000, 300000)],
                    27 => vec![pair(92, 93)],
                    _ => vec![],
                };
                assert_eq!(site_results(&rep, SSTAT), stat);
                table = match i {
                    1 => vec![(vec![0, 1], Value::U8(9)), (vec![1], Value::U8(8))],
                    2 => vec![(vec![2], Value::Bytes(vec![0x5a; 127]))],
                    4 => vec![(vec![0x5a; 128], Value::Bytes(vec![]))],
                    8 => vec![(vec![1], Value::U8(7))],
                    29 => vec![(vec![1], Value::U8(1))],
                    31 => vec![(vec![1], yv.clone())],
                    _ => vec![],
                };
                if i == 27 {
                    assert_eq!(
                        site_results(&rep, SPATCH),
                        vec![Value::Bytes(
                            hex::decode(
                                "1232ac5838b3a3d1ea9b9fbc63e4fa6bae7a7b58426d4547d2c3446c3cb5741d"
                            )
                            .unwrap()
                        )]
                    );
                    assert_eq!(
                        rep.cost[1],
                        26 + 2 + 32 + deploys[0].1.size().div_ceil(64) as i64
                    );
                }
                if matches!(i, 1 | 4 | 14 | 17 | 29) {
                    assert_eq!(site_results(&rep, SLOAD), vec![xv.clone()])
                }
                if i == 20 {
                    assert_eq!(site_results(&rep, SLOAD), vec![Value::Nil])
                }
                if i == 14 {
                    assert!(load(&out, a, 1, H + 100).is_err());
                    assert_eq!(projected(&out, a, 1, H + 100).unwrap().data, xv)
                }
            } else if i == 3 {
                table.push((vec![1], Value::Bytes(vec![0x5a; 127])))
            }
            paid(&c, &start, &out, &rc, gs);
            let income = if i == 12 { HAC } else { 0 };
            let debit = if i == 31 { HAC } else { 0 };
            assert_eq!(
                zbal(&out, mm),
                100 * HAC + income - debit - gs * PRICE - rc.len() as u64 * FEE
            );
            assert_eq!(zbal(&out, aa), debit);
            statuses(&out, a, &table);
            slot(&out, aa, &[1], exp);
            // Each read-only experiment has its own strict signed block.
            // Check the host return as well as publication of its rent effects.
            let read_at = |h, who, selector, op, expected: Value| {
                let s = advance(&out, h);
                let candidate = [caller(&m, &[who], 99, 82, vec![call(selector)])];
                let next = decide(&c, &s, &candidate, "ACCEPT", "");
                let trace = measured(&c, &s, &candidate, 0);
                assert_eq!(site_results(&trace, op), vec![expected]);
                next
            };
            let stat = |h, expected| read_at(h, a, 13, SSTAT, expected);
            let retry = |ops: Vec<u8>| {
                let attempts = ops
                    .iter()
                    .enumerate()
                    .map(|(j, &sel)| caller(&m, &[a], 99, 66 + j as u64, vec![call(sel)]))
                    .collect::<Vec<_>>();
                decide(&c, &out, &attempts, "ACCEPT", "")
            };
            match i {
                1 => {
                    let tip = read_at(H + 100, a, 12, SLOAD, Value::Nil);
                    statuses(&tip, a, &table);
                }
                2 | 5 | 11 => {
                    read_at(H + u64::from(i == 2), a, 12, SGET, Value::Nil);
                }
                3 => statuses(
                    &retry(vec![14]),
                    a,
                    &[(vec![2], Value::Bytes(vec![0x5a; 127]))],
                ),
                4 => {
                    read_at(H + 1, a, 16, SGET, Value::Bytes(vec![]));
                }
                6 => {
                    read_at(H + 1, a, 15, SLOAD, Value::Nil);
                    read_at(H + 1, b, 15, SLOAD, xv.clone());
                }
                7 => {
                    let next = decide(
                        &c,
                        &out,
                        &[tx(
                            3,
                            &[&m],
                            zhu(FEE),
                            99,
                            82,
                            vec![maincall([create(), bc![END]].concat())],
                        )],
                        "ACCEPT",
                        "",
                    );
                    slot(&next, mm, &[1], record(H, 2400, 0, xv.clone()));
                }
                8 => {
                    let next = decide(&c, &out, &[], "ACCEPT", "");
                    simple(&next, a, &[(1, 7)]);
                    simple(&next, l, &[(1, 9)]);
                }
                9 => {
                    stat(H + 11, pair(89, 100));
                }
                10 => {
                    stat(H + 10, pair(90, 100));
                }
                12 => {
                    let candidate = [tx(
                        3,
                        &[&m],
                        zhu(FEE),
                        99,
                        82,
                        vec![
                            proof,
                            Act::TransferHacFrom(protocol::transfer::TransferHacFrom::new(
                                script.into(),
                                zhu(HAC),
                            )),
                        ],
                    )];
                    let next = decide(&c, &out, &candidate, "ACCEPT", "");
                    let trace = measured(&c, &out, &candidate, 0);
                    assert_eq!(site_results(&trace, SLOAD), vec![xv.clone()]);
                    assert_eq!(zbal(&next, script), 0);
                }
                14 => {
                    stat(H + 100, pair(0, 100));
                }
                15 | 16 => {
                    let candidate = [caller(
                        &m,
                        &[a],
                        99,
                        82,
                        vec![maincall([extcall(1, 9), extcall(1, 12), bc![END]].concat())],
                    )];
                    decide(&c, &out, &candidate, "ACCEPT", "");
                    assert_eq!(
                        site_results(&measured(&c, &out, &candidate, 0), SLOAD),
                        vec![xv.clone()]
                    );
                }
                17 => {
                    stat(H + 200, pair(0, 300));
                }
                18 => {
                    stat(H + 299, pair(0, 1));
                    stat(H + 300, Value::Nil);
                }
                19 => {
                    stat(H + 299, Value::Nil);
                }
                20 => {
                    stat(H + 299, pair(1, 0));
                }
                21 => {
                    stat(H + 200, Value::Nil);
                }
                22 => {
                    stat(H + 75, pair(1, 75));
                    let charged = stat(H + 76, pair(0, 75));
                    assert_eq!(
                        projected(&charged, a, 1, H + 76)
                            .unwrap()
                            .recover_credit
                            .uint(),
                        2376
                    );
                    stat(H + 151, Value::Nil);
                }
                23 => {
                    stat(H + 2, pair(2999999, 300000));
                }
                24 => {
                    let next = decide(&c, &advance(&out, H + 100), &txs, "ACCEPT", "");
                    assert_eq!(
                        projected(&next, a, 1, H + 100).unwrap().live_credit.uint(),
                        72000000
                    );
                }
                25 => {
                    decide(
                        &c,
                        &out,
                        &[caller(&m, &[a], 99, 82, vec![call(9)])],
                        "REJECT",
                        "556|period",
                    );
                }
                26 => {
                    let tip = retry(vec![4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6]);
                    slot(&tip, aa, &[1], record(H, 72000000, 7200000, xv.clone()));
                }
                27 => {
                    stat(H + 2, pair(91, 93));
                    read_at(H + 2, a, 12, SLOAD, Value::Bytes(b"AxyC!D".to_vec()));
                    assert_eq!(
                        projected(&out, a, 1, H + 2)
                            .unwrap()
                            .live_credit
                            .uint()
                            .div_ceil(26),
                        91
                    );
                }
                28 => {
                    let tip = decide(&c, &out, &txs[..1], "ACCEPT", "");
                    slot(&tip, aa, &[1], record(H + 1, 2376, 2400, yv.clone()));
                }
                29 => {
                    stat(H + 2, pair(98, 100));
                }
                30 => {
                    read_at(H + 1, a, 12, SLOAD, xv.clone());
                }
                31 => {
                    let tip = read_at(H + 75, a, 12, SLOAD, Value::Nil);
                    statuses(&tip, a, &table);
                }
                32 => {
                    stat(H + 1, pair(99, 0));
                }
                33 => {
                    let tip = retry(vec![2]);
                    slot(&tip, aa, &[1], record(H, 2400, 0, xv.clone()));
                }
                _ => {}
            }
            match i {
                4 => slot(&out, aa, &[0x5a; 128], record(H, 2400, 0, xv)),
                6 => {
                    for len in 10..=12 {
                        slot(
                            &out,
                            aa,
                            &vec![0x5a; len],
                            if len == 11 {
                                None
                            } else {
                                record(H, 2400, 0, xv.clone())
                            },
                        )
                    }
                    slot(&out, b.to_addr(), &[0x5a; 11], record(H, 2400, 0, xv))
                }
                7 => slot(&out, mm, &[1], None),
                8 => {
                    simple(&out, l, &[(1, 9)]);
                    simple(&out, p, &[])
                }
                9 | 10 => slot(&out, l.to_addr(), &[1], None),
                12 | 13 => {
                    assert_eq!(zbal(&out, script), 2 * HAC - income);
                    slot(
                        &out,
                        script,
                        &[1],
                        if i == 12 {
                            record(H, 2400, 0, xv)
                        } else {
                            None
                        },
                    );
                    slot(&out, l.to_addr(), &[1], None);
                }
                _ => (),
            }
        });
    }
    finish()
}
