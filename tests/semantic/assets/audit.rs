//! Independent BASE accounting. Prices are evaluated at u232 and rounded
//! once at u238. Every transaction is checked against its own signed payment,
//! including exact refund, charge owner and burn category.
use super::*;
use base::types::TxProtocol;
use engine::receipts::BlockReceipts;
use protocol::receipt::{BURN_GAS_FEE_KIND, BURN_LEGACY_FEE_KIND};

const BUDGET: [u64; 100] = [
    0, 147, 157, 169, 180, 193, 207, 221, 237, 253, 271, 290, 310, 332, 355, 380, 407, 435, 466,
    499, 534, 571, 611, 654, 699, 748, 801, 857, 917, 981, 1050, 1124, 1202, 1286, 1376, 1473,
    1576, 1686, 1804, 1931, 2066, 2211, 2365, 2531, 2708, 2898, 3101, 3318, 3550, 3799, 4065, 4349,
    4654, 4979, 5328, 5701, 6100, 6527, 6984, 7473, 7996, 8556, 9155, 9796, 10481, 11215, 12000,
    12840, 13739, 14701, 15730, 16831, 18009, 19270, 20619, 22062, 23607, 25259, 27027, 28919,
    30944, 33110, 35428, 37908, 40561, 43401, 46439, 49689, 53168, 56889, 60872, 65133, 69692,
    74571, 79791, 85376, 91352, 97747, 104589, 111911,
];
pub fn base_bill(miner: Address, par: &Snap, out: &Snap, txs: &[Tx], r: &BlockReceipts) {
    assert_eq!(txs.len() + 1, r.transactions.len());
    let cb = &r.transactions[0];
    assert_eq!((cb.gas_used, cb.gas_charged), (0, 0));
    assert!(matches!(events(&r.transactions[..1]).as_slice(),
        [EventData::Reward{receiver,amount}] if *receiver==miner&&amount==&Amount::mei(reward(out.bind().height))));
    let (mut fees, mut income, mut gases) = (0, 0, 0);
    for (i, t) in txs.iter().enumerate() {
        let row = &r.transactions[i + 1];
        assert!((0..=row.gas_used).contains(&row.gas_charged));
        let signed = t.tx();
        let payer = signed.main();
        let ty = signed.ty();
        let pay = units(signed.fee(), 238);
        let discounted=ty!=3&&signed.fee().unit()>1&&signed.actions().iter().any(|act|match act{
            Act::HacdMint(m)=>m.d.number.uint()>30000,
            _=>matches!(u16::from_be_bytes(act.encode()[..2].try_into().unwrap()),17..=19|32..=36)
        });
        let got = if discounted { pay / 10 } else { pay };
        let budget = if ty == 3 {
            BUDGET[usize::from(signed.gas_max_byte().unwrap().min(99))]
        } else {
            0
        };
        assert!(row.gas_used as u64 <= budget);
        let size = t.bytes().len() as u128;
        let ideal = units(signed.fee(), 232).max(50_000_000_000 * size);
        let price = |gas: u64| (u128::from(gas) * ideal).div_ceil(1_000_000 * size);
        let pre = price(budget);
        let charged = price(row.gas_charged as u64);
        let mut seen = [0; 4];
        for e in events(std::slice::from_ref(row)) {
            match e {
                EventData::Fee {
                    payer: a,
                    paid,
                    received,
                } => {
                    assert_eq!((a, paid), (payer, signed.fee().clone()));
                    assert_eq!(units(&received, 238), got);
                    seen[0] += 1;
                }
                EventData::GasFee {
                    payer: a,
                    escrow,
                    refund,
                    burned,
                } => {
                    assert_eq!(
                        (
                            a,
                            units(&escrow, 238),
                            units(&refund, 238),
                            units(&burned, 238)
                        ),
                        (payer, pre, pre - charged, charged)
                    );
                    seen[1] += 1;
                }
                EventData::Burn {
                    owner,
                    asset: base::TransferAsset::Hac(v),
                    kind: BURN_GAS_FEE_KIND,
                } => {
                    assert_eq!((owner, units(&v, 238)), (payer, charged));
                    seen[2] += 1;
                }
                EventData::Burn {
                    owner,
                    asset: base::TransferAsset::Hac(v),
                    kind: BURN_LEGACY_FEE_KIND,
                } => {
                    assert_eq!((owner, units(&v, 238)), (payer, pay - got));
                    seen[3] += 1;
                }
                _ => {}
            }
        }
        assert_eq!(
            seen,
            [
                1,
                u32::from(pre != 0),
                u32::from(charged != 0),
                u32::from(got != pay)
            ]
        );
        fees += pay;
        income += got;
        gases += charged;
    }
    let credits = r
        .block_events
        .iter()
        .map(|e| EventData::decode(e, mainnet::params::address_policy().context()).unwrap())
        .collect::<Vec<_>>();
    if income == 0 {
        assert!(credits.is_empty())
    } else {
        assert!(
            matches!(credits.as_slice(),[EventData::FeeCredit{receiver,amount}] if *receiver==miner&&units(amount,238)==income)
        )
    }
    let a = counters(par);
    let b = counters(out);
    assert_eq!(
        b.tx_fee_pay_total_238.uint() - a.tx_fee_pay_total_238.uint(),
        fees
    );
    assert_eq!(
        b.tx_fee_got_total_238.uint() - a.tx_fee_got_total_238.uint(),
        income
    );
    assert_eq!(
        b.tx_fee_burn90_238.uint() - a.tx_fee_burn90_238.uint(),
        fees - income
    );
    assert_eq!(
        b.ast_vm_gas_burn_238.uint() - a.ast_vm_gas_burn_238.uint(),
        gases
    );
}

