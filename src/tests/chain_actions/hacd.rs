use super::*;

pub(super) fn smelt(r: &mut TestRegistry) {
    let mut c = Case::default();
    // Independent fixture bytes: number BE, visual (10 bytes), life (32 bytes).
    let a = "63".repeat(32);
    let b = "64".repeat(32);
    let row_a = format!("000000000000006363a98e66333333333330{a}");
    let row_b = format!("0000000000000064641cb310444444444440{b}");
    for (names, rows, genes) in [
        ("EMVZHHTBKUTW", format!("{row_a}{row_b}"), format!("{a}{b}")),
        ("TBKUTWEMVZHH", format!("{row_b}{row_a}"), format!("{b}{a}")),
    ] {
        c.check(
            "Check both records byte-for-byte in request order",
            &format!(
                "var names = 0x02 ++ \"{names}\"\n\
                assert hacd_smelt(names) == 0x{rows}\n\
                assert hacd_life_gene_batch(names) == 0x{genes}"
            ),
        );
    }
    c.reject(
        "A repeated name cannot form a valid pair",
        submit(
            "Duplicate diamond name",
            MAIN,
            &[],
            vec![maincall(
                "var invalid = hacd_life_gene_batch(0x02 ++ \"EMVZHHEMVZHH\")\n\
                assert size(invalid) == 64",
            )],
        ),
        "duplicated",
    );
    c.register(r, "CHACT.DM", "Diamond smelt fields and ordered life genes");
}

