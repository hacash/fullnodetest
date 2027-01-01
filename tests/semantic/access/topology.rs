//! Test both the full diagnostic tree and the signed candidate. Eligible
//! pairs have one legal business fixture per slot except where signer
//! constraints forbid it. A pair classification never predicts arbitrary
//! balance-dependent effects.
use super::*;
use base::action::{ActScope, ActionConf, ActionWire, ExecFrom};
use field::{AssetSmelt, Decode, SatoshiAuto, WireAmount};
use protocol::{
    guard::Message,
    level::{precheck_tx_actions, topology_facts},
    mainnet::{asset::AssetCreate, hacd::HacdMint, inscription::*},
    transfer::*,
};
use std::collections::{BTreeMap, BTreeSet};
use vmwire::rt::{Bytecode, ContractEdit};
const GEMS: [[u8; 6]; 6] = [
    *b"WTYUIA", *b"HXVMEK", *b"BSZNWT", *b"YUIAHX", *b"VMEKBS", *b"ZNWTYU",
];
fn gem(i: u8) -> DiamondName {
    GEMS[i as usize].into()
}
fn batch(i: u8) -> DiamondNameListMax200 {
    DiamondNameListMax200::from(vec![gem(i)]).unwrap()
}
fn channel(i: u8) -> field::ChannelId {
    [i + 1; 16].into()
}
fn declared(b: &Book, k: u16, i: u8) -> Act {
    let src = AddrOrPtr::Addr(b.bb);
    let dst = AddrOrPtr::Addr(b.cc);
    let cost = |n| Amount::coin(n, 246);
    let text = || BytesW1::from(b"typed".to_vec()).unwrap();
    match k {
        1 | 10..=14 | 17..=19 => hosts::action(b, k),
        2 => channel_open(channel(i + 2), b.aa, 1, b.bb, 1),
        3 => channel_close(channel(i)),
        4 => {
            let row = include_str!("../../../fullnode-tests/tests/fixtures/diamond_windows.tsv")
                .lines()
                .find(|l| l.starts_with("40001\t"))
                .unwrap();
            let raw = hex::decode(row.split('\t').nth(3).unwrap()).unwrap();
            Act::HacdMint(
                HacdMint::decode(&raw, mainnet::params::address_policy().context())
                    .unwrap()
                    .0,
            )
        }
        5 => Act::TransferHacdSingleTo(TransferHacdSingleTo::new(gem(i), dst)),
        6 => Act::TransferHacdFromTo(TransferHacdFromTo::new(src, dst, batch(i + 2))),
        7 => Act::TransferHacdTo(TransferHacdTo::new(dst, batch(i))),
        8 => Act::TransferHacdFrom(TransferHacdFrom::new(src, batch(i + 2))),
        16 => Act::AssetCreate(AssetCreate {
            metadata: AssetSmelt {
                serial: fold(1101 + i as u64),
                issuer: b.aa,
                supply: fold(100),
                decimal: 2u8.into(),
                ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
                name: BytesW1::from(b"Token".to_vec()).unwrap(),
            },
            protocol_cost: Amount::small(8, 248),
        }),
        22 | 23 => cond(
            if i == 0 { &b.a } else { &b.b },
            if k == 22 { 1 } else { 2 },
        ),
        25 => s11(pay(b.cc, zhu(2))),
        26 => branch(interval(H0, H0), pay(b.cc, zhu(3)), pay(b.cc, zhu(5))),
        32 => Act::HacdInscPush(HacdInscPush {
            diamonds: batch(i),
            protocol_cost: WireAmount::from_amount(Amount::default()),
            engraved_type: 1u8.into(),
            engraved_content: text(),
        }),
        33 => Act::HacdInscClean(HacdInscClean {
            diamonds: batch(i),
            protocol_cost: cost(1000),
        }),
        34 => Act::HacdInscEdit(HacdInscEdit {
            diamond: gem(i),
            index: 0u8.into(),
            protocol_cost: cost(10),
            engraved_type: 1u8.into(),
            engraved_content: BytesW1::from(b"edited".to_vec()).unwrap(),
        }),
        35 => Act::HacdInscMove(HacdInscMove {
            from_diamond: gem(i),
            to_diamond: gem(i + 4),
            index: 0u8.into(),
            protocol_cost: cost(20),
        }),
        36 => Act::HacdInscDrop(HacdInscDrop {
            diamond: gem(i),
            index: 0u8.into(),
            protocol_cost: cost(20),
        }),
        40 => deploy(55 + i as u32, &common::image(vec![hook(2, op![P0, RET])])),
        41 => Act::ContractUpdate(vmwire::contract::ContractUpdate {
            protocol_cost: Amount::mei(10),
            address: contract_id(b.aa, 49).to_addr(),
            marks: Default::default(),
            edit: ContractEdit {
                new_revision: 1u16.into(),
                userfuncs: ContractUserFuncList::from(vec![fun(10, op![P0, RET])]).unwrap(),
                ..Default::default()
            },
        }),
        44 => maincall(op![P0, RET]),
        46 => proof(op![PU8, i, POP, P0, RET]).1,
        1025 => Act::Message(Message::new(text())),
        1026 => blob(2),
        1041 => allow(&[0]),
        1042 => interval(H0, H0),
        1043 => floor(b.aa, zhu(1), 0),
        1044 => require(&[b.cc]),
        _ => {
            let mut raw = k.to_be_bytes().to_vec();
            raw.extend(hosts::io(b, k).0);
            let (a, n) = Act::decode(&raw, mainnet::params::address_policy().context()).unwrap();
            assert_eq!(n, raw.len());
            assert_eq!(a.encode(), raw);
            a
        }
    }
}
fn prepared(b: &Book, g: &Gate) -> Snap {
    let mut p = title(&b.parent(H0 - 202), b.aa, &GEMS);
    for address in [b.aa, b.bb] {
        let mut pos = bal(&p, address);
        pos.hacash = Amount::mei(500);
        pos.satoshi = SatoshiAuto::from_satoshi(&9u64.into()).unwrap();
        p = put(&p, address, pos)
    }
    p = add_asset(&p, 1025, b.ww, 30, &[(b.aa, 15), (b.bb, 15)]);
    let mut actions = vec![deploy(49, &common::image(vec![hook(2, op![P0, RET])]))];
    for slot in 0..2 {
        actions.push(channel_open(channel(slot), b.aa, 1, b.bb, 1));
        actions.push(declared(b, 32, slot));
        actions.push(Act::TransferHacdTo(TransferHacdTo::new(
            b.bb.into(),
            batch(slot + 2),
        )));
    }
    let tx = signed(3, &[&b.a, &b.b], &[], zhu(100_000), 99, NOW - 1000, actions);
    let next = b.chain.block(&p, &[tx]).unwrap();
    g.bind(&advance(&next, H0))
}

