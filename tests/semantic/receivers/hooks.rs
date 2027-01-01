//! HOOK. Typed transfer vectors and order under the actual Mainnet dispatcher.
use super::*;
use base::corestate::{
    balance_key, diamond_key, diamond_name_key, diamond_owned_key, diamond_smelt_key,
};
use field::{
    AssetAmt, AssetSmelt, Balance, DiamondName, DiamondNameListMax200, DiamondNumber,
    DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt, DiamondSto, Fold64, SatoshiAuto,
};
use protocol::mainnet::asset::AssetCreate;
use vmwire::rt::{Bytecode::*, MerkelStuffs, PosiHash, p2sh::p2sh_leaf_hash};
const K: u8 = b'k';
#[path = "hook_probes.rs"]
mod probes;
fn quantity(s: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(s))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
fn fold(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
fn asset(from: Address, to: Address) -> Act {
    Act::TransferAssetFromTo(TransferAssetFromTo::new(
        from.into(),
        to.into(),
        AssetAmt {
            serial: fold(1025),
            amount: fold(3),
        },
    ))
}
fn issue(w: &World, owner: Address, serial: u64, amount: u64) -> Tx {
    let metadata = AssetSmelt {
        serial: fold(serial),
        issuer: owner,
        supply: fold(amount),
        decimal: 0u8.into(),
        ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
        name: BytesW1::from(b"Token".to_vec()).unwrap(),
    };
    signed(
        2,
        &[&w.n],
        &[],
        zhu(FEE),
        0,
        NOW - 1800 + serial,
        vec![Act::AssetCreate(AssetCreate {
            metadata,
            protocol_cost: zhu(8 * HAC),
        })],
    )
}
fn asset_balance(p: &Snap, a: Address, serial: u64) -> u64 {
    quantity(p, a)
        .assets
        .as_list()
        .iter()
        .find(|v| v.serial.uint() == serial)
        .map_or(0, |v| v.amount.uint())
}
fn names(n: usize) -> Vec<DiamondName> {
    let digits = b"WTYUIAHXVMEKBSZN";
    let mut list = (0..n)
        .map(|i| DiamondName::from([b'W', b'T', b'Y', b'U', digits[i / 16], digits[i % 16]]))
        .collect::<Vec<_>>();
    list.sort_by_key(|name| name.encode());
    list
}
fn diamonds(head: &Snap, from: Address, list: &[DiamondName]) -> Snap {
    let mut fork = head.fork();
    let mut balance = quantity(head, from);
    balance.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(list.len() as u32));
    fork.set(&balance_key(&from), balance.encode());
    let mut owned = DiamondOwnedForm::default();
    for (i, name) in list.iter().enumerate() {
        let number = DiamondNumber::from(i as u32 + 1);
        let info = DiamondSto {
            status: 1.into(),
            address: from,
            ..Default::default()
        };
        let smelt = DiamondSmelt {
            diamond: *name,
            number,
            born_height: (5 * (i as u64 + 1)).into(),
            miner_address: from,
            ..Default::default()
        };
        fork.set(&diamond_key(name), info.encode());
        fork.set(&diamond_smelt_key(name), smelt.encode());
        fork.set(&diamond_name_key(number), name.encode());
        owned.push_one(name).unwrap();
    }
    fork.set(&diamond_owned_key(&from), owned.encode());
    fork.freeze().unwrap().0
}
fn sibling(left: bool, other: bool) -> (Address, Act) {
    let a = bc![P0, POP, END];
    let b = bc![P1, POP, END];
    let (leaf, other) = if other { (b, a) } else { (a, b) };
    let (_, Act::P2SHScriptProve(mut req)) = proof(&leaf, 0xaa) else {
        unreachable!()
    };
    let conf = CodeConf::parse(0).unwrap();
    let hash = p2sh_leaf_hash(&req.adrlibs, conf, &other);
    req.merkels = MerkelStuffs::from(vec![PosiHash {
        posi: u8::from(!left).into(),
        hash,
    }])
    .unwrap();
    let address = vmwire::rt::calc_scriptmh_from_lockbox(
        &req.adrlibs,
        conf,
        &leaf,
        &req.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    (address, Act::P2SHScriptProve(req))
}
fn token(v: &Value) -> Vec<u8> {
    match v {
        Value::Address(a) => address_literal(*a),
        Value::U16(n) => bc![PU16, *n >> 8, *n as u8],
        Value::U32(n) => [literal(&n.to_be_bytes()), bc![CU32]].concat(),
        Value::U64(n) => u64_literal(*n),
        Value::Bytes(b) => literal(b),
        _ => unreachable!(),
    }
}
fn checks(args: &[Value]) -> Vec<u8> {
    let mut b = vec![];
    for (i, v) in args.iter().enumerate() {
        b.extend(item(i as u8));
        match v {
            Value::Nil => b.extend(bc![TNIL, AST]),
            Value::Bytes(bytes) if bytes.len() > 255 => {
                let [high, low] = (bytes.len() as u16).to_be_bytes();
                b.extend(bc![SIZE, PU16, high, low, EQ, AST]);
            }
            _ => {
                b.extend(token(v));
                b.extend(bc![EQ, AST]);
            }
        }
    }
    b
}
fn typed(w: &World, i: u64) {
    let (a, b) = (w.v, w.a(2));
    let r = proof(&bc![P3, POP, END], 0xab).0;
    let list = names(match i {
        6 => 1,
        21 => 200,
        _ => 2,
    });
    let mut wire = list.clone();
    if i == 5 || i == 15 {
        wire.reverse();
    }
    let qty = if i == 4 { 65_537 } else { 3 };
    let tail = match i {
        4 | 14 => vec![Value::U64(qty)],
        5 | 6 | 15 | 21 => vec![
            Value::U32(wire.len() as u32),
            Value::Bytes(wire.iter().flat_map(|d| d.encode()).collect()),
        ],
        7 | 16 => vec![Value::U64(1025), Value::U64(3)],
        _ => vec![Value::Bytes(zhu(3 * HAC).encode())],
    };
    let to = match i {
        16 => r,
        21 => w.p,
        _ => b,
    };
    let kind = match i {
        4 | 14 => 12,
        5 | 15 => 6,
        6 => 5,
        7 | 16 => 19,
        21 => 8,
        _ => 14,
    };
    let script = matches!(i, 14..=16 | 21);
    let mut lock_args = vec![
        Value::Bytes(vec![0xaa; if i == 21 { 1280 } else { 1 }]),
        Value::U16(kind),
        Value::Address(to),
    ];
    lock_args.extend(tail.clone());
    if tail.len() == 1 {
        lock_args.push(Value::Nil);
    }
    let (s, mut wproof) = if script {
        proof(&[checks(&lock_args), bc![END]].concat(), 0xaa)
    } else {
        proof(&bc![END], 0xaa)
    };
    if i == 21
        && let Act::P2SHScriptProve(req) = &mut wproof
    {
        req.argvkey = BytesW2::from(vec![0xaa; 1280]).unwrap();
    }
    let from = if script {
        s
    } else if i == 6 {
        w.p
    } else {
        a
    };
    let mut sender = vec![Value::Address(to)];
    sender.extend(tail.clone());
    let mut receiver = vec![Value::Address(from)];
    receiver.extend(tail);
    let mut permit = checks(&sender);
    let mut payable = checks(&receiver);
    if i == 3 {
        for site in [&mut permit, &mut payable] {
            site.extend(main_is(w.p));
            site.extend(bc![AST]);
            for (who, n) in [(a, 6), (b, 3)] {
                site.extend(q(who));
                site.extend(u64_literal(n * HAC));
                site.extend(bc![EQ, AST]);
            }
        }
        permit.extend(write(K, 1));
    }
    permit.extend(bc![END]);
    payable.extend(bc![END]);
    let offset = match kind {
        12 => 1,
        5 | 6 | 8 => 2,
        19 => 3,
        _ => 0,
    };
    let imgs = if i == 21 {
        vec![]
    } else {
        vec![
            image(vec![(55 + offset, permit), (65, bc![END])]),
            image(vec![(55 + offset, bc![END]), (65 + offset, payable)]),
        ]
    };
    let mut extra = vec![];
    if kind == 19 {
        extra.push(issue(w, from, 1025, 9));
        if i == 7 {
            extra.push(issue(w, from, 1026, 4));
        }
    }
    if i == 3 {
        extra.push(w.setup_tx(0, vec![pay(a, 9 * HAC)]));
    }
    let mut parent = fund(
        &if imgs.is_empty() {
            w.chain.parent(H)
        } else {
            w.setup(&imgs, &extra)
        },
        w.p,
        100 * HAC,
    );
    let mut actions = vec![];
    if script {
        actions.push(wproof);
    }
    let transfer = match kind {
        12 => {
            let mut bal = quantity(&parent, from);
            bal.satoshi =
                SatoshiAuto::from_satoshi(&(if i == 4 { 70_000u64 } else { 9 }).into()).unwrap();
            parent = set(&parent, &balance_key(&from), bal.encode());
            Act::TransferSatFromTo(TransferSatFromTo::new(from.into(), to.into(), qty.into()))
        }
        5 | 6 | 8 => {
            parent = diamonds(&parent, from, &list);
            let all = DiamondNameListMax200::from(wire).unwrap();
            match kind {
                5 => Act::TransferHacdSingleTo(TransferHacdSingleTo::new(list[0], to.into())),
                6 => Act::TransferHacdFromTo(TransferHacdFromTo::new(from.into(), to.into(), all)),
                _ => Act::TransferHacdFrom(TransferHacdFrom::new(from.into(), all)),
            }
        }
        19 => asset(from, to),
        _ => Act::TransferHacFromTo(TransferHacFromTo::new(
            AddrOrPtr::from_ptr(1),
            AddrOrPtr::from_ptr(2),
            zhu(3 * HAC),
        )),
    };
    actions.push(transfer);
    let table = if i == 3 { vec![w.p, a, b] } else { vec![] };
    let tx = signed(3, &[&w.sponsor], &table, zhu(FEE), 99, NOW - 30, actions);
    let (head, reps) = w.run(&parent, &[tx], &[Bill::subtotal("-", 0)]);
    let actual = reps[0]
        .frames
        .iter()
        .map(|f| match f.initial.as_slice() {
            [Value::Tuple(t)] => t.to_vec(),
            v => panic!("typed hooks {v:?}"),
        })
        .collect::<Vec<_>>();
    let mut expected = vec![];
    if script {
        expected.push(lock_args);
    } else if from != w.p {
        expected.push(sender);
    }
    if to == b {
        expected.push(receiver);
    }
    assert_eq!(actual, expected);
    probes::typed(w, &head, i, to, qty, &list);
    match kind {
        12 => {
            assert_eq!(
                quantity(&head, from).satoshi.uint(),
                if i == 4 { 4463 } else { 6 }
            );
            assert_eq!(quantity(&head, to).satoshi.uint(), qty);
        }
        5 | 6 | 8 => {
            assert_eq!(quantity(&head, from).diamond.uint(), 0);
            assert_eq!(quantity(&head, to).diamond.uint(), list.len() as u64);
            for name in list {
                assert_eq!(
                    CoreStateRead::wrap(&reader(&head))
                        .diamond(&name)
                        .unwrap()
                        .unwrap()
                        .address,
                    to
                );
            }
        }
        19 => {
            assert_eq!(asset_balance(&head, from, 1025), 6);
            assert_eq!(asset_balance(&head, to, 1025), 3);
            if i == 7 {
                assert_eq!(asset_balance(&head, a, 1026), 4);
            }
            assert_eq!(reps[0].cost[3], 423);
        }
        _ => {
            assert_eq!(zbal(&head, a), 6 * HAC);
            assert_eq!(zbal(&head, b), 3 * HAC);
            w.status(&head, &[(K, Value::U8(1))]);
        }
    }
}
#[test]
fn hook_typed_arguments() {
    let w = World::new("typed");
    for r in cases("HOOK") {
        let i = at(r[0], "HOOK-");
        if matches!(i,3..=7|14..=16|21) {
            verify(r[0], "BLOCK", || typed(&w, i));
        }
    }
    finish();
}

fn regular(w: &World, r: &Row, i: u64) {
    let (a, u) = (w.v, addr(&w.i));
    let b = w.a(if matches!(i, 46 | 47) { 3 } else { 2 });
    let mut permit = bc![END];
    let mut recv = bc![END];
    let mut lock = bc![END];
    let mut hook_a = vec![];
    let mut hook_b = vec![];
    let mut libs = vec![];
    let mut functions_a = vec![];
    let nil = bc![PNIL, NTCTL, 1, POP];
    let mut sender_receive = bc![END];
    match i {
        8 => functions_a.push(user(55, vec![], None, bc![END])),
        9 => hook_a.push((58, bc![PU8, K, P1, SPUT, END])),
        13 => {
            lock = [
                require_item(0, literal(&[0xaa])),
                require_item(2, address_literal(w.p)),
                item(1),
                bc![DUP, PU16, 0, 13, EQ, SWAP, PU16, 0, 14, EQ, OR, AST, END],
            ]
            .concat()
        }
        24 => lock = [item(0), bc![PBUF, 1, 0xaa, NEQ, RET]].concat(),
        25 => {
            permit = bc![PFALSE, RET];
            sender_receive = bc![PBUF, 0, RET];
            recv = bc![P0, CU128, RET];
            hook_b.push((55, [address_literal(Address::default()), bc![RET]].concat()));
        }
        26 => permit = bc![PU8, K, P1, SPUT, PTRUE, RET],
        27 => {
            hook_a.push((58, bc![PU8, K, P1, SPUT, P1, P2, LOG1, END]));
            hook_b.push((68, bc![PU8, K, P2, SPUT, PTRUE, RET]));
        }
        28 => {
            hook_a.push((58, bc![END]));
            hook_b.push((68, bc![P1, RET]));
        }
        29 => lock = bc![P0, PFALSE, P2, PACKTUPLE, RET],
        30 => recv = bc![PTRUE, RET],
        31 => {
            recv = [
                bc![PU8, K, SGET, TNIL, AST],
                digit(1),
                bc![DUP, PU8, K, SWAP, SPUT, P3, EQ, RET],
            ]
            .concat()
        }
        32 => {
            permit = bc![PU8, K, P1, SPUT, END];
            recv = bc![PTRUE, RET];
        }
        33 => {
            recv = bc![PU8, K, P1, SPUT, END];
            hook_b.push((55, bc![PU8, K, SGET, P1, EQ, AST, END]));
        }
        34 => {
            recv = [send(b, u, HAC), bc![END]].concat();
            hook_b.push((55, bc![END]));
        }
        35 => lock = [inline(u, HAC), bc![END]].concat(),
        36 => functions_a.push(user(
            1,
            vec![],
            None,
            [inline(b, 3 * HAC), bc![END]].concat(),
        )),
        37 => recv = [send(a, u, HAC), bc![END]].concat(),
        38 => {
            recv = [
                require_item(0, address_literal(u)),
                main_is(w.p),
                bc![AST],
                sign_check(u),
                bc![AST, END],
            ]
            .concat()
        }
        40 => {
            lock = [
                literal(&[vec![2], w.p.encode(), u.encode()].concat()),
                bc![ACTVIEW, 10, P2, NEQ, RET],
            ]
            .concat()
        }
        41..=43 => {
            libs.push(w.c(1));
            let mut f = user(
                1,
                vec![],
                Some(ValueTy::U8),
                if i == 41 {
                    bc![PU8, K, SGET, RET]
                } else {
                    bc![PU8, K, PU8, 7, SPUT, PU8, 7, RET]
                },
            );
            if i == 41 {
                f.fncnf = [0].into();
                hook_a.push((0, bc![PU8, K, PU8, 7, SPUT, END]));
            }
            functions_a.push(f);
            lock = bc![
                PNIL,
                CALL,
                match i {
                    41 => 12,
                    42 => 4,
                    _ => 5,
                },
                0,
                0,
                0,
                0,
                1,
                PU8,
                7,
                EQ,
                AST,
                END
            ];
        }
        44 | 47 => functions_a.push(user(
            1,
            vec![],
            None,
            if i == 47 {
                bc![PU8, K, PU8, 7, SPUT, END]
            } else {
                bc![PU8, K, SGET, POP, END]
            },
        )),
        45 => {
            sender_receive = bc![PTRUE, RET];
            recv = bc![PU8, K, P1, SPUT, END];
        }
        46 => sender_receive = bc![PTRUE, RET],
        48 | 49 => {
            let code = [
                bc![PBUF, 1, b'q', NTCTL, 21, DUP, NTCTL, 23, POP],
                packed_put(b'x', 3, 48),
                bc![RET],
            ]
            .concat();
            functions_a.push(user(1, vec![], Some(ValueTy::Handle), code));
            if i == 48 {
                permit = bc![PU8, b'x', NTCTL, 55, P3, EQ, AST, END];
            }
            recv = bc![PNIL, NTCTL, 26, AST];
            if i == 49 {
                recv.extend(bc![PU8, b'x', NTCTL, 38, POP]);
            }
            recv.extend(bc![END]);
        }
        50 => {
            permit = [nil.clone(), bc![END]].concat();
            recv = permit.clone();
            let d = bc![NTENV, 1, P1, LOG1, PU8, K, P1, SPUT, END];
            hook_a.push((50, d.clone()));
            hook_b.push((50, d));
        }
        51 => {
            recv = [nil.clone(), digit(1), bc![P3, EQ, RET]].concat();
            hook_b.push((50, bc![PU8, K, P1, SPUT, END]));
        }
        52 => {
            recv = [nil, bc![END]].concat();
            hook_b.push((50, bc![PTRUE, RET]));
        }
        _ => (),
    }
    // These rows include a later spend by B. Bind a passive Permit for it.
    if matches!(i, 38 | 51) {
        hook_b.push((55, bc![END]));
    }
    if i != 8 {
        hook_a.push((55, permit));
    }
    hook_a.push((65, sender_receive));
    if !matches!(i, 11 | 26 | 46 | 47) {
        hook_b.push((65, recv));
    }
    let mut imgs = vec![functions(image(hook_a), functions_a)];
    let mut receiver = image(hook_b);
    if i == 44 {
        receiver = functions(
            image(vec![(65, bc![PNIL, CALLSELF, 0, 0, 0, 2, POP, END])]),
            vec![user(
                2,
                vec![],
                None,
                bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 1, POP, END],
            )],
        );
        receiver.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    }
    if (45..=47).contains(&i) {
        let inherit = match i {
            45 => vec![w.c(1)],
            46 => {
                imgs.push(image(vec![(65, bc![END])]));
                note(
                    "HOOK-046 revised control uses P alone, then Q alone. Duplicate PayableHAC providers cannot be deployed.",
                );
                vec![w.c(1)]
            }
            _ => {
                imgs[0] = functions(image(vec![]), imgs[0].userfuncs.as_list().clone());
                let mut p = image(vec![(65, bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, POP, END])]);
                p.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
                imgs.push(p);
                vec![w.c(2), w.c(1)]
            }
        };
        receiver.inherit = ContractAddrListW1::from(inherit).unwrap();
    }
    if i != 10 {
        imgs.push(receiver);
    }
    let (mut s, mut proof) = proof_with(&lock, &libs, if i == 24 { 0xbb } else { 0xaa });
    if i == 22
        && let Act::P2SHScriptProve(req) = &mut proof
    {
        req.argvkey = BytesW2::from(vec![0xaa; 1281]).unwrap();
    }
    if i == 20 {
        s = sibling(false, false).0;
        let (reversed, p) = sibling(true, false);
        assert_ne!(reversed, s);
        proof = p;
    }
    let funding = match i {
        8 | 12 | 25 | 26 | 32 | 33 | 37 | 48..=50 => vec![w.setup_tx(0, vec![pay(a, 9 * HAC)])],
        9 | 27 | 28 => vec![issue(w, a, 1025, 9)],
        10 | 11 | 13 | 17 | 18 | 20 | 23 | 24 | 29 | 31 | 35 | 40..=43 => {
            vec![w.setup_tx(0, vec![pay(s, if i == 11 { 2 * HAC } else { 9 * HAC })])]
        }
        38 | 39 => vec![w.setup_tx(0, vec![pay(u, 9 * HAC)])],
        _ => vec![],
    };
    let start = fund(&w.setup(&imgs, &funding), w.p, 100 * HAC);
    let q = |x, y| transfer(x, y, 3 * HAC);
    let f = || pay(w.o, HAC);
    let sel = |action| one(vec![action, f()]);
    let main = |code: Vec<u8>| maincall([code, bc![END]].concat());
    let second_proof = proof.clone();
    let mut table = vec![];
    let mut signs = vec![&w.sponsor];
    let stop = match i {
        2 => "tx.low",
        8 | 9 => "CallNotExist",
        10 => "NotFindContract",
        12 => "self",
        17 | 18 | 20 => "W.lookup",
        19 => "W.duplicate",
        22 => "W.long",
        23 => "precheck",
        28 => "PayableAsset.1",
        29 => "CastBeFnRetvFail",
        30 => "Payable.1",
        34..=37 => "ActDisabled",
        39 => "payer missing",
        42 => "CallOtherInP2sh",
        43 => "StorageError",
        44 => "CallInAbst",
        49 => "IntentNotOwner",
        52 => "D.true",
        _ => "-",
    };
    assert_eq!(r[8] == "ACCEPT", stop == "-");
    let acts = match i {
        1 => vec![pay(s, 3 * HAC)],
        2 | 44 | 45 | 47 => vec![pay(b, 3 * HAC)],
        8 | 26 => vec![sel(q(a, b))],
        9 | 27 | 28 => vec![sel(asset(a, b))],
        10 => vec![proof, q(s, b)],
        11 => vec![sel(q(s, b))],
        12 => vec![sel(q(a, a))],
        13 => vec![proof, income(s, 3 * HAC), transfer(s, w.p, 2 * HAC)],
        17 => vec![q(s, b), proof],
        18 => vec![proof, income(s, HAC)],
        19 => {
            let (x, wa) = sibling(false, false);
            let (y, wb) = sibling(true, true);
            assert_eq!(x, y);
            vec![wa, wb, f()]
        }
        20 => vec![proof, income(s, HAC)],
        22 => vec![proof, f()],
        23 => vec![one(vec![f(), proof])],
        24 => vec![proof, sel(income(s, HAC))],
        25 => vec![q(a, b), transfer(b, a, HAC)],
        29 | 40 => vec![proof, sel(income(s, 3 * HAC))],
        30 => vec![f(), pay(b, 3 * HAC)],
        31 => vec![proof, one(vec![q(s, b), transfer(s, b, 2 * HAC)])],
        32 => vec![sel(main([inline(u, HAC), send(a, b, 3 * HAC)].concat()))],
        33 => vec![main([send(a, b, 3 * HAC), send(b, u, 2 * HAC)].concat())],
        34 | 37 => vec![main(inline(b, 3 * HAC))],
        35 | 41..=43 => vec![proof, income(s, 3 * HAC)],
        36 => {
            table = vec![w.p, a];
            vec![main(bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP])]
        }
        38 => {
            signs.push(&w.i);
            vec![
                Act::RequiredSigners(
                    protocol::guard::RequiredSigners::create_by_addrs(vec![u]).unwrap(),
                ),
                main(send(u, b, 3 * HAC)),
            ]
        }
        39 => vec![main(send(u, b, 3 * HAC))],
        46 | 52 => vec![sel(pay(b, 3 * HAC))],
        48 | 49 => {
            table = vec![w.p, a];
            let mut body = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, NTCTL, 23, POP];
            body.extend(send(a, b, 3 * HAC));
            if i == 48 {
                body.extend(bc![PNIL, NTCTL, 25, POP]);
            }
            vec![main(body)]
        }
        50 => vec![q(a, b), f()],
        51 => vec![one(vec![pay(b, 3 * HAC), pay(b, 2 * HAC)])],
        _ => unreachable!(),
    };
    let (ty, gas) = if i < 3 { (2, 0) } else { (3, 99) };
    let mut txs = vec![signed(ty, &signs, &table, zhu(FEE), gas, NOW - 30, acts)];
    let mut bills = vec![];
    if i == 18 {
        txs.push(w.tx(99, 1, None, vec![income(s, 2 * HAC)]));
        bills.push(Bill::subtotal("-", HAC as i64));
    }
    let delta = match i {
        1 | 45 | 47 => -3,
        11 | 24 | 26 | 27 | 32 | 40 | 46 | 50 => -1,
        13 => 5,
        41 => 3,
        51 => -2,
        _ => 0,
    };
    let mut bill = Bill::subtotal(stop, delta * HAC as i64);
    if matches!(i, 11 | 24 | 26 | 27 | 31 | 32 | 40 | 46 | 51) {
        bill.bitmap = "02";
    }
    bills.push(bill);
    let (head, reps) = w.run(&start, &txs, &bills);
    probes::regular(w, &head, i, b, s, second_proof, &reps);
    let t = &reps[0];
    if i == 37 {
        assert_eq!(vmwire::rt::SpaceCap::new(0).reentry_level, 1);
        assert_eq!(t.frames.len(), 2);
        // This row stipulates a different entry policy for the inner transfer.
        // Execute the very same signed bytes again under exactly that policy.
        // Retain the actual Mainnet rejection above independently.
        use hvm::hosts::{ExtPolicy, host_specs};
        let mut rows = host_specs().to_vec();
        let transfer = rows.iter_mut().find(|h| h.kind == 14).unwrap();
        assert_eq!(transfer.policy, ExtPolicy::TopOnly);
        transfer.policy = ExtPolicy::EditOnly;
        let model = meter::model_trace(&w.chain, &start, &txs[0], &rows);
        let message = &model
            .error
            .as_ref()
            .expect("model must reject the third entry")
            .msg;
        note(format!(
            "HOOK-037 MODEL kind 14 EditOnly with production action handlers. Observed {message}, local {:?}. Mainnet TopOnly separately rejects the same bytes with ActDisabled.",
            model.cost
        ));
        assert!(message.contains("OutOfCallDepth"), "{message}");
        assert!(message.contains("depth 2 exceeded limit 1"), "{message}");
        assert_eq!(model.frames.len(), 2);
        assert_eq!(model.cost[0], t.cost[0], "no third entry base");
        assert_eq!(sites(&model, ACTION as u8).count(), 2);
        assert_eq!(zbal(&head, a), 9 * HAC);
        assert_eq!(zbal(&head, b), 0);
        assert_eq!(zbal(&head, u), 0);
    }
    if matches!(i, 11 | 24 | 26 | 27 | 32 | 40 | 46 | 50) {
        assert_eq!(zbal(&head, w.o), HAC);
    }
    if matches!(i, 1 | 2 | 11 | 12 | 22 | 23) {
        assert!(t.frames.is_empty());
    }
    if i == 1 {
        assert_eq!(zbal(&head, s), 3 * HAC);
    }
    if i == 13 {
        assert_eq!(zbal(&head, s), 4 * HAC);
    }
    if i == 25 {
        assert_eq!((zbal(&head, a), zbal(&head, b)), (7 * HAC, 2 * HAC));
    }
    if i == 31 {
        assert_eq!(zbal(&head, s), 7 * HAC);
        assert_eq!(reads(t), vec![(K, Value::Nil); 2]);
    }
    if matches!(i, 32 | 33 | 38) {
        let expected = match i {
            32 => (9, 0, 0),
            33 => (6, 1, 2),
            _ => (0, 3, 6),
        };
        assert_eq!(
            (
                zbal(&head, a) / HAC,
                zbal(&head, b) / HAC,
                zbal(&head, u) / HAC
            ),
            expected
        );
    }
    if i == 41 {
        assert_eq!(zbal(&head, s), 6 * HAC);
        w.status(&head, &[(K, Value::U8(7))]);
    }
    if matches!(i, 48 | 50) {
        assert_eq!((zbal(&head, a), zbal(&head, b)), (6 * HAC, 3 * HAC));
    }
    if i == 50 {
        w.status(&head, &[(K, Value::U8(1))]);
        let order: Vec<_> = sites(t, NTENV as u8)
            .map(|(_, s)| reply(s).cloned())
            .collect();
        assert_eq!(order, [Some(Value::Address(b)), Some(Value::Address(a))]);
        assert_eq!(sites(t, LOG1 as u8).count(), 2);
    }
    if i == 27 {
        assert_eq!(asset_balance(&head, a, 1025), 9);
        assert_eq!(sites(t, LOG1 as u8).count(), 1);
    }
    if matches!(i, 26 | 27 | 32) {
        w.status(&head, &[]);
    }
    if matches!(i, 31 | 33 | 45 | 47 | 50 | 51) {
        let n = if i == 31 {
            2
        } else if i == 47 {
            7
        } else {
            1
        };
        state_is(
            &head,
            w.c(if i == 47 { 3 } else { 2 }),
            &[(K, Value::U8(n))],
        );
    }
}
#[test]
fn hook_authorization() {
    let w = World::new("hooks");
    for r in cases("HOOK") {
        let i = at(r[0], "HOOK-");
        if !matches!(i,3..=7|14..=16|21) {
            verify(r[0], "BLOCK", || {
                if i == 34 {
                    controls::side("HOOK-R05", false);
                }
                if i == 43 {
                    controls::side("HOOK-R06", false);
                }
                regular(&w, &r, i);
                controls::hook(&w, i);
            });
        }
    }
    finish();
}