// These pins are over the complete tab-separated prediction bodies, including
// preconditions, ordered steps, hidden work, continuation and open questions.
// Scope and authority are kept with each observation even for conditional rows.
pub fn manifest() -> &'static std::collections::HashMap<&'static str, Vec<&'static str>> {
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for (topic, count, pin) in [
            (
                "CHN",
                32,
                "9b821dfde80263e363eece2f16a36e267380f3775b27794e45f872990624d2b7",
            ),
            (
                "ASSET",
                32,
                "8d5de607d0da125314ad7dbfdc41c31a20eec05dfea299debe697f5e314c887e",
            ),
            (
                "DIA",
                32,
                "3c207ca9fb8b2bc75eadf16a8152f4b98a27f897515d17ff4f310fbacefee5ee",
            ),
            (
                "INS",
                32,
                "95e8eb4469d36584fec73c1632047f7b62d7ca7b49f6ce40bc035a1d71fe85a6",
            ),
            (
                "FRC",
                72,
                "28e6d15441455b2ee1f7eed2fbf701f95abfbba50266c39d7564d5bfde1f662b",
            ),
            (
                "HLD",
                64,
                "490687aee83e7f787f0b045819126a60cb2eca05e133934c889c47b4054228fc",
            ),
            (
                "TTL",
                115,
                "de8934606b755a0cb19cfb9359889fc7479ace2b734ee77ba4bdb4a4c1f8c046",
            ),
            (
                "MIX",
                60,
                "fe5ddc7b0b2a85c727aabfb648b83978b90d2ba17f243bb9b184e59086e36438",
            ),
            (
                "NET",
                54,
                "789da7c22ee201ecfc24de42b436bc661ec31a76df7740dbf4f8d4156756ac54",
            ),
            (
                "GAT",
                57,
                "4baaf4fb6735d4a4bc7b55e7f7c11e93056d437905a362519868768cfe065d96",
            ),
            (
                "CLR",
                80,
                "f88efff4e2a5495339d2f8cc56e6ebf5e17cb6826ed6baad1a7f982cfdc2312b",
            ),
            (
                "ATM",
                68,
                "f8817a132c2fc22e0f4abe149459654d8cb44ddbace5636a7dbf1b8613cba09d",
            ),
            (
                "RDM",
                82,
                "3df15afcc21bad702542cff469c66dbcec216a298615b15e58c7d5950df1137f",
            ),
            (
                "DUE",
                80,
                "7193a3e6c49e5c311383ce3abbb17225365b657d6957ae2d119e304f8d01ed97",
            ),
            (
                "RBT",
                80,
                "acda0b6647de28ef6d21c3623d24170de040a05f9ab98995487520baa6c119b9",
            ),
            (
                "STORE",
                42,
                "5615270a2d9b98666625cd26ca3472693d753fdca4ba5866f237524d5398e31b",
            ),
            (
                "LSE",
                56,
                "73f1098113bf17c0396a72c7986630f63708b445128b191bd0c4c09a825bf625",
            ),
            (
                "RXP",
                72,
                "ee8215572d4e4922867613e2212e6493b8025a3ded5754b8eb066a9355254a2b",
            ),
            (
                "VST",
                92,
                "e41da1eb93a3e635b7a787281af6fb54404dfe9af3c1e75ca459e3100af38c88",
            ),
            (
                "BUD",
                58,
                "49bbe14378cd965390578d5a1d232fe5875e62234a84cb18a74a475d221606a9",
            ),
        ] {
            let mut hasher = Sha256::new();
            let rows = cases(topic);
            assert_eq!(rows.len(), count);
            for (index, row) in rows.into_iter().enumerate() {
                assert_eq!(row.len(), 17);
                assert_eq!(serial(row[0]), index + 1);
                hasher.update(row.join("\t").as_bytes());
                hasher.update([b'\n']);
                assert!(map.insert(row[0], row).is_none());
            }
            assert_eq!(
                hex::encode(hasher.finalize()),
                pin,
                "frozen prediction changed for {topic}"
            );
        }
        assert_eq!(map.len(), 1260);
        map
    })
}