pub(super) fn inscriptions(r: &mut TestRegistry) {
    use field::{Amount, DiamondName, DiamondNameListMax200, Uint1};
    use protocol::mainnet::inscription::{HacdInscClean, HacdInscDrop, HacdInscMove};
    let a = diamonds::next();
    let b = diamonds::next();
    let parse = |d| DiamondName::from_readable(d).unwrap();
    let push = |d: &str, text: &str| {
        ActionData::new(
            32,
            "DiaInscPush",
            json!({
                "diamonds":d,"engraved_type":1,"engraved_content":text,"protocol_cost":"0"
            }),
        )
    };
    let movement = |src, dst, index| {
        wire(MainnetAction::HacdInscMove(HacdInscMove::new(
            parse(src),
            parse(dst),
            Uint1::from(index),
            Amount::zero(),
        )))
    };
    let drop_entry = |cost| {
        wire(MainnetAction::HacdInscDrop(HacdInscDrop::new(
            parse(a),
            Uint1::from(0),
            Amount::coin(cost, 246),
        )))
    };
    let clean = |names: &str| {
        wire(MainnetAction::HacdInscClean(HacdInscClean::new(
            DiamondNameListMax200::from_readable(names).unwrap(),
            Amount::mei(2),
        )))
    };
    let edit = ActionData::new(
        34,
        "DiaInscEdit",
        json!({
            "diamond":a,"index":0,"engraved_type":1,"engraved_content":"delta","protocol_cost":"1:246"
        }),
    );
    let vm_edit = maincall(&format!(
        "hacd_insc_edit(\"{a}\", 1 as u8, zhu_to_hac(1000000 as u64), 1 as u8, 0x046563686f)"
    ));
    let both = format!("{a},{b}");
    let verify = |c: &mut Case, left: &[&str], right: &[&str]| {
        let mut body = String::new();
        for (d, items) in [(a, left), (b, right)] {
            body += &format!("assert hacd_insc_num(\"{d}\") == {}\n", items.len());
            for (i, item) in items.iter().enumerate() {
                body += &format!("assert hacd_insc_get(\"{d}\", {i} as u8) == \"{item}\"\n");
            }
        }
        c.check(
            "Check exact inscription count, order and contents on both diamonds",
            &body,
        );
    };
    let advance = || TestStep::EnsureHeightAdvance {
        description: "Pass the 200-block inscription interval".into(),
        blocks: 200,
        password: MAIN.into(),
        fee: "1:248".into(),
        to: addr("123456"),
    };
    let mut c = Case::default();
    c.0.push(TestStep::EnsureMinHeight {
        description: "Initial inscription eligibility".into(),
        min_height: 200,
        password: MAIN.into(),
        fee: "1:248".into(),
        to: addr("123456"),
    });
    c.state("Capture inscription counters", json!({"snapshot":true}));
    c.send(
        "Create distinct source and target contents",
        vec![push(a, "alpha"), push(b, "gamma")],
    );
    c.reject(
        "No edit during cooldown",
        submit("Premature edit", MAIN, &[], vec![edit.clone()]),
        "cooldown",
    );
    c.0.push(advance());
    c.send("Append a second source entry", vec![push(a, "beta")]);
    c.state(
        "Three entries on two live diamonds",
        json!({"diamonds":a,"delta":{"push":3,"live":2,"burn":0}}),
    );
    c.0.push(advance());
    c.reject(
        "Reject identical endpoints",
        submit("Same diamond move", MAIN, &[], vec![movement(a, a, 0)]),
        "cannot be the same",
    );
    c.send(
        "Move index zero to the end of the target",
        vec![movement(a, b, 0)],
    );
    c.state(
        "Both endpoints record this block",
        json!({"diamonds":both,"delta":{"move":1,"live":2,"burn":0}}),
    );
    verify(&mut c, &["beta"], &["gamma", "alpha"]);
    c.0.push(advance());
    let move_back = movement(b, a, 1);
    // Each failed child changes a record first, then expires. Its sibling must
    // observe the original record and original cooldown, and be billed once.
    let retry = |act: ActionData| select(1, 1, vec![all(vec![act.clone(), expired()]), act]);
    c.send(
        "Move back through a reverted child and its successful sibling",
        vec![retry(move_back)],
    );
    c.state(
        "Only committed moves count",
        json!({"diamonds":both,"delta":{"move":2,"live":2,"burn":0}}),
    );
    verify(&mut c, &["beta", "alpha"], &["gamma"]);
    c.0.push(advance());
    c.send(
        "AST edit charges exactly once after rollback",
        vec![retry(edit)],
    );
    c.state(
        "One edit at one hundredth of a coin",
        json!({"diamonds":a,"delta":{"edit":1,"burn":100_000_000}}),
    );
    verify(&mut c, &["delta", "alpha"], &["gamma"]);
    c.0.push(advance());
    c.reject(
        "VM caller lacks diamond owner's signature",
        submit("Unauthorized VM edit", "123456", &[], vec![vm_edit.clone()]),
        "signature verification failed",
    );
    c.send("Edit index one via the VM ACTION host", vec![vm_edit]);
    c.state(
        "Host edit preserves the previous entry and charges once",
        json!({"diamonds":a,"delta":{"edit":2,"burn":200_000_000}}),
    );
    verify(&mut c, &["delta", "echo"], &["gamma"]);
    c.0.push(advance());
    c.reject(
        "Drop below minimum cost",
        submit("Underpaid drop", MAIN, &[], vec![drop_entry(1)]),
        "drop cost",
    );
    c.send(
        "Drop index zero and compact the remaining entry",
        vec![drop_entry(2)],
    );
    c.state(
        "One drop with both diamonds still live",
        json!({"diamonds":a,"delta":{"drop":1,"live":2,"burn":400_000_000}}),
    );
    verify(&mut c, &["echo"], &["gamma"]);
    let empty = diamonds::next();
    c.reject(
        "Cleaning a list with an empty endpoint must be atomic",
        submit(
            "Mixed clean",
            MAIN,
            &[],
            vec![clean(&format!("{a},{empty}"))],
        ),
        "cannot find any inscriptions",
    );
    verify(&mut c, &["echo"], &["gamma"]);
    c.send("Clean both remaining entries", vec![clean(&both)]);
    c.state("Clean resets both heights and closes the inscription ledger",json!({
        "diamonds":both,"cleaned":true,"delta":{"push":3,"move":2,"edit":2,"drop":3,"clean":1,"live":0,"burn":20_400_000_000u64}
    }));
    verify(&mut c, &[], &[]);
    c.register(
        r,
        "CHACT.IN",
        "Inscription move, VM and AST edit, drop and batch clean",
    );
}

