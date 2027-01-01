use super::*;
use field::{
    AddrBalance, AddrHac, BlockHeight, ChannelId, ChannelSto, ClosedDistributionData,
    ClosedDistributionDataOptional, Satoshi, SatoshiAuto, Uint1, Uint2, Uint8, Uint12,
};
use protocol::mainnet::{
    channel::{ChannelClose, ChannelOpen},
    state::channel_key,
};

pub const H: u64 = 1_000_000;
const Q: u128 = 10_000_000_000;
pub fn key() -> ChannelId {
    ChannelId::from([1; 16])
}
pub fn close() -> Act {
    Act::ChannelClose(ChannelClose { channel_id: key() })
}
pub fn opened(
    left: Address,
    right: Address,
    x: Amount,
    y: Amount,
    height: u64,
    v: u32,
) -> ChannelSto {
    ChannelSto {
        reuse_version: Uint4::from(v),
        open_height: BlockHeight::from(height),
        arbitration_lock_block: Uint2::from(5000),
        left_bill: AddrBalance {
            address: left,
            balance: Balance::hac(x),
        },
        right_bill: AddrBalance {
            address: right,
            balance: Balance::hac(y),
        },
        ..Default::default()
    }
}
pub fn closed(mut k: ChannelSto, h: u64) -> ChannelSto {
    k.status = Uint1::from(2);
    k.close_height = BlockHeight::from(h);
    k.if_distribution = ClosedDistributionDataOptional::must(ClosedDistributionData {
        left_bill: k.left_bill.balance.clone(),
        right_bill: k.right_bill.balance.clone(),
    });
    k
}
pub fn load(p: &Snap, k: &ChannelSto, locked: u128) -> Snap {
    let ended = k.status.uint() == 2;
    let totals = MintTotal {
        opening_channel: Uint8::from(u64::from(!ended)),
        channel_open_total: Uint8::from(1),
        channel_close_total: Uint8::from(u64::from(ended)),
        channel_deposit_238: Uint12::from(if ended { 0 } else { locked }),
        channel_deposit_sat: Uint8::from(
            k.left_bill.balance.satoshi.uint() + k.right_bill.balance.satoshi.uint(),
        ),
        channel_closed_hac_volume_238: Uint12::from(if ended { locked } else { 0 }),
        ..Default::default()
    };
    let p = set(p, MintStateRead::TOTAL_KEY, totals.encode());
    set(&p, &channel_key(&key()), k.encode())
}
pub fn channel(s: &Snap) -> Option<ChannelSto> {
    MintStateRead::wrap(&reader(s)).channel(&key()).unwrap()
}