// Exact controls for the primary gate predictions. The 729 catalogue rows
// have independent signed blocks. Here the sibling belongs to the same ID.
pub fn gate_control(
    i: usize,
    chain: &Chain,
    parent: &Snap,
    tip: &Snap,
    people: [&Account; 2],
    recipients: [Address; 2],
    first: &Act,
    gas: u8,
    cash: u64,
    budget: &[&str],
) {
    use books::{amount, n};
    let [a, d] = people;
    let [bb, cc] = recipients;
    let [aa, dd] = people.map(addr);
    let key = format!("GAT-{i:03}");
    let row = &manifest()[key.as_str()];
    let expected = row[13];
    let make = |m, d_sign, late| {
        let mut actions = vec![first.clone()];
        if let Some(q) = late {
            actions.push(issuance::floor(bb, 1025, q))
        }
        let signers = if d_sign { vec![a, d] } else { vec![a] };
        tx(3, &signers, zhu(FEE), m, 1, actions)
    };
    let ok = |out: &Snap, used: u64| {
        assert_eq!(
            amount(out, aa, 1025) + amount(out, bb, 1025) + amount(out, cc, 1025),
            100
        );
        assert_eq!(zbal(out, chain.miner), 8 * HAC + FEE);
        assert_eq!(check_fees(parent, out, FEE, FEE, 0), used * PRICE);
    };
    match i {
        13..=24 | 26..=28 | 30 | 32 | 34..=36 => {
            let v = make(26, false, None);
            let (s, rc) = verdict_with_receipts(chain, parent, &[v], "ACCEPT", "");
            let total = n(budget, 7);
            assert_eq!(rc[0].gas_charged, total as i64);
            ok(&s, total);
            let x = n(budget, 2);
            let start = n(budget, 1);
            let route = expected.split_whitespace().last().unwrap();
            assert_eq!(budget[6], route);
            let (to_b, to_c, change, due) = match route {
                "Y" => (x, 1, 0, 0),
                "Z" => (0, 0, 1, 0),
                "YW" | "ZW" => (0, 0, 0, 2),
                _ => unreachable!(),
            };
            assert_eq!(
                (
                    amount(&s, bb, 1025),
                    amount(&s, cc, 1025),
                    zbal(&s, cc),
                    zbal(&s, dd)
                ),
                (start + to_b, to_c, change, due)
            );
        }
        37..=45 => {
            let passing = row[8] == "REJECT";
            let balance = if passing { cash + 1 } else { cash - 1 };
            let par = fund(parent, aa, balance);
            let q = decide(
                chain,
                &par,
                &[make(gas, false, None)],
                if passing { "ACCEPT" } else { "REJECT" },
                // The exact reserve leaves the Z payment unfunded. The
                // selected fallback then exceeds the remaining gas.
                if i == 45 {
                    "gas has run out"
                } else {
                    "insufficient"
                },
            );
            if passing {
                ok(&q, n(budget, 7))
            }
        }
        46..=52 => {
            if row[8] == "ACCEPT" {
                let floor = amount(tip, bb, 1025) + 1;
                assert_eq!(books::counts(expected), vec![floor]);
                decide(
                    chain,
                    parent,
                    &[make(gas, false, Some(floor))],
                    "REJECT",
                    "floor",
                );
            } else {
                let q = decide(chain, parent, &[make(gas, false, None)], "ACCEPT", "");
                ok(&q, n(budget, 7));
            }
        }
        53..=55 => {
            let z = match i {
                53 => 0,
                54 => 2,
                _ => 4,
            };
            assert_eq!(zbal(tip, dd), z);
            let sponsor = account("GAT read D");
            let s = fund(tip, addr(&sponsor), HAC);
            let read = |v| {
                tx(
                    2,
                    &[&sponsor, d],
                    zhu(FEE),
                    0,
                    76,
                    vec![Act::TransferHacFrom(
                        protocol::transfer::TransferHacFrom::new(dd.into(), zhu(v)),
                    )],
                )
            };
            decide(chain, &s, &[read(z + 1)], "REJECT", "insufficient");
            if z > 0 {
                let q = decide(chain, &s, &[read(z)], "ACCEPT", "");
                assert_eq!(zbal(&q, dd), 0);
            }
        }
        56 | 57 => {
            let add = i == 56;
            let q = decide(
                chain,
                parent,
                &[make(gas, add, None)],
                if add { "ACCEPT" } else { "REJECT" },
                "sign",
            );
            if add {
                ok(&q, n(budget, 7));
                assert_eq!(zbal(&q, dd), 9);
            }
        }
        _ => {
            assert_eq!(
                books::counts(expected),
                vec![amount(tip, bb, 1025) + 1, amount(tip, cc, 1025)]
            );
        }
    }
}

