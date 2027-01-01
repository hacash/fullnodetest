use super::*;

pub(super) fn channels(r: &mut TestRegistry) {
    use field::{AddrHac, Amount, ChannelId};
    use protocol::mainnet::channel::{ChannelClose, ChannelOpen};
    const A: &str = "chact_channel_left";
    const B: &str = "chact_channel_right";
    let id = ChannelId::from([0x37; 16]);
    let bill = |pwd, amount| AddrHac {
        address: account(pwd),
        amount: Amount::mei(amount),
    };
    let open = |a, b| {
        wire(MainnetAction::ChannelOpen(ChannelOpen::new(
            id,
            bill(a, 2),
            bill(b, 3),
        )))
    };
    let close = || wire(MainnetAction::ChannelClose(ChannelClose::new(id)));
    let signed_close = |signers: &[&str]| {
        vec![
            ActionData::new(
                0x414,
                "RequiredSigners",
                json!({"signers":signers.iter().map(|s|addr(s)).collect::<Vec<_>>()}),
            ),
            close(),
        ]
    };
    let mut c = Case::default();
    c.send(
        "Fund both channel bills independently of the fee payer",
        vec![hac(&addr(A), 900_000_000), hac(&addr(B), 800_000_000)],
    );
    c.state("Capture channel totals", json!({"snapshot":true}));
    for version in [1, 2] {
        if version == 2 {
            c.reject(
                "Reopening with reversed bills must fail",
                submit("Reversed bills", MAIN, &[A, B], vec![open(B, A)]),
                "cannot be reused",
            );
        }
        c.mine(submit(
            "Both channel participants sign the lock",
            MAIN,
            &[A, B],
            vec![open(A, B)],
        ));
        c.state("Check opening status, original bills, version and locked supply",json!({
            "channel":hex::encode(id.as_ref()),
            "record":{"status":0,"version":version,"left":addr(A),"right":addr(B)},
            "delta":{"opening":1,"opens":version,"closes":version-1,"deposit":50_000_000_000u64,"interest":0}
        }));
        c.reject(
            "Reject duplicate open",
            submit("Open same channel again", MAIN, &[A, B], vec![open(A, B)]),
            "cannot be reused",
        );
        c.reject(
            "Stored right bill must sign the close",
            submit("Missing right signer", MAIN, &[A], signed_close(&[A])),
            "signature verification failed",
        );
        c.check(
            "Check locks after rejected operations",
            &format!(
                "assert hac_to_zhu(buf_left_drop(12, balance_coin({}))) == 700000000\n\
                assert hac_to_zhu(buf_left_drop(12, balance_coin({}))) == 500000000",
                addr(A),
                addr(B)
            ),
        );
        c.mine(submit(
            "Close with both stored signers",
            MAIN,
            &[A, B],
            signed_close(&[A, B]),
        ));
        c.state("Check agreement close and release of all principal",json!({
            "channel":hex::encode(id.as_ref()),
            "record":{"status":2,"version":version,"left":addr(A),"right":addr(B)},
            "delta":{"opening":0,"opens":version,"closes":version,"deposit":0,"interest":0,"volume":50_000_000_000u64*version}
        }));
        c.reject(
            "No second payout",
            submit(
                "Close same channel again",
                MAIN,
                &[A, B],
                signed_close(&[A, B]),
            ),
            "not open",
        );
        c.check(
            "Both balances restored exactly once",
            &format!(
                "assert hac_to_zhu(buf_left_drop(12, balance_coin({}))) == 900000000\n\
                assert hac_to_zhu(buf_left_drop(12, balance_coin({}))) == 800000000",
                addr(A),
                addr(B)
            ),
        );
    }
    c.register(
        r,
        "CHACT.CH",
        "Channel open, bilateral close and ordered reuse",
    );
}