pub(super) fn inscription_tiers(r: &mut TestRegistry) {
    let d = diamonds::next();
    let mut c = Case::default();
    let push = |text: &str, ty: u8, cost: &str| {
        ActionData::new(
            32,
            "DiaInscPush",
            json!({
                "diamonds":d,"engraved_type":ty,"engraved_content":text,"protocol_cost":cost
            }),
        )
    };
    let advance = |blocks| TestStep::EnsureHeightAdvance {
        description: format!("Advance exactly {blocks} blocks"),
        blocks,
        password: MAIN.into(),
        fee: "1:248".into(),
        to: addr("123456"),
    };
    c.0.push(TestStep::EnsureMinHeight {
        description: "Initial inscription eligibility".into(),
        min_height: 200,
        password: MAIN.into(),
        fee: "1:248".into(),
        to: addr("123456"),
    });
    c.state(
        "Capture fee and inscription counters",
        json!({"snapshot":true}),
    );
    c.reject(
        "Reject 65-byte content",
        submit(
            "Overlong push",
            MAIN,
            &[],
            vec![push(&"X".repeat(65), 100, "0")],
        ),
        "size cannot exceed 64 bytes",
    );
    c.reject(
        "Type 100 requires printable content",
        submit("Unreadable text", MAIN, &[], vec![push("\u{1}", 100, "0")]),
        "readable string",
    );
    c.send(
        "Exactly 64 printable bytes",
        vec![push(&"X".repeat(64), 100, "0")],
    );
    c.0.push(advance(198));
    c.reject(
        "The next block is h+199",
        submit(
            "One block too early",
            MAIN,
            &[],
            vec![push("\u{1}", 101, "0")],
        ),
        "cooldown not met",
    );
    c.0.push(advance(1));
    c.send(
        "At h+200 a binary type accepts the same control byte",
        vec![push("\u{1}", 101, "0")],
    );
    for n in 3..=10 {
        c.0.push(advance(199));
        c.send(
            "Append at the first eligible height, still free",
            vec![push(&format!("entry{n}"), 1, "0")],
        );
    }
    c.state(
        "Ten real free writes, one live diamond",
        json!({"diamonds":d,"delta":{"push":10,"live":1,"burn":0}}),
    );
    c.0.push(advance(199));
    c.reject(
        "Eleventh write costs twice its average bid at unit 246",
        submit(
            "Underpaid tier one",
            MAIN,
            &[],
            vec![push("wrong", 1, "1:246")],
        ),
        "inscription cost expected",
    );
    c.send(
        "Pay the exact first-tier cost",
        vec![push("paid", 1, "2:246")],
    );
    c.state(
        "One fee burned for the valid eleventh entry",
        json!({"diamonds":d,"delta":{"push":11,"live":1,"burn":200_000_000}}),
    );
    let mut body = format!(
        "assert hacd_insc_num(\"{d}\") == 11\n\
                assert hacd_insc_get(\"{d}\",0 as u8) == \"{}\"\n\
                assert hacd_insc_get(\"{d}\",1 as u8) == 0x01\n",
        "X".repeat(64)
    );
    for n in 3..=10 {
        body += &format!(
            "assert hacd_insc_get(\"{d}\",{} as u8) == \"entry{n}\"\n",
            n - 1
        );
    }
    body += &format!("assert hacd_insc_get(\"{d}\",10 as u8) == \"paid\"");
    c.check(
        "No skipped height or rejected write changed the list",
        &body,
    );
    c.register(
        r,
        "CHACT.IN.FEE",
        "Inscription eligibility, text boundary and first paid tier",
    );
}

