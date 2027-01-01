use super::*;
use base::corestate::{
    balance_key, diamond_key, diamond_name_key, diamond_owned_key, diamond_smelt_key,
    latest_diamond_key,
};
use field::{
    BlockHeight, BytesW4, DiamondInscript, DiamondName, DiamondNameListMax200, DiamondNumber,
    DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt, DiamondSto, Hash, Inscripts, Uint2,
    WireAmount,
};
use protocol::{
    mainnet::inscription::{HacdInscClean, HacdInscDrop, HacdInscPush},
    transfer::TransferHacdSingleTo,
};

const H: u64 = 1_000_000;
fn name(n: u32) -> DiamondName {
    let mut bytes = *b"WWWWWW";
    bytes[0] = b"WTYUI"[n as usize];
    DiamondName::from(bytes)
}
fn names(numbers: &[u32]) -> String {
    numbers.iter().map(|&n| name(n).to_readable()).collect()
}
fn x() -> DiamondNameListMax200 {
    DiamondNameListMax200::from(vec![name(1)]).unwrap()
}
fn entry(c: u8) -> DiamondInscript {
    DiamondInscript {
        engraved_type: Uint1::from(1),
        content: BytesW1::from(vec![c]).unwrap(),
    }
}
fn primary(a: Address, h: u64, c: Option<u8>) -> DiamondSto {
    DiamondSto {
        status: Uint1::from(1),
        address: a,
        prev_engraved_height: BlockHeight::from(h),
        inscripts: Inscripts::from(c.into_iter().map(entry).collect::<Vec<_>>()).unwrap(),
    }
}
fn seed(f: &Fixture, b_cash: u64) -> Snap {
    // Only the four earlier normal diamond rights and birth indices are
    // assumed. The p inscription is a separate signed Type 2 block.
    let parent = f.opening(H - 200, 13 * HAC, b_cash);
    let mut edit = parent.fork();
    for (owner, ids) in [(addr(&f.a), vec![1, 2, 3]), (addr(&f.b), vec![4])] {
        let mut b = balance(&parent, owner);
        b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(ids.len() as u32));
        edit.set(&balance_key(&owner), b.encode());
        let list = DiamondOwnedForm {
            names: BytesW4::from(names(&ids).into_bytes()).unwrap(),
        };
        edit.set(&diamond_owned_key(&owner), list.encode());
        for n in ids {
            let birth = DiamondSmelt {
                diamond: name(n),
                number: DiamondNumber::from(n),
                born_height: BlockHeight::from(u64::from(n) * 5),
                miner_address: owner,
                bid_fee: Amount::mei(10),
                average_bid_burn: Uint2::from(10),
                born_hash: Hash::from([0x24; 32]),
                life_gene: Hash::from([0x54; 32]),
                ..Default::default()
            };
            edit.set(&diamond_key(&name(n)), primary(owner, 0, None).encode());
            edit.set(&diamond_name_key(birth.number), name(n).encode());
            edit.set(&diamond_smelt_key(&name(n)), birth.encode());
            if n == 4 {
                edit.set(&latest_diamond_key(), birth.encode())
            }
        }
    }
    let sums = MintTotal {
        minted_diamond: DiamondNumber::from(4),
        ..Default::default()
    };
    edit.set(MintStateRead::TOTAL_KEY, sums.encode());
    let start = edit.freeze().unwrap().0;
    let prior = f.records(
        &start,
        &[tx(&[&f.a], 10, vec![push(b'p')])],
        None,
        addr(&account("cross earlier miner")),
        &[HAC / 10],
        0,
    );
    advance(&prior, H)
}
fn push(c: u8) -> Act {
    Act::HacdInscPush(HacdInscPush {
        diamonds: x(),
        protocol_cost: WireAmount::from_amount(Amount::zero()),
        engraved_type: Uint1::from(1),
        engraved_content: BytesW1::from(vec![c]).unwrap(),
    })
}
fn clean() -> Act {
    Act::HacdInscClean(HacdInscClean {
        diamonds: x(),
        protocol_cost: Amount::mei(10),
    })
}
fn drop_one() -> Act {
    Act::HacdInscDrop(HacdInscDrop {
        diamond: name(1),
        index: Uint1::from(0),
        protocol_cost: Amount::coin(2, 247),
    })
}
fn transfer(b: Address) -> Act {
    Act::TransferHacdSingleTo(TransferHacdSingleTo::new(name(1), b.into()))
}

fn rights(
    f: &Fixture,
    opening: &Snap,
    out: &Snap,
    moved: bool,
    h: u64,
    item: Option<u8>,
    cost: u64,
) {
    let [a, b, _, _] = f.roles();
    let r = reader(out);
    let v = MintStateRead::wrap(&r);
    let groups = if moved {
        [(a, vec![3, 2]), (b, vec![4, 1])]
    } else {
        [(a, vec![1, 2, 3]), (b, vec![4])]
    };
    for (owner, ids) in groups {
        let list = v.diamond_owned(&owner).unwrap().unwrap();
        assert_eq!(list.readable(), names(&ids));
        assert_eq!(balance(out, owner).diamond.uint(), ids.len() as u64);
        for n in ids {
            let expected = if n == 1 {
                primary(owner, h, item)
            } else {
                primary(owner, 0, None)
            };
            assert_eq!(v.diamond(&name(n)).unwrap(), Some(expected));
            assert_eq!(
                v.diamond_name(DiamondNumber::from(n)).unwrap(),
                Some(name(n))
            );
            let k = diamond_smelt_key(&name(n));
            assert_eq!(out.get(&k).unwrap(), opening.get(&k).unwrap());
            let d = v.diamond_smelt(&name(n)).unwrap().unwrap();
            assert_eq!((d.number.uint(), d.average_bid_burn.uint()), (n, 10));
        }
    }
    assert_eq!(
        opening.get(&latest_diamond_key()).unwrap(),
        out.get(&latest_diamond_key()).unwrap()
    );
    let count = 1 + u64::from(item == Some(b'n'));
    let want = MintTotal {
        minted_diamond: DiamondNumber::from(4),
        diamond_engraved: Uint8::from(count),
        diamond_insc_burn_238: Uint12::from(cost as u128 * 100),
        dia_insc_push: Uint8::from(count),
        dia_insc_clean: Uint8::from(u64::from(cost == 10 * HAC)),
        dia_insc_drop: Uint8::from(u64::from(moved)),
        dia_insc_live_diamond: Uint8::from(u64::from(item.is_some())),
        ..Default::default()
    };
    assert_eq!(totals(out), want);
}