pub(super) fn guarded_transfers(r: &mut TestRegistry) {
    const SOURCE: &str = "chact_floor_source";
    let src = addr(SOURCE);
    let dst = addr("chact_floor_target");
    let marker = addr("chact_floor_marker");
    let d = diamonds::next();
    let other = diamonds::next();
    let mut c = Case::default();
    let floor = |amounts: [u64; 5]| {
        ActionData::new(
            0x413,
            "BalanceFloor",
            json!({
                "addr":src,"hacash":format!("{}:240",amounts[0]),"satoshi":amounts[1],"diamond":amounts[2],
                "assets":[{"serial":1001,"amount":amounts[3]},{"serial":1002,"amount":amounts[4]}],
            }),
        )
    };
    let full = [37, 41, 1, 43, 47];
    c.send(
        "Fund a fresh source and apply all five matching floors after transfers",
        vec![
            hac(&src, 37),
            ActionData::new(10, "SatToTrs", json!({"to":src,"satoshi":41})),
            ActionData::new(5, "DiaSingleTrs", json!({"to":src,"diamond":d})),
            ActionData::new(
                17,
                "AssetToTrs",
                json!({"to":src,"serial":1001,"amount":43}),
            ),
            ActionData::new(
                17,
                "AssetToTrs",
                json!({"to":src,"serial":1002,"amount":47}),
            ),
            floor(full),
            hac(&marker, 1),
        ],
    );
    for (i, err) in [
        "hacash",
        "satoshi 41",
        "diamond 1",
        "asset 1001:43",
        "asset 1002:47",
    ]
    .iter()
    .enumerate()
    {
        let mut too_high = full;
        too_high[i] += 1;
        c.reject(
            "Each floor independently rolls back its preceding transfer",
            submit(
                "Fail one floor",
                MAIN,
                &[],
                vec![hac(&marker, 3), floor(too_high)],
            ),
            err,
        );
    }
    let mut duplicate = floor(full);
    duplicate.params["assets"][1]["serial"] = json!(1001);
    c.reject(
        "Repeated serial is malformed, not an alternative floor",
        submit(
            "Duplicate asset minimum",
            MAIN,
            &[],
            vec![duplicate, hac(&marker, 4)],
        ),
        "serial 1001 is duplicated",
    );
    let legs = |to: &str, extra: u64, name: &str| {
        vec![
            ActionData::new(
                14,
                "HacFromToTrs",
                json!({"from":src,"to":to,"zhu":37+extra}),
            ),
            ActionData::new(
                12,
                "SatFromToTrs",
                json!({"from":src,"to":to,"satoshi":41+extra}),
            ),
            ActionData::new(
                19,
                "AssetFromToTrs",
                json!({"from":src,"to":to,"serial":1001,"amount":43+extra}),
            ),
            ActionData::new(
                6,
                "DiaFromToTrs",
                json!({"from":src,"to":to,"diamonds":name}),
            ),
        ]
    };
    for (index, leg) in legs(&dst, 1, other).into_iter().enumerate() {
        let error = if index == 3 {
            "does not belong"
        } else {
            "insufficient"
        };
        c.reject(
            "A one-unit overdraw or foreign diamond cancels the entire transfer",
            submit(
                "Atomic overdraw",
                MAIN,
                &[SOURCE],
                vec![hac(&marker, 9), leg],
            ),
            error,
        );
    }
    for leg in legs(&src, 0, d) {
        if leg.kind == 14 {
            c.mine(submit(
                "HAC self transfer preserves the floor",
                MAIN,
                &[SOURCE],
                vec![leg, floor(full)],
            ));
        } else {
            c.reject(
                "Non-HAC self transfer must fail",
                submit("Self transfer", MAIN, &[SOURCE], vec![leg]),
                "cannot transfer to self",
            );
        }
    }
    let check = |funded: &str, empty: &str| {
        format!(
            r#"
assert hac_to_zhu(buf_left_drop(12, balance_coin({funded}))) == 37
assert balance_fungible({funded}, u64_to_fold64(2)) == 41
assert balance_fungible({funded}, u64_to_fold64(3)) == 1
assert balance_asset({funded}, u64_to_fold64(1001)) == 43
assert hacd_owner_addrs(0x01 ++ "{d}") == {funded}
assert hac_to_zhu(buf_left_drop(12, balance_coin({empty}))) == 0
assert balance_fungible({empty}, u64_to_fold64(2)) == 0
assert balance_fungible({empty}, u64_to_fold64(3)) == 0
assert balance_asset({empty}, u64_to_fold64(1001)) == 0
assert balance_asset({src}, u64_to_fold64(1002)) == 47
assert balance_asset({dst}, u64_to_fold64(1002)) == 0
assert hac_to_zhu(buf_left_drop(12, balance_coin({marker}))) == 1"#
        )
    };
    c.check(
        "No self-transfer or rejected action changed the portfolio",
        &check(&src, &dst),
    );
    let mut sweep = vec![floor(full)];
    sweep.extend(legs(&dst, 0, d));
    c.mine(submit(
        "Transfer the exact remaining amounts to a distinct recipient",
        MAIN,
        &[SOURCE],
        sweep,
    ));
    c.check(
        "Only the designated four balances moved",
        &check(&dst, &src),
    );
    c.register(
        r,
        "CHACT.TR.FLOOR",
        "Composite balance floors, self transfers and exact sweep",
    );
}