#[test]
fn bilateral_channels() {
    use Amount as A;
    let [a, b, p, m] = ["channel A", "channel B", "channel P", "channel M"].map(account);
    let c = Chain::new(addr(&m));
    let setup = Chain::new(addr(&account("channel earlier miner")));
    let (l, r) = (addr(&a), addr(&b));
    row_test("CHN", |i, row| {
        let age = match i {
            10..=14 | 30 => 1,
            18 => 2,
            17 | 19 | 20 | 22 | 26 | 27 | 31 => 10000,
            21 => 9999,
            23 => 20000,
            24 | 32 => 30000,
            25 => 60000,
            _ => 0,
        };
        let h = H + age;
        let aa = match i {
            11..=13 | 19 | 20 | 30 => 0,
            28 | 29 => 2,
            _ => 100,
        };
        let bb = match i {
            1 | 2 | 19 | 20 => 0,
            8 => 2,
            _ => 100,
        };
        let mut par = init(
            &c,
            h,
            &[
                (&a, aa * HAC),
                (&b, bb * HAC),
                (&p, 100 * HAC),
                (&m, 100 * HAC),
            ],
        );
        let (x, y, deposit) = match i {
            1 | 2 | 10 => (A::mei(2), A::zero(), 2 * Q),
            5 => (A::zero(), A::zero(), 0),
            6 | 7 => (
                zhu(u32::MAX as u64 + (i == 7) as u64),
                A::zero(),
                429496729500,
            ),
            9 => (A::mei(2), A::small(1, 229), 2 * Q),
            24 => (A::small(1, 248), A::small(10, 247), 2 * Q),
            25 => (A::mei(1), A::zero(), Q),
            26 => (zhu(6), zhu(6), 1200),
            27 => (A::small(6, 237), A::small(6, 237), 1),
            32 => (A::mei(6), A::mei(7), 13 * Q),
            _ => (A::mei(2), A::mei(3), 5 * Q),
        };
        let mut first = opened(l, r, x.clone(), y.clone(), H, 1);
        if i == 31 {
            first.left_bill.balance.satoshi = SatoshiAuto::from_satoshi(&Satoshi::from(7)).unwrap();
            first.right_bill.balance.satoshi =
                SatoshiAuto::from_satoshi(&Satoshi::from(11)).unwrap();
        }
        if i == 32 {
            first.interest_attribution = Uint1::from(1)
        }
        if i == 18 {
            first = closed(first, H + 1)
        }
        let mut id = [1; 16];
        if i == 3 {
            id[15] = 0
        }
        let open = |left, right, x, y| {
            Act::ChannelOpen(ChannelOpen {
                channel_id: ChannelId::from(id),
                left_bill: AddrHac {
                    address: left,
                    amount: x,
                },
                right_bill: AddrHac {
                    address: right,
                    amount: y,
                },
            })
        };
        let o = || open(l, r, x.clone(), y.clone());
        let signed = |acts: Vec<Act>, id| tx(2, &[&p, &a, &b], zhu(HAC / 100), 0, id, acts);
        // Establish historical rounds by actually opening K. The SAT and
        // attribution variants specifically request nonstandard seeded bills.
        if matches!(i, 31 | 32) {
            par = load(&par, &first, deposit)
        } else if age > 0 {
            let mut pre = init(
                &setup,
                H,
                &[
                    (&p, 100 * HAC + if i == 18 { 2 } else { 1 } * (HAC / 100)),
                    (&m, 100 * HAC),
                ],
            );
            for (who, liquid, bill) in [(l, aa, &x), (r, bb, &y)] {
                let mut initial = Amount::mei(liquid);
                if i != 18 {
                    initial = initial.add_exact(bill).unwrap();
                }
                pre = put_balance(&pre, who, Balance::hac(initial))
            }
            let mut previous = decide(&setup, &pre, &[signed(vec![o()], 71)], "ACCEPT", "");
            if i == 18 {
                previous = decide(
                    &setup,
                    &previous,
                    &[signed(vec![close()], 72)],
                    "ACCEPT",
                    "",
                );
            }
            par = advance(&previous, h);
            assert_eq!(channel(&par), Some(first.clone()));
            assert_eq!(zbal(&par, addr(&p)), 100 * HAC);
            assert_eq!(zbal(&par, l), aa * HAC);
            assert_eq!(zbal(&par, r), bb * HAC);
        }
        let first_tx = match i {
            3 => vec![pay(l, A::mei(1)), o()],
            4 => vec![close(), o()],
            12 | 13 => vec![req(&[&b]), close()],
            14 => vec![req(&[&b]), select(0, 1, vec![close()])],
            15 => vec![o(), close(), open(l, r, A::mei(4), A::zero())],
            16 => vec![o(), open(l, r, A::mei(4), A::zero())],
            18 => vec![open(r, l, y.clone(), x.clone())],
            28 => vec![o(), close()],
            _ if age > 0 => vec![close()],
            _ => vec![o()],
        };
        let people = match i {
            2 => vec![&p, &a],
            10 => vec![&a],
            11..=14 | 28 | 29 => vec![&a, &b],
            _ => vec![&p, &a, &b],
        };
        let fee = zhu(HAC / 100);
        let ty = if (11..=15).contains(&i) { 3 } else { 2 };
        let mut txs = vec![tx(ty, &people, fee.clone(), (i == 13) as u8, 0, first_tx)];
        match i {
            17 | 29 => txs.push(tx(2, &people, fee, 0, 1, vec![close()])),
            19 | 20 => txs.push(tx(
                2,
                &people,
                fee,
                0,
                1,
                vec![open(
                    l,
                    r,
                    A::coin(2002, 245),
                    A::coin(if i == 19 { 3003 } else { 3004 }, 245),
                )],
            )),
            30 => txs.push(tx(2, &[&a], fee, 0, 1, vec![pay(r, A::coin(199, 246))])),
            _ => {}
        }
        let why = match i {
            2 | 10 | 11 => "sign",
            3 => "channel id",
            4 => "channel",
            5 => "positive",
            7 => "bytes too long",
            8 | 13 | 20 | 29 => "insufficient|balance",
            9 => "overflow|u64",
            14 => "top|scope|ast",
            16 | 18 => "reused",
            17 => "not open|closed",
            _ => "",
        };
        let (out, receipts) = verdict_with_receipts(&c, &par, &txs, row[8], why);
        let accepted = row[8] == "ACCEPT";
        let fees = if accepted {
            txs.len() as u64 * (HAC / 100)
        } else {
            0
        };
        assert_eq!(check_fees(&par, &out, fees, fees, 0), 0);
        assert_eq!(
            at(&out, c.miner, 240),
            u128::from(if accepted {
                108 * HAC + fees
            } else {
                100 * HAC
            })
        );
        if !accepted {
            assert_eq!(channel(&out), channel(&par));
            assert_eq!(mint(&out), mint(&par));
            for who in [l, r, addr(&p)] {
                assert_eq!(balance(&out, who), balance(&par, who))
            }
            let ordinary = |actions| signed(actions, 80);
            let closing = || ordinary(vec![close()]);

            if i == 9 {
                // Review control varies the left principal. The continuation
                // below varies the right unit instead.
                let tiny = A::small(1, 229);
                let bill = A::mei(1);
                let aligned = 10u128.pow(19) + 1;
                assert!(aligned <= u64::MAX as u128 && 2 * aligned - 1 > u64::MAX as u128);
                let q = decide(
                    &c,
                    &par,
                    &[ordinary(vec![open(l, r, bill.clone(), tiny.clone())])],
                    "ACCEPT",
                    "",
                );
                assert_eq!(channel(&q), Some(opened(l, r, bill, tiny, H, 1)));
                assert_eq!(mint(&q).channel_deposit_238.uint(), Q);
                assert_eq!(at(&q, l, 229), 99 * 10u128.pow(19));
                assert_eq!(at(&q, r, 229), 100 * 10u128.pow(19) - 1);
                note("CHN-009 control with left=1@248 and right=1@229");
            }
            let corrected = match i {
                2 => ordinary(vec![o()]),
                3 => {
                    let fixed = Act::ChannelOpen(ChannelOpen {
                        channel_id: key(),
                        left_bill: AddrHac {
                            address: l,
                            amount: x.clone(),
                        },
                        right_bill: AddrHac {
                            address: r,
                            amount: y.clone(),
                        },
                    });
                    ordinary(vec![pay(l, A::mei(1)), fixed])
                }
                4 => ordinary(vec![o(), close()]),
                5 => ordinary(vec![open(l, r, A::zero(), A::mei(1))]),
                7 => ordinary(vec![open(l, r, zhu(u32::MAX as u64), A::zero())]),
                8 => ordinary(vec![o()]),
                9 => ordinary(vec![open(l, r, A::mei(2), A::small(1, 230))]),
                10 => tx(2, &[&a, &b], zhu(HAC / 100), 0, 80, vec![close()]),
                11 | 13 | 14 => tx(
                    3,
                    &[&a, &b],
                    zhu(HAC / 100),
                    0,
                    80,
                    vec![req(&[&b]), close()],
                ),
                16 | 18 => ordinary(vec![open(l, r, A::mei(4), A::zero())]),
                17 | 20 => closing(),
                29 => tx(2, &[&a, &b], zhu(HAC / 100), 0, 80, vec![o(), close()]),
                _ => unreachable!(),
            };
            let sibling = if i == 8 {
                fund(&par, r, 3 * HAC)
            } else {
                par.clone()
            };
            let next = decide(&c, &sibling, &[corrected], "ACCEPT", "");
            let ch = channel(&next).unwrap();
            assert_eq!(ch.reuse_version.uint(), if i == 18 { 2 } else { 1 });
            assert_eq!(
                ch.status.uint(),
                if matches!(i, 4 | 10 | 11 | 13 | 14 | 17 | 20 | 29) {
                    2
                } else {
                    0
                }
            );
            if matches!(i, 17 | 20) {
                assert_eq!(
                    zbal(&next, l) + zbal(&next, r),
                    zbal(&par, l) + zbal(&par, r) + 500500000
                )
            }
            return;
        }
        let period = age / 10000;

        if i == 24 {
            let par = init(
                &setup,
                H,
                &[
                    (&a, 101 * HAC),
                    (&b, 101 * HAC),
                    (&p, 100 * HAC + HAC / 100),
                    (&m, 100 * HAC),
                ],
            );
            let exact = A::small(1, 248);
            let q = decide(
                &setup,
                &par,
                &[signed(vec![open(l, r, exact.clone(), exact.clone())], 71)],
                "ACCEPT",
                "",
            );
            let canonical = opened(l, r, exact.clone(), exact, H, 1);
            assert_eq!(channel(&q).unwrap().encode(), canonical.encode());
            let q = decide(&c, &advance(&q, h), &txs, "ACCEPT", "");
            assert_eq!(channel(&q).unwrap().encode(), closed(canonical, h).encode());
            assert_eq!(mint(&q).channel_interest_238.uint(), 60060000);
            assert_eq!(at(&q, l, 238), 101 * Q + 30030000);
            assert_eq!(at(&q, r, 238), 101 * Q + 30030000);
            assert_eq!(at(&out, r, 238) - at(&q, r, 238), 10);
            assert_eq!(units(&recon(&q).channel_interest, 238), 60060000);
            note("CHN-024 control with identical 1@248 opening bills");
        }
        // Gains on each signed precision grid, accumulated before statistics are floored.
        let gain = |v: &A| {
            if v.is_zero() {
                return 0;
            }
            let seed = units(v, v.unit()) * 100_000_000;
            let mut gross = seed;
            for _ in 0..period {
                gross += gross / 1000
            }
            let g = gross - seed;
            if v.unit() >= 242 {
                g * 10u128.pow((v.unit() - 242) as u32)
            } else {
                let d = 10u128.pow((242 - v.unit()) as u32);
                assert_eq!(g % d, 0);
                g / d
            }
        };
        let (ga, gb) = if i == 32 {
            (gain(&A::mei(13)), 0)
        } else {
            (gain(&x), gain(&y))
        };
        let mut totals = MintTotal {
            channel_open_total: Uint8::from(1),
            ..Default::default()
        };
        let mut left = aa as u128 * 100_000_000_000_000;
        let mut right = bb as u128 * 100_000_000_000_000;
        let end = match i {
            1 | 6 => {
                totals.opening_channel = Uint8::from(1);
                totals.channel_deposit_238 = Uint12::from(deposit);
                left -= units(&x, 234);
                first
            }
            _ => {
                totals.channel_close_total = Uint8::from(1);
                totals.channel_closed_hac_volume_238 = Uint12::from(deposit);
                totals.channel_interest_238 = Uint8::from(((ga + gb) / 10000) as u64);
                if age > 0 {
                    left += units(&x, 234) + ga;
                    right += units(&y, 234) + gb
                }
                if i == 15 || i == 19 {
                    let (x2, y2, stock) = if i == 15 {
                        (A::mei(4), A::zero(), 4 * Q)
                    } else {
                        (A::coin(2002, 245), A::coin(3003, 245), 50_050_000_000)
                    };
                    left -= units(&x2, 234);
                    right -= units(&y2, 234);
                    totals.opening_channel = Uint8::from(1);
                    totals.channel_open_total = Uint8::from(2);
                    totals.channel_deposit_238 = Uint12::from(stock);
                    opened(l, r, x2, y2, h, 2)
                } else {
                    closed(first, h)
                }
            }
        };
        if i == 30 {
            left -= 199 * 1_000_000_000_000;
            right += 199 * 1_000_000_000_000
        }
        let fee_a = u64::from(matches!(i, 12 | 28 | 30)) * HAC / 100;
        left -= fee_a as u128 * 1_000_000;
        assert_eq!(at(&out, l, 234), left);
        assert_eq!(at(&out, r, 234), right);
        assert_eq!(
            at(&out, addr(&p), 240),
            u128::from(100 * HAC - fees + fee_a)
        );
        assert_eq!(balance(&out, l).satoshi.uint(), if i == 31 { 7 } else { 0 });
        assert_eq!(
            balance(&out, r).satoshi.uint(),
            if i == 31 { 11 } else { 0 }
        );
        assert_eq!(channel(&out), Some(end));
        let events = business_events(&receipts);
        let mut expected = vec![];
        if age == 0 {
            expected.push((2, 1))
        }
        if totals.channel_close_total.uint() > 0 {
            expected.push((3, 1))
        }
        if totals.channel_open_total.uint() == 2 {
            expected.push((2, 2))
        }
        let actual = events
            .iter()
            .map(|e| match e {
                MainnetEvent::ChannelOpened(v) => (2, v.reuse_version.uint()),
                MainnetEvent::ChannelClosed(v) => {
                    assert_eq!((v.left, v.right), (l, r));
                    assert_eq!((&v.left_locked, &v.right_locked), (&x, &y));
                    assert_eq!(units(&v.left_paid, 234), units(&x, 234) + ga);
                    assert_eq!(units(&v.right_paid, 234), units(&y, 234) + gb);
                    assert_eq!(v.interest_238, totals.channel_interest_238);
                    assert_eq!(
                        (v.left_sat.uint(), v.right_sat.uint()),
                        if i == 31 { (7, 11) } else { (0, 0) }
                    );
                    (3, v.reuse_version.uint())
                }
                _ => panic!("unrelated event {e:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        assert_eq!(mint(&out), totals);
        assert_eq!(units(&recon(&out).channel_interest, 234), ga + gb);
        note(format!(
            "round={} A@234={left} B@234={right} interest@234={}",
            if i == 15 || i == 19 { 2 } else { 1 },
            ga + gb
        ));
        let mut src = String::new();
        for (a, n) in [(l, left), (r, right)] {
            let amt = A::coin_u128(n, 234);
            let code = amt
                .encode()
                .iter()
                .map(|b| format!("\\x{b:02x}"))
                .collect::<String>();
            src += &format!(
                "assert buf_left_drop(12,balance_coin({})) == \"{}\"\n",
                a.to_readable(),
                code
            );
        }
        probe(&c, &out, &src);
        match i {
            1 => {
                decide(
                    &c,
                    &out,
                    &[tx(2, &[&p, &a], zhu(HAC / 100), 0, 83, vec![close()])],
                    "REJECT",
                    "sign",
                );
                let next = decide(&c, &out, &[signed(vec![close()], 83)], "ACCEPT", "");
                assert_eq!(zbal(&next, l), 100 * HAC);
                assert_eq!(zbal(&next, r), 0);
            }
            6 | 15 | 19 => {
                let par = if i == 19 {
                    advance(&out, H + 19999)
                } else {
                    out.clone()
                };
                let next = decide(&c, &par, &[signed(vec![close()], 83)], "ACCEPT", "");
                let released = zbal(&next, l) + zbal(&next, r) - zbal(&out, l) - zbal(&out, r);
                assert_eq!(
                    released,
                    match i {
                        6 => u32::MAX as u64,
                        15 => 4 * HAC,
                        _ => 500500000,
                    }
                );
                assert_eq!(
                    mint(&next).channel_interest_238,
                    mint(&out).channel_interest_238
                );
                assert_eq!(mint(&next).opening_channel.uint(), 0);
            }
            12 | 30 => {
                let spend = |q| {
                    signed(
                        vec![Act::TransferHacFromTo(
                            protocol::transfer::TransferHacFromTo::new(l.into(), r.into(), zhu(q)),
                        )],
                        83,
                    )
                };
                let available = if i == 12 { 199000000 } else { 0 };
                decide(
                    &c,
                    &out,
                    &[spend(available + 1)],
                    "REJECT",
                    "balance|insufficient",
                );
                if available > 0 {
                    let next = decide(&c, &out, &[spend(available)], "ACCEPT", "");
                    assert_eq!(zbal(&next, l), 0);
                }
            }
            21 | 22 | 28 | 31 | 32 => {
                let next = decide(
                    &c,
                    &out,
                    &[signed(vec![open(l, r, A::mei(1), A::zero())], 83)],
                    "ACCEPT",
                    "",
                );
                assert_eq!(
                    channel(&next),
                    Some(opened(l, r, A::mei(1), A::zero(), h + 1, 2))
                );
                assert_eq!(
                    mint(&next).channel_interest_238,
                    mint(&out).channel_interest_238
                );
                assert_eq!(mint(&next).channel_deposit_sat.uint(), 0);
            }
            _ => {}
        }
    });
}
