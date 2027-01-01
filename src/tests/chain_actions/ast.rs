use super::*;

pub(super) fn transfers(r: &mut TestRegistry) {
    const OTHER: &str = "chact_transfer_aux";
    let from = addr(OTHER);
    let to = addr("chact_transfer_dest");
    let d = diamonds::take(4);
    let mut c = Case::default();
    c.send(
        "Fund secondary signer with all four asset classes",
        vec![
            hac(&from, 100),
            ActionData::new(10, "SatToTrs", json!({"to":from,"satoshi":100})),
            ActionData::new(
                17,
                "AssetToTrs",
                json!({"to":from,"serial":1001,"amount":100}),
            ),
            ActionData::new(
                7,
                "DiaToTrs",
                json!({"to":from,"diamonds":d[2..].join(",")}),
            ),
        ],
    );
    let mut legs = vec![
        hac(&to, 29),
        ActionData::new(13, "HacFromTrs", json!({"from":from,"zhu":17})),
        ActionData::new(14, "HacFromToTrs", json!({"from":from,"to":to,"zhu":43})),
        ActionData::new(10, "SatToTrs", json!({"to":to,"satoshi":29})),
        ActionData::new(11, "SatFromTrs", json!({"from":from,"satoshi":17})),
        ActionData::new(
            12,
            "SatFromToTrs",
            json!({"from":from,"to":to,"satoshi":43}),
        ),
        ActionData::new(17, "AssetToTrs", json!({"to":to,"serial":1001,"amount":29})),
        ActionData::new(
            18,
            "AssetFromTrs",
            json!({"from":from,"serial":1001,"amount":17}),
        ),
        ActionData::new(
            19,
            "AssetFromToTrs",
            json!({"from":from,"to":to,"serial":1001,"amount":43}),
        ),
        ActionData::new(5, "DiaSingleTrs", json!({"to":to,"diamond":d[0]})),
        ActionData::new(7, "DiaToTrs", json!({"to":to,"diamonds":d[1]})),
        ActionData::new(
            6,
            "DiaFromToTrs",
            json!({"from":from,"to":to,"diamonds":d[2]}),
        ),
        ActionData::new(8, "DiaFromTrs", json!({"from":from,"diamonds":d[3]})),
    ];
    let balances = |source: u64, dest: u64, owners: [&str; 4]| {
        let mut s = String::new();
        for (a, n) in [(&from, source), (&to, dest)] {
            s += &format!(
                "assert hac_to_zhu(buf_left_drop(12, balance_coin({a}))) == {n}\n\
                assert balance_fungible({a}, u64_to_fold64(2)) == {n}\n\
                assert balance_asset({a}, u64_to_fold64(1001)) == {n}\n\
                assert balance_asset({a}, u64_to_fold64(1002)) == 0\n"
            );
        }
        for (name, owner) in d.iter().zip(owners) {
            s += &format!("assert hacd_owner_addrs(0x01 ++ \"{name}\") == {owner}\n");
        }
        s
    };
    let success = all(legs.clone());
    legs.push(expired());
    let marker = addr("chact_transfer_fallback");
    c.mine(submit(
        "Revert the entire thirteen-leg child before the fallback",
        MAIN,
        &[OTHER],
        vec![select(1, 1, vec![all(legs), hac(&marker, 7)])],
    ));
    c.check(
        "All four asset classes and exact owners restored",
        &format!(
            "{}assert hac_to_zhu(buf_left_drop(12, balance_coin({marker}))) == 7",
            balances(100, 0, ["tx_main_addr()", "tx_main_addr()", &from, &from])
        ),
    );
    c.mine(submit(
        "Commit all thirteen AST transfer variants",
        MAIN,
        &[OTHER],
        vec![success],
    ));
    c.check(
        "Verify both endpoints, unrelated asset and individual diamond owners",
        &balances(40, 72, [&to, &to, &to, "tx_main_addr()"]),
    );
    c.register(r, "CHACT.AST.TR", "AST transfers and atomic child rollback");
}

