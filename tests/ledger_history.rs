//! Signed siblings for the additional constructions in semantics/review/LEDGER-MAP.md.
#[path = "semantic/support.rs"]
mod s;
use base::corestate::{BaseTotal, CoreStateRead, balance_key};
use base::types::TxProtocol;
use field::{
    AddrHac, Address, Amount, AssetAmt, AssetSmelt, Balance, BlockHeight, BytesW1, BytesW2,
    ChannelId, Encode, Fold64, SatoshiAuto,
};
use protocol::{
    guard::BalanceFloor,
    mainnet::{
        asset::AssetCreate,
        channel::{ChannelClose, ChannelOpen},
        state::{MintStateRead, MintTotal},
    },
    receipt::EventData,
    transfer::{
        TransferAssetFromTo, TransferHacFromTo, TransferSatFrom, TransferSatFromTo, TransferSatTo,
    },
};
use s::*;
use sys::Account;
const H: u64 = 900000;
const HAC: u64 = 100_000_000;
const CENT: u64 = HAC / 100;

fn actors() -> [Account; 5] {
    ["LH P", "LH A", "LH B", "LH D", "LH M"].map(account)
}
fn tx(who: &[&Account], num: u64, cents: u64, actions: Vec<Act>) -> Tx {
    signed(2, who, &[], zhu(cents * CENT), 0, NOW - 600 + num, actions)
}
// A regular payment after the observations makes each probe a valid mixed transaction.
fn probe(who: &Account, num: u64, mut actions: Vec<Act>) -> Tx {
    actions.push(Act::TransferHacTo(protocol::transfer::TransferHacTo::new(
        addr(&account("LH probe recipient")).into(),
        zhu(1),
    )));
    tx(&[who], num, 1, actions)
}
fn funds(c: &Chain, h: u64, v: &[(Address, u64)]) -> Snap {
    v.iter()
        .fold(c.parent(h), |p, (a, n)| fund(&p, *a, *n * CENT))
}
fn balance(p: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
fn base(p: &Snap) -> BaseTotal {
    CoreStateRead::wrap(&reader(p)).get_base_total().unwrap()
}
fn total(p: &Snap) -> MintTotal {
    MintStateRead::wrap(&reader(p)).get_mint_total().unwrap()
}
fn fees(p: &Snap, n: &Snap, paid: u64, got: u64) {
    let (a, b) = (base(p), base(n));
    let unit = u128::from(CENT) * 100;
    assert_eq!(
        b.tx_fee_pay_total_238.uint() - a.tx_fee_pay_total_238.uint(),
        unit * u128::from(paid)
    );
    assert_eq!(
        b.tx_fee_got_total_238.uint() - a.tx_fee_got_total_238.uint(),
        unit * u128::from(got)
    );
    assert_eq!(
        b.tx_fee_burn90_238.uint() - a.tx_fee_burn90_238.uint(),
        unit * u128::from(paid - got)
    );
    assert_eq!(b.ast_vm_gas_burn_238, a.ast_vm_gas_burn_238);
}
fn values(p: &Snap, items: &[(Address, u64)]) {
    for &(a, z) in items {
        assert_eq!(zbal(p, a), z, "{}", hex::encode(a.encode()));
    }
}
fn run(c: &Chain, p: &Snap, txs: &[Tx], reason: &str) -> Snap {
    let id = p.id();
    for t in txs {
        assert!(
            CoreStateRead::wrap(&reader(p))
                .tx_exist(&t.id())
                .unwrap()
                .is_none()
        );
    }
    let n = match c.execute(p, txs) {
        Ok(product) => {
            assert_eq!(reason, "", "unexpected success");
            let receipts = product.step.receipts().unwrap();
            for (r, t) in receipts.transactions[1..].iter().zip(txs) {
                let signed = t.tx();
                let got = if signed.actions().iter().any(|a| {
                    matches!(
                        a,
                        Act::HacdMint(_)
                            | Act::TransferAssetFromTo(_)
                            | Act::HacdInscPush(_)
                            | Act::HacdInscEdit(_)
                            | Act::HacdInscDrop(_)
                            | Act::HacdInscClean(_)
                    )
                }) {
                    10
                } else {
                    1
                };
                if signed.ty() == 2 {
                    assert_eq!(r.gas_used, 0);
                    let mut found = false;
                    for e in r.events.iter() {
                        if let EventData::Fee {
                            payer,
                            paid,
                            received,
                        } = EventData::decode(e, mainnet::params::address_policy().context())
                            .unwrap()
                        {
                            assert!(!found);
                            found = true;
                            assert_eq!(paid, signed.fee().clone());
                            assert_eq!(
                                received.to_zhu_u64_exact().unwrap() * got,
                                paid.to_zhu_u64_exact().unwrap()
                            );
                            assert_eq!(payer, signed.main());
                        }
                    }
                    assert!(found);
                }
            }
            product.snapshot
        }
        Err(e) => {
            assert!(
                !reason.is_empty() && e.to_lowercase().contains(reason),
                "expected '{reason}', got '{e}'"
            );
            p.clone()
        }
    };
    assert_eq!(p.id(), id);
    for t in txs {
        assert_eq!(
            CoreStateRead::wrap(&reader(&n))
                .tx_exist(&t.id())
                .unwrap()
                .map(|x| x.uint()),
            reason.is_empty().then_some(p.bind().height + 1)
        );
    }
    n
}
fn floor(a: Address, hac: u64, sat: u64) -> Act {
    Act::BalanceFloor(BalanceFloor::new(
        a.into(),
        zhu(hac),
        sat.into(),
        0u32.into(),
    ))
}
fn atom(n: u64) -> AssetAmt {
    AssetAmt {
        serial: Fold64::from(1101).unwrap(),
        amount: Fold64::from(n).unwrap(),
    }
}
fn afloor(a: Address, n: u64) -> Act {
    let mut f = BalanceFloor::new(a.into(), Amount::zero(), 0u64.into(), 0u32.into());
    f.assets.push(atom(n)).unwrap();
    Act::BalanceFloor(f)
}
fn registration(a: Address) -> AssetSmelt {
    AssetSmelt {
        serial: atom(1).serial,
        supply: atom(100).amount,
        issuer: a,
        decimal: 2.into(),
        ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
        name: BytesW1::from(b"Token".to_vec()).unwrap(),
    }
}

#[test]
fn relock() {
    let [payer, left, right, dest, miner] = actors();
    let [p, a, b, d, m] = [&payer, &left, &right, &dest, &miner].map(addr);
    let c = Chain::new(m);
    let pre = Chain::new(addr(&account("LH earlier")));
    let k = ChannelId::from([1; 16]);
    let open = |l, r| {
        Act::ChannelOpen(ChannelOpen {
            channel_id: k,
            left_bill: AddrHac {
                address: a,
                amount: l,
            },
            right_bill: AddrHac {
                address: b,
                amount: r,
            },
        })
    };
    let close = || Act::ChannelClose(ChannelClose { channel_id: k });
    let bill = |n| Amount::coin(n, 245);
    let ab = [&payer, &left, &right];
    let issue = |n| {
        tx(
            &[&payer, &left],
            3,
            100,
            vec![
                Act::AssetCreate(AssetCreate {
                    metadata: registration(a),
                    protocol_cost: Amount::mei(8),
                }),
                Act::TransferAssetFromTo(TransferAssetFromTo::new(a.into(), d.into(), atom(40))),
                afloor(a, 60),
                afloor(d, n),
            ],
        )
    };
    for mode in ["full", "reject", "cut", "young"] {
        verify(&format!("CONTROL.LH.relock.{mode}"), "BLOCK", || {
            let start = if mode == "young" { 890001 } else { 890000 };
            let initial = funds(&pre, start, &[(p, 10001), (a, 200), (b, 300)]);
            let old = run(
                &pre,
                &initial,
                &[tx(&ab, 0, 1, vec![open(Amount::mei(2), Amount::mei(3))])],
                "",
            );
            let parent = advance(&old, H);
            let check = |n: &Snap, reopened: bool, issued: bool| {
                let v = MintStateRead::wrap(&reader(n))
                    .channel(&k)
                    .unwrap()
                    .unwrap();
                assert_eq!(v.status.uint(), 0);
                assert_eq!(v.interest_attribution.uint(), 0);
                assert_eq!(v.reuse_version.uint(), 1 + u32::from(reopened));
                assert_eq!(v.open_height.uint(), if reopened { H } else { start });
                assert_eq!((v.left_bill.address, v.right_bill.address), (a, b));
                let new = if reopened { 1001 } else { 1000 };
                assert_eq!(
                    v.left_bill.balance.hacash.to_zhu_u64_exact().unwrap(),
                    2 * new * 100000
                );
                assert_eq!(
                    v.right_bill.balance.hacash.to_zhu_u64_exact().unwrap(),
                    3 * new * 100000
                );
                let t = total(n);
                let r = u64::from(reopened);
                assert_eq!(t.opening_channel.uint(), 1);
                assert_eq!(t.channel_open_total.uint(), 1 + r);
                assert_eq!(t.channel_close_total.uint(), r);
                assert_eq!(
                    t.channel_deposit_238.uint(),
                    50_000_000_000 + 50_000_000 * u128::from(r)
                );
                assert_eq!(
                    t.channel_closed_hac_volume_238.uint(),
                    50_000_000_000 * u128::from(r)
                );
                assert_eq!(t.channel_interest_238.uint(), 50_000_000 * r);
                assert_eq!(t.created_asset.uint(), u64::from(issued));
                assert_eq!(
                    t.asset_issue_burn_238.uint(),
                    80_000_000_000 * u128::from(issued)
                );
                assert_eq!(
                    CoreStateRead::wrap(&reader(n))
                        .asset(&atom(1).serial)
                        .unwrap(),
                    issued.then(|| registration(a))
                );
                for (u, count) in [(a, 60), (d, 40)] {
                    assert_eq!(
                        balance(n, u).assets.as_list(),
                        if issued { vec![atom(count)] } else { vec![] }.as_slice()
                    );
                }
                let j = u64::from(issued);
                values(
                    n,
                    &[
                        (a, 0),
                        (b, 0),
                        (p, (10000 - r * 2 - 900 * j) * CENT),
                        (m, (802 * r + 10 * j) * CENT),
                    ],
                );
                fees(&parent, n, 2 * r + 100 * j, 2 * r + 10 * j);
            };
            check(&parent, false, false);
            let mut txs = vec![
                tx(&ab, 1, 1, vec![close()]),
                tx(&ab, 2, 1, vec![open(bill(2002), bill(3003))]),
            ];
            let cut = mode == "cut";
            let young = mode == "young";
            let ok = mode == "full";
            if !cut {
                txs.push(issue(if mode == "reject" { 41 } else { 40 }));
            }
            let n = run(
                &c,
                &parent,
                &txs,
                if young {
                    "balance 2:248 is insufficient"
                } else if mode == "reject" {
                    "asset 1101:40 is lower than floor 1101:41"
                } else {
                    ""
                },
            );
            check(&n, ok || cut, ok);
            if cut {
                let held = run(&c, &n, &[issue(41)], "asset");
                check(&held, true, false);
            }
            // An extra atom cannot be covered, including after a cut.
            run(
                &c,
                &n,
                &[probe(&payer, 10, vec![afloor(d, if ok { 41 } else { 1 })])],
                "asset",
            );
            let proceeds = if !young { 1001 } else { 1000 };
            let mut actions = vec![
                close(),
                floor(a, 2 * proceeds * 100000, 0),
                floor(b, 3 * proceeds * 100000, 0),
            ];
            if ok {
                actions.extend([afloor(a, 60), afloor(d, 40)]);
            }
            let t2 = run(&c, &n, &[tx(&ab, 11, 1, actions)], "");
            assert_eq!(total(&t2).opening_channel.uint(), 0);
            values(
                &t2,
                &[(a, 2 * proceeds * 100000), (b, 3 * proceeds * 100000)],
            );
            if !ok {
                // A rejected registration leaves the serial usable.
                let t3 = run(&c, &t2, &[issue(40)], "");
                assert_eq!(total(&t3).created_asset.uint(), 1);
            }
        });
    }
    finish();
}

#[test]
fn currencies() {
    let [payer, left, right, _, miner] = actors();
    let [p, a, b, m] = [&payer, &left, &right, &miner].map(addr);
    let z = Address::default();
    let c = Chain::new(m);
    for (tag, cap, burn, expected) in [
        ("collect", 1, 7u64, [4, 5, 1]),
        ("send", 2, 7, [1, 5, 4]),
        ("receipt", 3, 7, [1, 0, 9]),
        ("burn", 4, 7, [1, 0, 2]),
        ("excess", 4, 8, [1, 0, 1]),
        ("full", 6, 7, [1, 0, 2]),
        ("reject", 6, 8, [0, 9, 1]),
    ] {
        verify(&format!("CONTROL.LH.currencies.{tag}"), "BLOCK", || {
            let mut parent = funds(&c, H, &[(p, 200), (a, 600)]);
            for (u, n) in [(a, 9u64), (b, 1)] {
                let mut x = balance(&parent, u);
                x.satoshi = SatoshiAuto::from_satoshi(&n.into()).unwrap();
                parent = set(&parent, &balance_key(&u), x.encode());
            }
            note("Opening SAT positive by stipulation. Prefix transactions pay their own fee.");
            let mut actions = vec![
                Act::TransferSatFrom(TransferSatFrom::new(a.into(), 4u64.into())),
                Act::TransferSatTo(TransferSatTo::new(b.into(), 3u64.into())),
                Act::TransferSatFromTo(TransferSatFromTo::new(a.into(), b.into(), 5u64.into())),
                Act::TransferSatFromTo(TransferSatFromTo::new(b.into(), z.into(), burn.into())),
                floor(b, 0, 2),
                Act::TransferHacFromTo(TransferHacFromTo::new(a.into(), b.into(), Amount::mei(6))),
            ];
            actions.truncate(cap);
            let signing = [&payer, &left, &right];
            let ask = tx(&signing[..if cap >= 4 { 3 } else { 2 }], 1, 100, actions);
            let fail = tag == "reject";
            let full = tag == "full";
            let n = run(
                &c,
                &parent,
                &[ask],
                if fail {
                    "satoshi 1 is lower than floor 2"
                } else {
                    ""
                },
            );
            let amounts = if fail {
                [2, 6, 0, 0]
            } else if full {
                [1, 0, 6, 9]
            } else {
                [1, 6, 0, 9]
            };
            assert_eq!([p, a, b, m].map(|v| zbal(&n, v)), amounts.map(|k| k * HAC));
            assert_eq!(balance(&n, z).satoshi.uint(), 0);
            assert_eq!([p, a, b].map(|v| balance(&n, v).satoshi.uint()), expected);
            assert_eq!(
                base(&n).blackhole_sat_burn.uint(),
                10 - expected.iter().sum::<u64>()
            );
            fees(
                &parent,
                &n,
                if fail { 0 } else { 100 },
                if fail { 0 } else { 100 },
            );
            let mut proof = vec![];
            for ((who, v), h) in [p, a, b].into_iter().zip(expected).zip(amounts) {
                if h + v > 0 {
                    proof.push(floor(who, h * HAC, v));
                }
                run(
                    &c,
                    &n,
                    &[probe(&payer, 51, vec![floor(who, 0, v + 1)])],
                    "sat",
                );
            }
            run(&c, &n, &[probe(&payer, 52, vec![floor(z, 0, 1)])], "sat");
            run(&c, &n, &[probe(&payer, 53, proof)], "");
        });
    }
    finish();
}

use protocol::guard::{Blob, Message};
use vmwire::{
    contract::ContractDeploy,
    rt::{
        Bytecode::*, CodeStuff, ContractAddrListW1, ContractAddress, ContractSto, ContractUserFunc,
        ContractUserFuncList, FuncArgvTypes, ValueTy,
    },
};
macro_rules! bc { ($($op:expr),* $(,)?)=>{vec![$($op as u8),*]} }
fn buf(data: &[u8]) -> Vec<u8> {
    assert!(data.len() < 256);
    [bc![PBUF, data.len()], data.to_vec()].concat()
}
fn view(id: u8, data: &[u8], expect: Vec<u8>) -> Vec<u8> {
    [buf(data), bc![ACTVIEW, id], expect, bc![EQ, AST]].concat()
}
fn vm(keys: &[&Account], list: &[Address], id: u64, actions: Vec<Act>) -> Tx {
    signed(3, keys, list, zhu(10_000), 99, NOW - 900 + id, actions)
}
const ENV: u64 = 812542;

#[test]
fn payload() {
    let [user, _, _, _, miner] = actors();
    let m = addr(&user);
    let c = Chain::new(addr(&miner));
    let msg = |b| Act::Message(Message::new(BytesW1::from(vec![b]).unwrap()));
    let blob = |b| Act::Blob(Blob::new(BytesW2::from(b).unwrap()));
    let counts = |n, k| bc![ACTENV, 4, PU8, n, EQ, AST, ACTENV, 5, PU8, k, EQ, AST];
    for (tag, visible, index) in [
        ("project", false, false),
        ("miss", false, true),
        ("visible", true, true),
    ] {
        verify(&format!("CONTROL.LH.payload.{tag}"), "BLOCK", || {
            let par = funds(&c, ENV, &[(m, 10_000)]);
            let mut script = counts(2, if visible { 2 } else { 1 });
            if index {
                script.extend(bc![PBUF, 1, 1, ACTVIEW, 0x24, P2, EQ, AST]);
            }
            script.push(END as u8);
            let tail = blob(vec![255, 238]);
            let actions = vec![
                msg(b'A'),
                blob(vec![0]),
                select(1, 1, vec![msg(b'C')]),
                maincall(script),
                if visible {
                    tail
                } else {
                    select(1, 1, vec![tail])
                },
                msg(b'B'),
            ];
            let ask = vm(&[&user], &[], 1, actions);
            let n = run(
                &c,
                &par,
                &[ask],
                if tag == "miss" {
                    "blob index 1 out of range"
                } else {
                    ""
                },
            );
            if tag == "miss" {
                assert_eq!(n.id(), par.id());
            }
            let probe = |x| {
                vm(
                    &[&user],
                    &[],
                    3,
                    vec![maincall([counts(0, x), bc![END]].concat())],
                )
            };
            run(&c, &n, &[probe(1)], "throwabort(652)");
            run(&c, &n, &[probe(0)], "");
        });
    }
    finish();
}

fn image(data: Vec<u8>, libraries: Vec<ContractAddress>) -> ContractSto {
    ContractSto {
        library: ContractAddrListW1::from(libraries).unwrap(),
        userfuncs: ContractUserFuncList::from(vec![ContractUserFunc {
            sign: [0, 0, 0, 1].into(),
            fncnf: [0x80].into(),
            pmdf: FuncArgvTypes::from_types(Some(ValueTy::U8), vec![]).unwrap(),
            code_stuff: CodeStuff {
                conf: Default::default(),
                data: BytesW2::from(data).unwrap(),
            },
            ..Default::default()
        }])
        .unwrap(),
        ..Default::default()
    }
}
#[test]
fn author() {
    let [main, issuer, _, author, prior] = actors();
    let [m, i, d, w] = [&main, &issuer, &author, &prior].map(addr);
    let c = Chain::new(d);
    let pre = Chain::new(w);
    let loc = |j: u32| {
        ContractAddress::calculate(&i, &j.into(), &mainnet::params::address_policy()).unwrap()
    };
    let (lib, caller) = (loc(1), loc(2));
    let check = |x: Address| [bc![CBYTES], buf(&x.encode()), bc![EQ, AST]].concat();
    let ident = |expect| {
        [
            bc![NTENV, 1, POP, ACTENV, 2],
            check(m),
            bc![ACTENV, 3],
            check(expect),
        ]
        .concat()
    };
    let library = image([ident(d), bc![P0, RET]].concat(), vec![]);
    let call = image(
        [ident(d), bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1, RET]].concat(),
        vec![lib],
    );
    verify("CONTROL.LH.author.rebind", "BLOCK", || {
        let par = funds(&pre, ENV - 1, &[(i, 100_000), (m, 10_000)]);
        let deploy = |j: u32, contract: ContractSto| {
            vm(
                &[&issuer],
                &[],
                u64::from(j),
                vec![Act::ContractDeploy(ContractDeploy {
                    protocol_cost: zhu((contract.size() as u64 + 64) * 5_000_000),
                    nonce: j.into(),
                    contract,
                    marks: Default::default(),
                    construct_argv: Default::default(),
                })],
            )
        };
        let ready = run(&pre, &par, &[deploy(1, library), deploy(2, call)], "");
        let first = |e| {
            vm(
                &[&main],
                &[m, caller.to_addr(), lib.to_addr()],
                5,
                vec![maincall(
                    [
                        ident(e),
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
                    .concat(),
                )],
            )
        };
        run(&c, &ready, &[first(w)], "throwabort(652)");
        let n = run(&c, &ready, &[first(d)], "");
        values(&n, &[(d, reward(ENV) * HAC + 10_000), (w, zbal(&ready, w))]);
        let next = vm(
            &[&main],
            &[m, lib.to_addr()],
            6,
            vec![maincall(bc![PNIL, CALLEXTVIEW, 1, 0, 0, 0, 1, POP, END])],
        );
        run(&pre, &n, std::slice::from_ref(&next), "throwabort(652)");
        let end = run(&c, &n, &[next], "");
        values(&end, &[(d, (reward(ENV) + reward(ENV + 1)) * HAC + 20_000)]);
    });
    finish();
}

use base::corestate::{
    HacReconciliation, diamond_key, diamond_name_key, diamond_owned_key, diamond_smelt_key,
    latest_diamond_key,
};
use field::{
    BytesW4, Decode, DiamondInscript, DiamondName, DiamondNameListMax200, DiamondNumber,
    DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt, DiamondSto, Inscripts, Uint12, WireAmount,
};
use protocol::{
    mainnet::{hacd::HacdMint, inscription::*},
    transfer::{TransferHacdFromTo, TransferHacdSingleTo},
};
fn historical() -> Vec<DiamondSmelt> {
    include_str!("semantic/contracts/env_mint.tsv")
        .lines()
        .skip(1)
        .take(4)
        .map(|s| {
            let bytes = hex::decode(s.split_once('\t').unwrap().1).unwrap();
            let m = DiamondSmelt::decode(&bytes, mainnet::params::address_policy().context())
                .unwrap()
                .0;
            assert_eq!(m.encode(), bytes);
            m
        })
        .collect()
}
fn entry(kind: u8, data: &[u8]) -> DiamondInscript {
    DiamondInscript {
        engraved_type: kind.into(),
        content: BytesW1::from(data.to_vec()).unwrap(),
    }
}
// Stipulated parent rights. These writes do not establish a transfer or a birth.
fn title(p: &Snap, owner: Address, names: &[DiamondSmelt], ins: bool) -> Snap {
    let mut fork = p.fork();
    let mut b = balance(p, owner);
    b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(names.len() as u32));
    fork.set(&balance_key(&owner), b.encode());
    let list = DiamondOwnedForm {
        names: BytesW4::from(names.iter().flat_map(|x| x.diamond.encode()).collect()).unwrap(),
    };
    fork.set(&diamond_owned_key(&owner), list.encode());
    let mut t = total(p);
    for m in names {
        if t.minted_diamond.uint() < m.number.uint() {
            t.minted_diamond = m.number;
            fork.set(&latest_diamond_key(), m.encode());
        }
        fork.set(&diamond_name_key(m.number), m.diamond.encode());
        fork.set(&diamond_smelt_key(&m.diamond), m.encode());
        let data = if ins {
            t.dia_insc_push = 2u64.into();
            t.dia_insc_live_diamond = 1u64.into();
            t.diamond_engraved = 2u64.into();
            vec![entry(0, b"a"), entry(0, b"bc")]
        } else {
            vec![]
        };
        let x = DiamondSto {
            status: 1.into(),
            address: owner,
            prev_engraved_height: BlockHeight::from(if ins { ENV - 1 } else { 0 }),
            inscripts: Inscripts::from(data).unwrap(),
        };
        fork.set(&diamond_key(&m.diamond), x.encode());
    }
    fork.set(MintStateRead::TOTAL_KEY, t.encode());
    fork.freeze().unwrap().0
}
fn holdings(n: &Snap, owner: Address, names: &[DiamondName]) {
    let r = reader(n);
    let v = MintStateRead::wrap(&r);
    let list = v.diamond_owned(&owner).unwrap();
    assert_eq!(list.is_none(), names.is_empty());
    assert_eq!(
        list.unwrap_or_default().readable(),
        names.iter().map(|x| x.to_readable()).collect::<String>()
    );
    assert_eq!(balance(n, owner).diamond.uint(), names.len() as u64);
    for x in names {
        assert_eq!(v.diamond(x).unwrap().unwrap().address, owner);
        let m = v.diamond_smelt(x).unwrap().unwrap();
        assert_eq!(v.diamond_name(m.number).unwrap(), Some(*x));
    }
}
fn inscribed(n: &Snap, x: DiamondName, h: u64, items: &[DiamondInscript]) {
    let item = MintStateRead::wrap(&reader(n))
        .diamond(&x)
        .unwrap()
        .unwrap();
    assert_eq!(item.status.uint(), 1);
    assert_eq!(item.prev_engraved_height.uint(), h);
    assert_eq!(item.inscripts.as_list(), items);
}
fn count(x: DiamondName, n: u8) -> Vec<u8> {
    view(0x11, &x.encode(), bc![PU8, n])
}
fn get(x: DiamondName, i: u8, want: &[u8]) -> Vec<u8> {
    view(0x12, &[x.encode(), vec![i]].concat(), buf(want))
}
fn owner(x: DiamondName, a: Address) -> Vec<u8> {
    view(0x14, &[vec![1], x.encode()].concat(), buf(&a.encode()))
}
#[test]
fn title_reads() {
    let [user, left, right, _, miner] = actors();
    let [m, a, b] = [&user, &left, &right].map(addr);
    let c = Chain::new(addr(&miner));
    let names = historical();
    let (p, q, u) = (names[0].diamond, names[1].diamond, names[2].diamond);
    for tag in ["present", "missing", "overflow"] {
        verify(&format!("CONTROL.LH.inscription.{tag}"), "BLOCK", || {
            let par = funds(&c, ENV, &[(m, 10_000)]);
            let par = title(&title(&par, a, &names[0..1], true), b, &names[1..2], false);
            assert!(par.get(&diamond_key(&u)).unwrap().is_none());
            holdings(&par, a, &[p]);
            holdings(&par, b, &[q]);
            let mut code = [count(p, 2), count(q, 0), get(p, 1, b"bc"), owner(p, b)].concat();
            let reason = match tag {
                "missing" => {
                    code.extend(count(u, 0));
                    "not found"
                }
                "overflow" => {
                    code.extend(get(p, 2, b"bc"));
                    "overflow"
                }
                _ => "",
            };
            code.push(END as u8);
            let transfer = Act::TransferHacdFromTo(TransferHacdFromTo::new(
                a.into(),
                b.into(),
                DiamondNameListMax200::from(vec![p]).unwrap(),
            ));
            let request = vm(&[&user, &left], &[], 1, vec![transfer, maincall(code)]);
            let n = run(&c, &par, &[request], reason);
            let moved = tag == "present";
            let aa = if moved { vec![] } else { vec![p] };
            let bb = if moved { vec![q, p] } else { vec![q] };
            holdings(&n, a, &aa);
            holdings(&n, b, &bb);
            inscribed(&n, p, ENV - 1, &[entry(0, b"a"), entry(0, b"bc")]);
            inscribed(&n, q, 0, &[]);
            assert_eq!(total(&par), total(&n));
            let check = |addr| {
                vm(
                    &[&user],
                    &[],
                    2,
                    vec![maincall(
                        [
                            owner(p, addr),
                            get(p, 0, b"a"),
                            get(p, 1, b"bc"),
                            bc![END],
                        ]
                        .concat(),
                    )],
                )
            };
            run(
                &c,
                &n,
                &[check(if moved { a } else { b })],
                "throwabort(652)",
            );
            run(&c, &n, &[check(if moved { b } else { a })], "");
        });
    }
    finish();
}