// ABST. All twelve reserved selectors under the eight return encodings.
// The constructor of U can initialize its own k without contaminating A.
fn abstract_case(w: &World, r: &Row) {
    let (u, a, x) = (w.v, w.a(2), addr(&w.i));
    let selector = num(r[1]) as u8;
    let inherited = r[4] == "U";
    let result = match r[8] {
        "Nil" => bc![PNIL],
        "Bool(false)" => bc![PFALSE],
        "U8(0)" => bc![P0],
        "Bytes(0000)" => bc![PBUF, 2, 0, 0],
        "Bool(true)" => bc![PTRUE],
        "U8(1)" => bc![P1],
        "Bytes(01)" => bc![PBUF, 1, 1],
        "Tuple(0,0)" => bc![P0, P0, P2, PACKTUPLE],
        _ => unreachable!(),
    };
    let body = [bc![PBUF, 1, K, PU8, 7, SPUT], result, bc![RET]].concat();
    let seed = bc![PBUF, 1, K, PU8, 9, SPUT, END];
    let mut uh = vec![];
    let mut ah = vec![];
    let bound = if inherited && selector == 0 {
        [
            when(
                [bc![NTENV, 1], address_literal(u), bc![EQ]].concat(),
                seed.clone(),
            ),
            body,
        ]
        .concat()
    } else {
        uh.push((0, seed));
        body
    };
    if selector != 0 {
        ah.push((0, bc![END]));
    }
    if inherited {
        uh.push((selector, bound.clone()));
    } else {
        ah.push((selector, bound.clone()));
    }
    if selector == 50 {
        ah.push((65, bc![PNIL, NTCTL, 1, POP, END]));
    }
    let read = || user(1, vec![ValueTy::Bytes], None, bc![SGET, RET]);
    let parent = functions(image(uh), vec![read()]);
    let mut methods = vec![read()];
    if selector == 1 {
        methods.push(user(2, vec![], None, bc![PFALSE, RET]));
    }
    let mut target = functions(image(ah), methods);
    target.inherit = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    let mut images = vec![parent.clone()];
    if selector != 0 {
        images.push(target.clone());
    }
    let (from, to) = if selector >= 65 || selector == 50 {
        (x, a)
    } else {
        (a, x)
    };
    let mut extra = vec![];
    if matches!(selector, 58 | 68) {
        extra.push(issue(w, from, 1025, 9));
    }
    let mut start = fund(&w.setup(&images, &extra), w.p, 100 * HAC);
    state_is(&start, w.c(1), &[(K, Value::U8(9))]);
    state_is(&start, w.c(2), &[]);
    let mut signs = vec![&w.sponsor];
    let mut args = vec![Value::Address(x)];
    let names = names(2);
    let mut wire = names.clone();
    wire.reverse();
    let operation = match selector {
        0 => Act::ContractDeploy(vmwire::contract::ContractDeploy {
            protocol_cost: zhu((target.size() as u64 + 64) * 5_000_000),
            nonce: 2u32.into(),
            contract: target.clone(),
            marks: Default::default(),
            construct_argv: BytesW2::from(vec![0xaa]).unwrap(),
        }),
        1 | 2 => edit(a, 1, vec![], vec![user(2, vec![], None, bc![PTRUE, RET])]),
        50 | 55 | 65 => {
            start = fund(&start, from, 9 * HAC);
            args.push(Value::Bytes(zhu(3 * HAC).encode()));
            transfer(from, to, 3 * HAC)
        }
        56 | 66 => {
            let mut bal = quantity(&start, from);
            bal.satoshi = SatoshiAuto::from_satoshi(&9u64.into()).unwrap();
            start = set(&start, &balance_key(&from), bal.encode());
            args.push(Value::U64(3));
            Act::TransferSatFromTo(TransferSatFromTo::new(from.into(), to.into(), 3u64.into()))
        }
        57 | 67 => {
            start = diamonds(&start, from, &names);
            args.extend([
                Value::U32(2),
                Value::Bytes(wire.iter().flat_map(|n| n.encode()).collect()),
            ]);
            Act::TransferHacdFromTo(TransferHacdFromTo::new(
                from.into(),
                to.into(),
                DiamondNameListMax200::from(wire.clone()).unwrap(),
            ))
        }
        58 | 68 => {
            args.extend([Value::U64(1025), Value::U64(3)]);
            asset(from, to)
        }
        _ => unreachable!(),
    };
    if selector >= 50 && from == x {
        signs.push(&w.i);
    }
    let action = if selector >= 55 {
        one(vec![operation.clone(), pay(w.o, 11)])
    } else {
        operation.clone()
    };
    let tx = signed(3, &signs, &[], zhu(FEE), 99, NOW - 30, vec![action]);
    let fallback = r[9] == "Revert";
    let stop = match r[9] {
        "OK" | "Revert" => "-",
        "CastBeFnRetvFail" => "CastBeFnRetvFail",
        "CallExitInvalid" if r[8] == "Bytes(01)" => "bytes.01",
        "CallExitInvalid" => "code.1",
        _ => unreachable!(),
    };
    assert_eq!(r[10] == "ACCEPT", stop == "-");
    let mut bill = Bill::subtotal(stop, if fallback { -11 } else { 0 });
    if selector >= 55 {
        bill.bitmap = if fallback { "02" } else { "01" };
    }
    if !matches!(selector, 58 | 68) {
        bill.cost[3] = num(r[12]) as i64 * 40;
    }
    let (head, reports) = w.run(&start, &[tx], &[bill]);
    let t = &reports[0];
    let frame = t
        .frames
        .iter()
        .find(|f| f.code == bound)
        .expect("selected provider ran");
    match selector {
        0 => assert_eq!(frame.initial, [Value::Bytes(vec![0xaa])]),
        1 | 2 | 50 => assert_eq!(frame.initial, [Value::Nil]),
        _ => {
            let [Value::Tuple(tuple)] = frame.initial.as_slice() else {
                panic!("invalid arguments")
            };
            assert_eq!(tuple.as_slice(), args);
        }
    }
    let returned = frame.returned.as_ref().unwrap();
    match r[8] {
        "Nil" => assert_eq!(returned, &Value::Nil),
        "Bool(false)" => assert_eq!(returned, &Value::Bool(false)),
        "Bool(true)" => assert_eq!(returned, &Value::Bool(true)),
        "U8(0)" => assert_eq!(returned, &Value::U8(0)),
        "U8(1)" => assert_eq!(returned, &Value::U8(1)),
        "Bytes(01)" => assert_eq!(returned, &Value::Bytes(vec![1])),
        "Bytes(0000)" => assert_eq!(returned, &Value::Bytes(vec![0, 0])),
        _ => {
            let Value::Tuple(tuple) = returned else {
                panic!("missing tuple")
            };
            assert_eq!(tuple.as_slice(), [Value::U8(0), Value::U8(0)]);
        }
    }
    note(format!(
        "{} via {} on A. Input {:?}, return {:?}",
        r[2], r[4], frame.initial, returned
    ));
    assert_eq!(puts(t), [(K, Value::U8(7))]);
    let ok = r[9] == "OK";
    let delivered = if ok { 3 } else { 0 };
    match selector {
        50 | 55 | 65 => {
            assert_eq!(zbal(&head, from), (9 - delivered) * HAC);
            assert_eq!(zbal(&head, to), delivered * HAC);
        }
        56 | 66 => {
            assert_eq!(quantity(&head, from).satoshi.uint(), 9 - delivered);
            assert_eq!(quantity(&head, to).satoshi.uint(), delivered);
        }
        57 | 67 => {
            let ledger = reader(&head);
            let state = CoreStateRead::wrap(&ledger);
            let (owner, empty, list) = if ok {
                (to, from, wire)
            } else {
                (from, to, names)
            };
            assert_eq!(state.diamond_owned(&empty).unwrap(), None);
            assert_eq!(
                state.diamond_owned(&owner).unwrap().unwrap().names.as_ref(),
                list.iter().flat_map(|n| n.encode()).collect::<Vec<_>>()
            );
            for name in list {
                assert_eq!(state.diamond(&name).unwrap().unwrap().address, owner);
            }
        }
        58 | 68 => {
            assert_eq!(asset_balance(&head, from, 1025), 9 - delivered);
            assert_eq!(asset_balance(&head, to, 1025), delivered);
        }
        1 | 2 if ok => merge(&mut target, &operation),
        _ => (),
    }
    assert_eq!(zbal(&head, w.o), if fallback { 11 } else { 0 });
    state_is(&head, w.c(1), &[(K, Value::U8(9))]);
    check_image(&head, w.c(1), &parent);
    let mut probe = bc![PBUF, 1, K, CALLEXTVIEW, 1, 0, 0, 0, 1, PU8, 9, EQ, AST];
    if selector == 0 && !ok {
        for key in [state::KEY_CONTRACT, state::KEY_CONTRACT_EDITION] {
            assert_eq!(head.get(&state::state_key(key, &w.c(2))).unwrap(), None);
        }
    } else {
        check_image(&head, w.c(2), &target);
        probe.extend(bc![PBUF, 1, K, CALLEXTVIEW, 2, 0, 0, 0, 1]);
        if ok {
            probe.extend(bc![PU8, 7, EQ, AST]);
        } else {
            probe.extend(bc![TNIL, AST]);
        }
    }
    probe.push(END as u8);
    if ok {
        state_is(&head, w.c(2), &[(K, Value::U8(7))]);
    } else {
        state_is(&head, w.c(2), &[]);
    }
    let read = signed(
        3,
        &[&w.sponsor],
        &[w.p, u, a],
        zhu(FEE),
        99,
        NOW - 3,
        vec![maincall(probe)],
    );
    w.run(&head, &[read], &[Bill::subtotal("-", 0)]);
}
#[test]
fn abst_typed_exits() {
    let w = World::new("abst");
    let cases = table(include_str!("../../../semantics/hvm/abst.tsv"));
    assert_eq!(cases.len(), 176);
    for row in cases {
        verify(row[0], "BLOCK", || abstract_case(&w, &row));
    }
    finish();
}