pub fn double_quote(
    c: &Chain,
    parent: &Snap,
    pair: &[Tx],
    p: &Account,
    b: ContractAddress,
    recipient: Address,
) {
    assert_eq!(pair.len(), 2);
    let second = signed(
        3,
        &[p],
        &[addr(p), b.to_addr()],
        zhu(FEE),
        99,
        NOW - 2,
        pair[1].tx().actions().to_vec(),
    );
    assert_ne!(pair[1].id(), second.id());
    let seq = vec![pair[0].clone(), pair[1].clone(), second];
    let (out, rc) = verdict_with_receipts(c, parent, &seq, "ACCEPT", "");
    assert_eq!(zbal(&out, recipient), 6);
    assert_eq!(books::amount(&out, b.to_addr(), 1025), 6);
    status(&out, b, &[("k", Value::U64(3))]);
    for idx in 1..=2 {
        let report = meter::trace(c, parent, &seq, idx);
        assert_eq!(report.frames[1].returned, Some(Value::U64(3)));
        assert_eq!(rc[idx].gas_used, report.used());
    }
    note("NET-002 second signed withdrawal rereads 3 zhu. C gets 6 and the quote remains 3.");
}

/// A successor names both an operation and its declared result. Bind the
/// operation to a unique edge from the actual target before comparing them.
pub fn atomic_successors(row: &[&str]) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut matched = vec![];
    for primary in manifest()
        .values()
        .filter(|p| p[0].starts_with("ATM-") && p[15].split(',').next() == Some(row[0]))
    {
        let op = primary[13].split_whitespace().next().unwrap();
        let mut edges = include_str!("../../../semantics/hvm/atomic-edges.tsv")
            .lines()
            .skip(1)
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .filter(|e| e[1] == row[3] && e[2] == op);
        let next = edges.next().unwrap();
        assert!(edges.next().is_none());
        assert!(primary[13].starts_with(&format!("{} gives {} at {},", op, next[13], next[3])));
        matched.push((primary[0], next));
    }
    matched.sort_by_key(|v| v.0);
    matched
}