fn scope(tag: &str) -> ActScope {
    match tag {
        "CALL" => ActScope::CALL,
        "TOP" => ActScope::TOP,
        "GUARD" => ActScope::GUARD,
        "AST" => ActScope::AST,
        "TOP_ONLY" => ActScope::TOP_ONLY,
        "TOP_UNIQUE" => ActScope::TOP_UNIQUE,
        "TOP_ONLY_CAN_WITH_GUARD" => ActScope::TOP_ONLY_CAN_WITH_GUARD,
        "TOP_GUARD_UNIQUE" => ActScope::TOP_GUARD_UNIQUE,
        "CALL_ONLY" => ActScope::CALL_ONLY,
        _ => panic!("{tag}"),
    }
}
fn registry(b: &Book) -> BTreeMap<u16, [Act; 2]> {
    let mut items = BTreeMap::new();
    for r in table(include_str!("../../../semantics/catalog/actions.tsv")) {
        let k = r[0].parse().unwrap();
        let a = [declared(b, k, 0), declared(b, k, 1)];
        for item in &a {
            assert_eq!(item.kind(), k);
            assert_eq!(item.scope(), scope(r[4]));
            assert_eq!(item.min_tx_type().to_string(), r[3]);
            for (i, origin) in [ExecFrom::Top, ExecFrom::Ast, ExecFrom::Call]
                .into_iter()
                .enumerate()
            {
                assert_eq!(item.scope().allows(origin), r[5 + i] == "1")
            }
            let raw = item.encode();
            assert_eq!(raw[..2], k.to_be_bytes());
            let (decoded, n) =
                Act::decode(&raw, mainnet::params::address_policy().context()).unwrap();
            assert_eq!(n, raw.len());
            assert_eq!(decoded.encode(), raw);
        }
        assert!(items.insert(k, a).is_none());
    }
    assert_eq!(items.len(), 61);
    items
}
#[test]
fn wire_inventories() {
    use vmwire::catalog::standard;
    let b = Book::new();
    let keys = registry(&b);
    for (&k, acts) in &keys {
        let a = &acts[0];
        verify(&format!("KIND.{k}"), "CONFIG", || {
            note(format!(
                "{} {:?} min {}",
                a.name(),
                a.scope(),
                a.min_tx_type()
            ));
            let flags = mainnet::params::flags_at(H0).0;
            for ty in 1..=3 {
                let top = topology_facts(ty, &[a.clone(), pay(b.cc, zhu(1))], Some(flags), 6, 200);
                let nested = topology_facts(3, &[s11(a.clone())], Some(flags), 6, 200);
                assert_eq!(
                    top.action_notes.is_empty(),
                    a.scope().allows(ExecFrom::Top) && ty >= a.min_tx_type()
                );
                assert_eq!(
                    nested
                        .findings
                        .iter()
                        .any(|x| x.contains("not allowed from AST")),
                    !a.scope().allows(ExecFrom::Ast)
                )
            }
        })
    }
    let mut names = BTreeMap::new();
    for r in table(include_str!("../../../semantics/catalog/opcodes.tsv")) {
        let byte = u8::from_str_radix(&r[0][2..], 16).unwrap();
        assert!(names.insert(byte, r[1]).is_none())
    }
    assert_eq!(names.len(), 190);
    for byte in 0u8..=255 {
        verify(&format!("OPCODE.{byte:02x}"), "CONFIG", || {
            let decoded = Bytecode::try_from_u8(byte).ok().map(|x| format!("{x:?}"));
            assert_eq!(decoded.as_deref(), names.get(&byte).copied());
            note(decoded.as_deref().unwrap_or("unassigned"))
        })
    }
    let mut hosts = BTreeSet::new();
    for r in table(include_str!("../../../semantics/catalog/hosts.tsv")) {
        let k = r[0].parse().unwrap();
        assert!(hosts.insert(k));
        verify(&format!("ABI.{k}"), "CONFIG", || {
            let h = standard::binding(k).unwrap();
            assert_eq!(h.row.kind(), k);
            assert_eq!(names[&h.row.family], r[1]);
            assert_eq!(h.row.id, u8::from_str_radix(&r[2][2..], 16).unwrap());
            assert_eq!(h.row.name, r[3]);
            assert_eq!(h.source_name, r[4]);
            assert_eq!(h.source_arity.to_string(), r[5]);
            assert_eq!(format!("{:?}", h.row.ret), r[6]);
            note(format!("{h:?}"))
        })
    }
    assert_eq!(hosts.len(), 39);
    assert_eq!(hosts.len(), standard::HOSTS.len());
    assert_eq!(
        hosts,
        keys.iter()
            .filter_map(|(&k, v)| v[0].scope().allow_call.then_some(k))
            .collect()
    );
    finish()
}
fn check_pair(b: &Book, g: &Gate, parent: &Snap, mut acts: Vec<Act>, min: u8, expected: &str) {
    let kinds = acts.iter().map(|a| a.kind()).collect::<Vec<_>>();
    assert_eq!(min, acts.iter().map(|a| a.min_tx_type()).max().unwrap());
    let flags = mainnet::params::flags_at(H0).0;
    let diag = topology_facts(3, &acts, Some(flags), 6, 200);
    let fragment = match expected {
        "NO_HOST_ONLY" => "not allowed from TOP",
        "NO_SOLO" => "only top action",
        "NO_UNIQUE" => "must be unique",
        "NO_UPDATE" => "can only combine with guard",
        "NO_ALL_GUARDS" => "all GUARD",
        "SHAPE_ONLY" => "",
        _ => panic!("unexpected rule {expected}"),
    };
    let permitted = fragment.is_empty();
    note(format!("{expected} {:?}", diag.findings));
    if permitted {
        assert!(diag.findings.is_empty())
    } else {
        assert!(diag.findings.iter().any(|msg| msg.contains(fragment)))
    }
    for ty in 1..=3 {
        let decision = precheck_tx_actions(ty, &acts, flags, 6, 200);
        assert_eq!(decision.is_ok(), ty >= min && permitted);
    }
    let close = kinds.contains(&3);
    let ty = if close && min <= 2 { 2 } else { 3 };
    let inherent = kinds
        .iter()
        .any(|k| matches!(k, 2 | 6 | 8 | 11 | 12 | 13 | 14 | 18 | 19));
    let mut with_extra = kinds.contains(&1044);
    if with_extra && close {
        let pos = kinds.iter().position(|k| *k == 1044).unwrap();
        acts[pos] = require(&[b.bb]);
        with_extra = false;
    }
    let submit = |actions: Vec<Act>, second: bool| {
        let mut signers = vec![&b.a];
        if second {
            signers.push(&b.b)
        }
        if with_extra {
            signers.push(&b.c)
        }
        let tx = signed(
            ty,
            &signers,
            &[],
            zhu(100_000),
            if ty == 3 { 99 } else { 0 },
            V - 3,
            actions,
        );
        let product = g.admit(&b.chain, parent, &g.build(b.mm, &[tx.clone()]));
        if let Ok(ref p) = product {
            assert_eq!(index(&p.snapshot, &tx), Some(H0))
        }
        product
    };
    let missing = ty == 3 && close && !inherent && !kinds.contains(&1044);
    let product = submit(acts.clone(), inherent || close && !missing);
    if !permitted {
        // The type-3 signer pass precedes the generic tree pass. Both
        // violations must be diagnosed in the isolated tree, but the signed
        // candidate must stop at the earlier duplicate declaration.
        if kinds == [1044, 1044] {
            assert!(diag.findings[0].contains("all GUARD"));
            failure(
                product,
                "RequiredSigners must be TOP_GUARD_UNIQUE (duplicate found)",
            );
        } else {
            failure(product, &diag.findings[0]);
        }
    } else if missing {
        failure(product, "sign");
        acts.push(require(&[b.bb]));
        note("Two top actions pass shape. Stored bill signer B needs a third action for type 3.");
        submit(acts, true).unwrap();
    } else {
        product.unwrap();
    }
}
#[test]
fn ordered_action_pairs() {
    let b = Book::new();
    let gate = Gate::new(b.mm, H0, V - 302, V - 2, V);
    let parent = prepared(&b, &gate);
    let items = registry(&b);
    let mut seen = BTreeSet::new();
    for r in table(include_str!("../../../semantics/catalog/top-pairs.tsv")) {
        let k = r[0].parse::<u16>().unwrap();
        let m = r[2].parse::<u16>().unwrap();
        assert!(seen.insert((k, m)));
        verify(&format!("PAIR.{k}.{m}"), "BLOCK", || {
            check_pair(
                &b,
                &gate,
                &parent,
                vec![items[&k][0].clone(), items[&m][1].clone()],
                r[4].parse().unwrap(),
                r[5],
            );
        })
    }
    assert_eq!(seen.len(), 3721);
    finish()
}
