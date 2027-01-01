//! Reprice an original published block from signed inputs. This check
//! deliberately avoids the execution price object and amount conversions.
//! The first hundred caps are floor(138 * (107/100)^m), except m=0.
use base::types::{Transaction, TxProtocol};
use engine::receipts::{BlockReceipts, FEE, GAS, GAS_FEE};
use field::{Amount, Encode};
use protocol::receipt::EventData;
const LIMIT: [u64; 100] = [
    0, 147, 157, 169, 180, 193, 207, 221, 237, 253, 271, 290, 310, 332, 355, 380, 407, 435, 466,
    499, 534, 571, 611, 654, 699, 748, 801, 857, 917, 981, 1050, 1124, 1202, 1286, 1376, 1473,
    1576, 1686, 1804, 1931, 2066, 2211, 2365, 2531, 2708, 2898, 3101, 3318, 3550, 3799, 4065, 4349,
    4654, 4979, 5328, 5701, 6100, 6527, 6984, 7473, 7996, 8556, 9155, 9796, 10481, 11215, 12000,
    12840, 13739, 14701, 15730, 16831, 18009, 19270, 20619, 22062, 23607, 25259, 27027, 28919,
    30944, 33110, 35428, 37908, 40561, 43401, 46439, 49689, 53168, 56889, 60872, 65133, 69692,
    74571, 79791, 85376, 91352, 97747, 104589, 111911,
];
fn units(a: &Amount, unit: u8) -> u128 {
    let raw = a.encode();
    assert!(raw[1] < 128);
    assert_eq!(raw.len(), raw[1] as usize + 2);
    let n = raw[2..].iter().fold(0u128, |acc, &d| {
        acc.checked_mul(256).unwrap().checked_add(d.into()).unwrap()
    });
    if n == 0 {
        return 0;
    }
    if raw[0] >= unit {
        n.checked_mul(10u128.checked_pow((raw[0] - unit) as u32).unwrap())
            .unwrap()
    } else {
        10u128
            .checked_pow((unit - raw[0]) as u32)
            .map(|v| n / v)
            .unwrap_or(0)
    }
}

pub fn verify(b: &mainnet::BlockRef, raw: &[u8]) -> usize {
    let r = BlockReceipts::decode(raw).unwrap();
    assert_eq!(r.encode(), raw);
    let txs = &b.block().txs;
    assert_eq!(r.block_hash, b.hash());
    assert_eq!(txs.len(), r.transactions.len());
    if ![GAS, FEE, GAS_FEE].iter().all(|g| r.features.any(g)) {
        return 0;
    }
    let policy = mainnet::params::address_policy();
    for (tx, record) in txs.iter().zip(&r.transactions).skip(1) {
        let signed = tx.tx();
        let Transaction::Standard(user) = signed else {
            unreachable!()
        };
        let ty = signed.ty();
        let tier = signed.gas_max_byte().unwrap_or(0).min(99) as usize;
        let limit = if ty == 3 { LIMIT[tier] } else { 0 };
        assert!((0..=limit as i64).contains(&record.gas_used));
        assert!((0..=record.gas_used).contains(&record.gas_charged));
        let mut size = tx.bytes().len();
        if ty == 3 {
            let n = user.deterministic_signers(&policy).unwrap().len();
            size = size - 97 * signed.signs().len() + 97 * n;
            assert_eq!(signed.billing_size(&policy).unwrap(), size);
        }
        let signed_fee = signed.fee();
        let price = units(signed_fee, 232).max(50_000_000_000 * size as u128);
        let bill = |gas: u64| (u128::from(gas) * price).div_ceil(size as u128 * 1_000_000);
        let cap = bill(limit);
        let charge = bill(record.gas_charged as u64);
        let mut counts = (0, 0);
        for e in record
            .events
            .iter()
            .filter(|e| e.kind.namespace == 1 && matches!(e.kind.code, 1 | 3))
        {
            match EventData::decode(e, policy.context()).unwrap() {
                EventData::Fee {
                    payer,
                    paid,
                    received,
                } => {
                    assert_eq!(payer, signed.main());
                    assert_eq!(paid.encode(), signed_fee.encode());
                    if ty == 3 {
                        assert_eq!(received.encode(), paid.encode());
                    }
                    counts.0 += 1;
                }
                EventData::GasFee {
                    payer,
                    escrow,
                    refund,
                    burned,
                } => {
                    assert_eq!(payer, signed.main());
                    assert_eq!(
                        (
                            units(&escrow, 238),
                            units(&refund, 238),
                            units(&burned, 238)
                        ),
                        (cap, cap - charge, charge)
                    );
                    counts.1 += 1;
                }
                _ => unreachable!(),
            }
        }
        assert_eq!(counts, (1, usize::from(limit > 0)));
    }
    txs.len() - 1
}