// Component only. TestContext supplies the old entries and a signature stub.
// The registered CHACT.IN.FEE case reaches the first paid tier by mining.
#[test]
fn inscription_fee_tiers_in_isolated_ledger() {
    use base::{ActionExec, context::TestContext};
    use field::{
        Amount, BytesW1, DiamondInscript, DiamondName, DiamondNameListMax200, DiamondSmelt,
        DiamondSto, Inscripts, Sign,
    };
    use protocol::mainnet::{
        inscription::HacdInscPush,
        state::{MintState, MintStateRead, MintTotal, balance_hac_set},
    };
    let owner = account(MAIN);
    let diamond = DiamondName::from_readable("WTYUIA").unwrap();
    // Average bid of 3. Expected fee in units of 10^-2 HAC.
    for (count, fee) in [
        (9, 0u64),
        (10, 6),
        (39, 6),
        (40, 15),
        (99, 15),
        (100, 30),
        (199, 30),
        (200, 30),
    ] {
        let mut ctx = TestContext::new(mainnet::params::address_policy());
        ctx.params = mainnet::params::param_table();
        ctx.env.height = 10_000;
        ctx.env.tx.main = owner;
        ctx.sign = Some(Sign {
            publickey: Default::default(),
            signature: Default::default(),
        });
        balance_hac_set(&mut ctx.state, &owner, &Amount::mei(1)).unwrap();
        let entry = DiamondInscript {
            engraved_type: 1.into(),
            content: BytesW1::from(b"old".to_vec()).unwrap(),
        };
        let before = DiamondSto {
            status: base::DIAMOND_STATUS_NORMAL,
            address: owner,
            prev_engraved_height: 9800.into(),
            inscripts: Inscripts::from(vec![entry; count]).unwrap(),
        };
        let mut state = MintState::wrap(&mut ctx.state);
        state.diamond_set(&diamond, &before);
        state.diamond_smelt_set(
            &diamond,
            &DiamondSmelt {
                diamond,
                number: 1.into(),
                born_height: 1.into(),
                born_hash: Default::default(),
                prev_hash: Default::default(),
                miner_address: owner,
                bid_fee: Amount::mei(1),
                nonce: Default::default(),
                average_bid_burn: 3.into(),
                life_gene: Default::default(),
            },
        );
        let push = |price| {
            HacdInscPush::new(
                DiamondNameListMax200::one(diamond).unwrap(),
                Amount::coin(price, 246).into(),
                1.into(),
                BytesW1::from(b"new".to_vec()).unwrap(),
            )
        };
        if fee > 0 {
            let (price, msg) = if count == 200 {
                (fee, "maximum inscriptions")
            } else {
                (fee - 1, "inscription cost expected")
            };
            let err = push(price).execute(&mut ctx).unwrap_err();
            assert!(err.msg.contains(msg), "count {count}: {err}");
            let read = MintStateRead::wrap(&ctx.state);
            assert_eq!(read.diamond(&diamond).unwrap().unwrap(), before);
            assert_eq!(read.balance_hac(&owner).unwrap(), Amount::mei(1));
            assert_eq!(read.get_mint_total().unwrap(), MintTotal::default());
        }
        if count == 200 {
            continue;
        }
        push(fee).execute(&mut ctx).unwrap();
        let read = MintStateRead::wrap(&ctx.state);
        let after = read.diamond(&diamond).unwrap().unwrap();
        assert_eq!(after.prev_engraved_height.uint(), 10_000);
        assert_eq!(after.inscripts.length(), count + 1);
        assert_eq!(after.inscripts.as_list()[count].content.as_ref(), b"new");
        assert_eq!(
            read.balance_hac(&owner).unwrap(),
            Amount::coin(100 - fee, 246)
        );
        let total = read.get_mint_total().unwrap();
        assert_eq!(total.dia_insc_push.uint(), 1);
        assert_eq!(
            total.diamond_insc_burn_238.uint(),
            u128::from(fee) * 100_000_000
        );
    }
}