fn one(f: &Fixture, i: usize) {
    let [a, b, _, _] = f.roles();
    let left = if i == 8 { 11 * HAC } else { 3 * HAC };
    let p = seed(f, left);
    let start = [12 * HAC, left, 0, 10 * HAC];
    f.cash(&p, start);
    rights(f, &p, &p, false, H - 200, Some(b'p'), 0);
    let first = match i {
        1 | 4 => vec![clean(), transfer(b)],
        2 | 3 => vec![drop_one(), transfer(b)],
        5 => vec![transfer(b), clean()],
        6 => vec![clean(), push(b'n'), transfer(b)],
        7 | 8 => vec![transfer(b)],
        _ => unreachable!(),
    };
    let people = if i == 5 { vec![&f.a, &f.b] } else { vec![&f.a] };
    let mut txs = vec![tx(&people, 11, first)];
    if matches!(i, 1 | 2 | 7 | 8) {
        let mut ops = vec![];
        if i >= 7 {
            ops.push(clean());
        }
        ops.push(push(b'n'));
        txs.push(tx(&[&f.b], 12, ops));
    }
    let accepted = matches!(i, 1 | 3 | 4 | 6 | 8);
    let amount = if i == 3 {
        HAC / 5
    } else if accepted {
        10 * HAC
    } else {
        0
    };
    let (out, when, text) = if accepted {
        let fees: &[u64] = match i {
            1 => &[HAC / 10, HAC / 10],
            8 => &[HAC, HAC / 10],
            _ => &[HAC / 10],
        };
        let out = f.accept(&p, &txs, fees, amount);
        let want = match i {
            1 => [HAC, 2 * HAC, 0, 18 * HAC + HAC / 5],
            3 => [10 * HAC + 4 * HAC / 5, 3 * HAC, 0, 18 * HAC + HAC / 10],
            4 | 6 => [HAC, 3 * HAC, 0, 18 * HAC + HAC / 10],
            8 => [11 * HAC, 0, 0, 19 * HAC + HAC / 10],
            _ => unreachable!(),
        };
        f.cash(&out, want);
        let text = matches!(i, 1 | 6 | 8).then_some(b'n');
        (out, if i == 4 { 0 } else { H }, text)
    } else {
        f.reject(
            &p,
            &txs,
            match i {
                2 => "cooldown",
                5 => "does not belong to address",
                7 => "insufficient",
                _ => unreachable!(),
            },
        );
        f.cash(&p, start);
        (p.clone(), H - 200, Some(b'p'))
    };
    rights(f, &p, &out, accepted, when, text, amount);
    if i == 3 || i == 4 {
        let append = tx(&[&f.b], 13, vec![push(b'n')]);
        if i == 3 {
            f.reject(
                &advance(&out, H + 199),
                std::slice::from_ref(&append),
                "cooldown",
            );
        }
        let height = H + if i == 3 { 200 } else { 1 };
        let tip = f.accept(&advance(&out, height), &[append], &[HAC / 10], 0);
        f.cash(&tip, [zbal(&out, a), 2 * HAC, 0, 26 * HAC + HAC / 5]);
        rights(f, &p, &tip, true, height, Some(b'n'), amount);
    }
    if i == 6 {
        let too_early = tx(&[&f.b], 14, vec![push(b'r')]);
        f.reject(&out, &[too_early], "cooldown")
    }
    let mut check = String::new();
    let groups = if accepted {
        [(a, vec![3, 2]), (b, vec![4, 1])]
    } else {
        [(a, vec![1, 2, 3]), (b, vec![4])]
    };
    for (who, ids) in groups {
        check += &format!(
            "assert balance_fungible({},u64_to_fold64(3)) == {}\n",
            who.to_readable(),
            ids.len()
        );
        for n in ids {
            check += &format!(
                "assert hacd_owner_addrs(0x01 ++ \"{}\") == ({} as bytes)\n",
                name(n).to_readable(),
                who.to_readable()
            );
        }
    }
    let diamond = name(1).to_readable();
    check += &format!(
        "assert hacd_insc_num(\"{diamond}\") == {}\n",
        u8::from(text.is_some())
    );
    if let Some(c) = text {
        check += &format!(
            "assert hacd_insc_get(\"{diamond}\",0 as u8) == \"{}\"\n",
            char::from(c)
        );
    }
    f.read(&out, &check);
}

#[test]
fn signed_cross_y() {
    let f = Fixture::new();
    for i in 1..=8 {
        s::verify(&format!("CONTROL.CROSS.Y{i}"), "BLOCK", || one(&f, i));
    }
    finish()
}