pub(super) fn guards(r: &mut TestRegistry) {
    let mut c = Case::default();
    let ok = addr("chact_guard_ok");
    let bad = addr("chact_guard_bad");
    let payload = |kind, name, bytes: &str| ActionData::new(kind, name, json!({"data_hex":bytes}));
    let floor = |n| {
        ActionData::new(
            0x413,
            "BalanceFloor",
            json!({"addr":ok,"hacash":format!("{n}:240")}),
        )
    };
    let chain = |id| ActionData::new(0x411, "ChainAllow", json!({"chains":[id]}));
    c.send("Establish an exact floor", vec![hac(&ok, 11)]);
    let guards = vec![
        chain(1),
        ActionData::new(0x412, "HeightScope", json!({"start":1,"end":0})),
        floor(11),
        payload(0x401, "Message", "00ff61"),
        payload(0x402, "Blob", "000102fe"),
    ];
    let mut actions = vec![
        payload(0x401, "Message", "00ff62"),
        payload(0x402, "Blob", "000102fd"),
    ];
    for (i, fail) in [chain(7), expired(), floor(15)].into_iter().enumerate() {
        let mut rollback = guards.clone();
        rollback.push(hac(&bad, 13));
        rollback.push(fail);
        actions.push(select(1, 1, vec![all(rollback), hac(&ok, 1 << i)]));
    }
    let mut pass = guards;
    pass.push(hac(&ok, 8));
    actions.push(all(pass));
    // The sibling adapter exposes only top-level payloads, never nested leaves.
    actions.push(maincall(
        r#"assert tx_message_num() == 1
assert tx_blob_num() == 1
assert tx_message(0 as u8) == 0x00ff62
assert tx_blob(0 as u8, 0 as u16, 4 as u16) == 0x000102fd"#,
    ));
    c.send(
        "Check nested guard fallbacks, rollback and sibling visibility",
        actions,
    );
    c.0.push(TestStep::Verify {
        description: "Four adjacent nested Message/Blob pairs must survive signing and mining"
            .into(),
        assertion: Assertion::Custom {
            code: json!({"kind":"mined_body_count","hex":"04010300ff6104020004000102fe","count":4})
                .to_string(),
        },
    });
    let blob = hex::encode((0..=255u8).collect::<Vec<_>>());
    let message = &blob[..510];
    c.send(
        "Preserve binary payload order and both length-prefix widths",
        vec![
            payload(0x401, "Message", "ff00"),
            payload(0x402, "Blob", &blob),
            payload(0x401, "Message", message),
            payload(0x402, "Blob", "55aa"),
            maincall(&format!(
                r#"assert tx_message_num() == 2
assert tx_blob_num() == 2
assert tx_message(0 as u8) == 0xff00
assert tx_message(1 as u8) == 0x{message}
assert tx_blob_size(0 as u8) == 256
assert tx_blob(0 as u8, 0 as u16, 256 as u16) == 0x{blob}
assert tx_blob(1 as u8, 0 as u16, 2 as u16) == 0x55aa"#
            )),
        ],
    );
    c.check(
        "Distinct guard markers and no failed write survived",
        &format!(
            "assert hac_to_zhu(buf_left_drop(12, balance_coin({ok}))) == 26\n\
                assert hac_to_zhu(buf_left_drop(12, balance_coin({bad}))) == 0\n\
                assert tx_message_num() == 0\n\
                assert tx_blob_num() == 0"
        ),
    );
    c.register(r, "CHACT.AST.GD", "AST guards and nested payload isolation");
}

pub(super) fn ast_limits(r: &mut TestRegistry) {
    let mut c = Case::default();
    let paid = addr("chact_bound_paid");
    let skipped = addr("chact_bound_skipped");
    let depth = |n| (0..n).fold(hac(&paid, 1), |child, _| all(vec![child]));
    let branch = |condition, yes, no| {
        ActionData::new(
            26,
            "AstIf",
            json!({"condition":condition,"yes":yes,"no":no}),
        )
    };
    let marker = || hac(&skipped, 100);
    let wrong = || all(vec![marker(), expired()]);
    let pass = || all(vec![marker()]);
    let cap = |count| select(1, 1, vec![hac(&paid, 2); count]);
    for (action, err) in [
        (depth(7), "depth 7 exceeded max 6"),
        (cap(201), "select num cannot exceed 200"),
        (
            select(2, 1, vec![marker(), marker()]),
            "max cannot be less than min",
        ),
        (select(1, 2, vec![marker()]), "max cannot exceed list num"),
        (
            all(vec![marker(), expired()]),
            "must succeed at least 2 but only 1",
        ),
        (
            all(vec![
                ActionData::new(
                    0x414,
                    "RequiredSigners",
                    json!({"signers":[addr("chact_other")] }),
                ),
                marker(),
            ]),
            "not allowed from",
        ),
    ] {
        c.reject(
            "Reject invalid AST structure or unsatisfied minimum",
            submit(err, MAIN, &[], vec![action]),
            err,
        );
    }
    c.send(
        "Depth six and maximum child count",
        vec![depth(6), cap(200)],
    );
    c.send(
        "Min zero, early stop and exactly two successes",
        vec![
            select(0, 0, vec![marker()]),
            select(0, 1, vec![expired()]),
            select(
                2,
                2,
                vec![hac(&paid, 4), expired(), hac(&paid, 8), marker()],
            ),
        ],
    );
    c.send(
        "Failed condition selects else, failed selected branch skips else",
        vec![
            branch(wrong(), pass(), all(vec![hac(&paid, 16)])),
            select(1, 1, vec![branch(pass(), wrong(), pass()), hac(&paid, 32)]),
        ],
    );
    c.check(
        "Only selected transfers reached the ledger",
        &format!(
            "assert hac_to_zhu(buf_left_drop(12, balance_coin({paid}))) == 63\n\
                assert hac_to_zhu(buf_left_drop(12, balance_coin({skipped}))) == 0"
        ),
    );
    c.send(
        "A reverted child's log must disappear before the fallback",
        vec![select(
            1,
            1,
            vec![
                all(vec![maincall("log(\"AST\", \"discard\")"), expired()]),
                maincall("log(\"AST\", \"keep\")"),
            ],
        )],
    );
    for (index, expected) in [(0, "\"data\":\"6b656570\""), (1, "\"end\":true")] {
        c.0.extend([
            TestStep::QueryContractLogs {
                description: "Read logs from the committed AST block".into(),
                height: None,
                height_delta: None,
                index,
                address: None,
                topic0: None,
                topic1: None,
                topic2: None,
                topic3: None,
            },
            TestStep::Verify {
                description: "Only the fallback emitted a persistent log".into(),
                assertion: Assertion::ReturnContains {
                    substring: expected.into(),
                },
            },
        ]);
    }
    c.register(
        r,
        "CHACT.AST.CAP",
        "AST depth, child limits, selected branches and log rollback",
    );
}