const OLD_BIDS: u128 = 6_930_000_000_000_000;
fn proof() -> (HacdMint, DiamondSmelt, DiamondSmelt) {
    let cols = include_str!("semantic/assets/proofs.tsv")
        .lines()
        .find(|s| s.starts_with("107001\t"))
        .unwrap()
        .split('\t')
        .collect::<Vec<_>>();
    let raw = hex::decode(cols[3]).unwrap();
    let policy = mainnet::params::address_policy();
    let m = HacdMint::decode(&raw, policy.context()).unwrap().0;
    assert_eq!(m.encode(), raw);
    let decode = |i: usize| {
        DiamondSmelt::decode(&hex::decode(cols[i]).unwrap(), policy.context())
            .unwrap()
            .0
    };
    let (prev, actual) = (decode(4), decode(5));
    assert_eq!(m.d.diamond, actual.diamond);
    assert_eq!(m.d.prev_hash, prev.born_hash);
    assert_eq!(m.d.address, actual.miner_address);
    (m, prev, actual)
}
fn since(p: &Snap, prev: &DiamondSmelt, d: u128) -> Snap {
    let mut b = base(p);
    b.tx_fee_burn90_238 = Uint12::from(d);
    b.tx_fee_got_total_238 = Uint12::from(d / 9);
    b.tx_fee_pay_total_238 = Uint12::from(d + d / 9);
    let mut t = total(p);
    t.minted_diamond = prev.number;
    t.hacd_bid_burn_238 = Uint12::from(d);
    let mut r = HacReconciliation::read(&reader(p)).unwrap();
    r.protocol_burn = Amount::coin_u128(d, 238);
    let mut f = p.fork();
    f.set(&base::corestate::base_total_key(), b.encode());
    f.set(HacReconciliation::KEY, r.encode());
    f.set(MintStateRead::TOTAL_KEY, t.encode());
    f.set(
        MintStateRead::HACD_BID_BURN_KEY,
        t.hacd_bid_burn_238.encode(),
    );
    f.set(&diamond_name_key(prev.number), prev.diamond.encode());
    f.set(&diamond_smelt_key(&prev.diamond), prev.encode());
    f.set(&latest_diamond_key(), prev.encode());
    f.freeze().unwrap().0
}
fn push(x: DiamondName) -> Act {
    Act::HacdInscPush(HacdInscPush {
        diamonds: DiamondNameListMax200::from(vec![x]).unwrap(),
        protocol_cost: WireAmount::from_amount(Amount::zero()),
        engraved_type: 1.into(),
        engraved_content: BytesW1::from(b"ok".to_vec()).unwrap(),
    })
}
fn controls(c: &Chain, head: &Snap, x: DiamondName, owner: &Account) {
    let amount = |n| Amount::coin(n, 246);
    let act = |i, q| match i {
        0 => Act::HacdInscEdit(HacdInscEdit {
            diamond: x,
            index: 0.into(),
            protocol_cost: amount(q),
            engraved_type: 1.into(),
            engraved_content: BytesW1::from(b"new".to_vec()).unwrap(),
        }),
        1 => Act::HacdInscDrop(HacdInscDrop {
            diamond: x,
            index: 0.into(),
            protocol_cost: amount(q),
        }),
        2 => Act::HacdInscClean(HacdInscClean {
            diamonds: DiamondNameListMax200::from(vec![x]).unwrap(),
            protocol_cost: amount(q),
        }),
        _ => unreachable!(),
    };
    let ask = |a| tx(&[owner], 51, 100, vec![a]);
    let early = advance(head, H + 199);
    run(c, &early, &[ask(act(0, 9))], "cooldown");
    let due = advance(head, H + 200);
    for (i, q) in [(0, 9), (1, 18), (2, 900)] {
        run(c, &due, &[ask(act(i, q - 1))], "cost");
        let out = run(c, &due, &[ask(act(i, q))], "");
        fees(&due, &out, 100, 10);
        let t = total(&out);
        assert_eq!(t.diamond_insc_burn_238.uint(), u128::from(q) * 100_000_000);
        assert_eq!(zbal(&out, addr(owner)), (9800 - q) * CENT);
        let more = || tx(&[owner], 52, 100, vec![push(x)]);
        match i {
            0 => {
                inscribed(&out, x, H + 200, &[entry(1, b"new")]);
                let read = vm(
                    &[owner],
                    &[],
                    2,
                    vec![maincall([get(x, 0, b"new"), bc![END]].concat())],
                );
                run(c, &out, &[read], "");
            }
            1 => {
                inscribed(&out, x, H + 200, &[]);
                assert_eq!(t.dia_insc_drop.uint(), 1);
                assert_eq!(t.dia_insc_live_diamond.uint(), 0);
                run(c, &out, &[more()], "cooldown");
                let later = run(c, &advance(&out, H + 400), &[more()], "");
                inscribed(&later, x, H + 400, &[entry(1, b"ok")]);
            }
            _ => {
                inscribed(&out, x, 0, &[]);
                assert_eq!(t.dia_insc_clean.uint(), 1);
                assert_eq!(t.dia_insc_live_diamond.uint(), 0);
                let soon = run(c, &out, &[more()], "");
                inscribed(&soon, x, H + 201, &[entry(1, b"ok")]);
                let same = run(c, &due, &[ask(act(i, q)), more()], "");
                inscribed(&same, x, H + 200, &[entry(1, b"ok")]);
                assert_eq!(total(&same), total(&soon));
                let packed = run(
                    c,
                    &due,
                    &[tx(&[owner], 53, 100, vec![act(i, q), push(x)])],
                    "",
                );
                inscribed(&packed, x, H + 200, &[entry(1, b"ok")]);
                assert_eq!(total(&packed), total(&same));
            }
        }
    }
}

#[test]
fn mint_handover_stamp() {
    let [payer, sender, recipient, _, miner] = actors();
    let [p, a, b, m] = [&payer, &sender, &recipient, &miner].map(addr);
    let c = Chain::new(m);
    let (mint, prior, born) = proof();
    let u = born.miner_address;
    let z = born.diamond;
    assert!(![p, a, b, m].contains(&u));
    let names = historical();
    let (l, r, s) = (names[0].diamond, names[1].diamond, names[2].diamond);
    for title_only in [false, true] {
        let group = if title_only { "title" } else { "parallel" };
        for tag in ["full", "reject", "cut"] {
            verify(&format!("CONTROL.LH.stamp.{group}.{tag}"), "BLOCK", || {
                let mut x = if title_only {
                    born.clone()
                } else {
                    names[3].clone()
                };
                let mut parent = funds(&c, H, &[(p, 10_000), (a, 10_000), (b, 10_000)]);
                let mut txs = vec![];
                if title_only {
                    note(
                        "Conditional VVSBUV title with synthetic birth record at 899995 to signing A and average 9. No mint transaction.",
                    );
                    x.miner_address = a;
                    x.born_height = BlockHeight::from(H - 5);
                    x.bid_fee = Amount::mei(8);
                    x.average_bid_burn = 9.into();
                    parent = since(&parent, &x, OLD_BIDS + 72_000_000_000);
                } else {
                    note(
                        "VVSBUV is minted to historical U, not signing A. The transferred name is separately supplied SSIKZM with stipulated average 9. No VVSBUV handover.",
                    );
                    x.average_bid_burn = 9.into();
                    parent = since(&parent, &prior, OLD_BIDS);
                    txs.push(tx(&[&payer], 0, 800, vec![Act::HacdMint(mint.clone())]));
                }
                let y = x.diamond;
                let parent = title(
                    &title(
                        &parent,
                        a,
                        &[names[0].clone(), names[1].clone(), x.clone()],
                        false,
                    ),
                    b,
                    &names[2..3],
                    false,
                );
                holdings(&parent, a, &[l, r, y]);
                holdings(&parent, b, &[s]);
                inscribed(&parent, y, 0, &[]);
                txs.push(tx(
                    &[&sender],
                    1,
                    100,
                    vec![Act::TransferHacdSingleTo(TransferHacdSingleTo::new(
                        y,
                        b.into(),
                    ))],
                ));
                let faulty = || tx(&[&sender, &recipient], 2, 100, vec![push(y)]);
                let stamp = || tx(&[&recipient], 2, 100, vec![push(y)]);
                let full = tag == "full";
                let reject = tag == "reject";
                if full {
                    txs.push(stamp());
                }
                if reject {
                    txs.push(faulty());
                }
                let n = run(
                    &c,
                    &parent,
                    &txs,
                    if reject { "does not belong" } else { "" },
                );
                if !reject && !title_only {
                    let block = c.candidate(&parent, &txs);
                    let now = block.block().header.timestamp.value();
                    let hooks =
                        mainnet::MainnetHooks::<Act>::live(mainnet_exec_params::mint_params());
                    let result = chain::AdmissionHooks::after_execute(
                        &hooks,
                        &chain::AdmissionBlock::unbound(block),
                        &reader(&n),
                        &reader(&parent),
                        false,
                        now,
                    )
                    .unwrap();
                    assert!(matches!(result, chain::AdmissionDecision::Accept));
                }
                let n = if tag == "cut" {
                    run(&c, &n, &[faulty()], "does not belong")
                } else {
                    n
                };
                let aa = if reject { vec![l, r, y] } else { vec![l, r] };
                let bb = if reject { vec![s] } else { vec![s, y] };
                holdings(&n, a, &aa);
                holdings(&n, b, &bb);
                if full {
                    inscribed(&n, y, H, &[entry(1, b"ok")]);
                } else {
                    inscribed(&n, y, 0, &[]);
                }
                let t = total(&n);
                let v = reader(&n);
                let st = MintStateRead::wrap(&v);
                let award = u64::from(!title_only && !reject);
                let transfer = u64::from(!reject);
                let pushed = u64::from(full);
                let post = title_only || award == 1;
                assert_eq!(t.minted_diamond.uint(), 107000 + u32::from(post));
                assert_eq!(
                    t.hacd_bid_burn_238.uint(),
                    OLD_BIDS + u128::from(post) * 72_000_000_000
                );
                assert_eq!(st.get_hacd_bid_burn_238().unwrap(), t.hacd_bid_burn_238);
                if post {
                    let actual = st.diamond_smelt(&z).unwrap().unwrap();
                    assert_eq!(st.latest_diamond().unwrap(), Some(actual.clone()));
                    assert_eq!(actual.average_bid_burn.uint(), 9);
                    assert_eq!(actual.miner_address, if title_only { a } else { u });
                    assert_eq!(actual.bid_fee, Amount::mei(8));
                    if !title_only {
                        assert_eq!(actual.born_height.uint(), H);
                        assert_eq!(actual.born_hash, n.bind().block_hash);
                        holdings(&n, u, &[z]);
                        inscribed(&n, z, 0, &[]);
                    }
                } else {
                    assert_eq!(st.latest_diamond().unwrap(), Some(prior.clone()));
                    assert!(st.diamond(&z).unwrap().is_none());
                }
                assert_eq!(t.diamond_engraved.uint(), pushed);
                assert_eq!(t.dia_insc_push.uint(), pushed);
                assert_eq!(t.dia_insc_live_diamond.uint(), pushed);
                assert_eq!(t.diamond_insc_burn_238.uint(), 0);
                let got = 80 * award + 100 * transfer + 10 * pushed;
                fees(
                    &parent,
                    &n,
                    800 * award + 100 * transfer + 100 * pushed,
                    got,
                );
                values(
                    &n,
                    &[
                        (p, (10000 - 800 * award) * CENT),
                        (a, (100 - transfer) * HAC),
                        (b, (100 - pushed) * HAC),
                        (m, (800 * transfer + got) * CENT),
                    ],
                );
                let read = |who| {
                    vm(
                        &[&payer],
                        &[],
                        12,
                        vec![maincall(
                            [
                                owner(y, who),
                                count(y, pushed as u8),
                                if full { get(y, 0, b"ok") } else { vec![] },
                                bc![END],
                            ]
                            .concat(),
                        )],
                    )
                };
                run(
                    &c,
                    &n,
                    &[read(if reject { b } else { a })],
                    "throwabort(652)",
                );
                run(&c, &n, &[read(if reject { a } else { b })], "");
                if full {
                    controls(&c, &n, y, &recipient);
                } else if reject {
                    // A is still the owner on the original parent.
                    let end = run(&c, &n, &[faulty()], "");
                    inscribed(&end, y, H, &[entry(1, b"ok")]);
                } else {
                    let end = run(&c, &n, &[stamp()], "");
                    inscribed(&end, y, H + 1, &[entry(1, b"ok")]);
                }
            });
        }
    }
    finish();
}
