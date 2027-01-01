//! Execute each selected primary history and every auxiliary ID on fresh parents.
use super::{
    channels::*,
    diamonds::*,
    inscriptions::{edit, host_edit},
    *,
};
use std::collections::HashMap;
fn histories(
    topic: &str,
    table: &'static str,
    decision: usize,
    count: usize,
    run: impl Fn(&[&str]),
) {
    let mut selected = HashMap::new();
    for row in cases(topic) {
        let id = row[15].split(',').next().unwrap();
        assert!(selected.insert(id, (row[0], row[8])).is_none());
    }
    let mut tested = 0;
    for line in table.lines().skip(1) {
        let r = line.split('\t').collect::<Vec<_>>();
        tested += 1;
        assert_eq!(serial(r[0]), tested);
        if let Some((id, expect)) = selected.remove(r[0]) {
            verify(id, "BLOCK", || {
                note(format!("projection={}", r[0]));
                assert_eq!(expect, r[decision]);
                run(&r);
            });
        }
        let id = r[0];
        verify(id, "BLOCK", || {
            note(format!("projection={}", r[0]));

            run(&r);
        });
    }
    assert_eq!(tested, count);
    assert!(selected.is_empty(), "{selected:?}");
    finish()
}
fn num(r: &[&str], i: usize) -> u64 {
    r[i].parse().unwrap()
}
fn value(s: &str) -> Value {
    if s == "∅" {
        Value::Nil
    } else {
        Value::U8(s.parse().unwrap())
    }
}
pub(super) fn sponsor(
    c: &Chain,
    p: &Snap,
    out: &Snap,
    payer: Address,
    receipts: &[TxReceipt],
    blocks: u64,
    extra: u64,
    burn: u64,
) {
    let fees = FEE * receipts.len() as u64;
    let gas = check_fees(p, out, fees, fees, burn);
    let units = receipts.iter().map(|t| t.gas_charged as u64).sum::<u64>();
    assert_eq!(gas, PRICE * units);
    assert_eq!(zbal(out, payer), 100 * HAC - fees - gas - burn - extra);
    assert_eq!(zbal(out, c.miner), 8 * HAC * blocks + fees);
    assert_eq!(out.bind().height, p.bind().height + blocks);
}
fn tx_ids(out: &Snap, txs: &[Tx], start: u64, cut: bool, retained: usize) {
    let r = reader(out);
    let v = CoreStateRead::wrap(&r);
    for (j, t) in txs.iter().enumerate() {
        assert_eq!(
            v.tx_exist(&t.id()).unwrap().map(|n| n.uint()),
            (j < retained).then_some(start + u64::from(cut && j == 1))
        )
    }
}
fn attempts(r: &meter::Report) -> Vec<(usize, String)> {
    r.frames
        .iter()
        .map(|f| (f.sites.len(), format!("{:?}", f.returned)))
        .collect()
}
pub(super) struct History {
    pub out: Snap,
    pub receipts: Vec<TxReceipt>,
    pub reports: Vec<meter::Report>,
}
pub(super) fn run_pair(
    c: &Chain,
    p: &Snap,
    txs: &[Tx],
    cut: bool,
    verdict: &str,
    reason: &str,
    initial_probe: usize,
) -> History {
    let mut reports = vec![];
    let mut receipts = vec![];
    let mut tip = p.clone();
    for group in txs.chunks(if cut { 1 } else { 2 }) {
        let last = !cut || txs.len() == 1 || tip.bind().height != p.bind().height;
        let expected = if last { verdict } else { "ACCEPT" };
        let (out, rs) = verdict_with_receipts(c, &tip, group, expected, reason);
        for (j, _) in group.iter().enumerate() {
            if j + receipts.len() < initial_probe {
                continue;
            }
            let report = meter::trace(c, &tip, group, j);
            note(format!(
                "C/R/S/J={:?} frames={:?} error={:?}",
                report.cost,
                attempts(&report),
                report.error
            ));
            if let Some(receipt) = rs.get(j) {
                assert_eq!(report.used(), receipt.gas_used);
                assert!(report.error.is_none());
            }
            let stop = report.error.is_some();
            reports.push(report);
            if stop {
                break;
            }
        }
        receipts.extend(rs);
        tip = out;
    }
    History {
        out: tip,
        receipts,
        reports,
    }
}
#[test]
fn fractions() {
    let [a, r, p, f, m] = [
        "fraction A",
        "fraction R",
        "fraction P",
        "fraction F",
        "fraction M",
    ]
    .map(account);
    let c = Chain::new(addr(&m));
    let b = contract(&p, 1);
    let aa = addr(&a);
    let av = fit_addr(aa);
    let bv = fit_addr(b.to_addr());
    let base = init(&c, H + 1, &[(&p, 100 * HAC)]);
    let mut programs = HashMap::new();
    for method in ["HOST", "SOFT", "CHECK", "FLOOR"] {
        for site in ["NOW", "FINAL"] {
            let logic = match method {
                "HOST" => format!("var q = balance_fungible({av}, u64_to_fold64(1))"),
                _ => {
                    let soft = if method == "SOFT" {
                        "if hac_is_exact_zhu(amt) == false { return true }"
                    } else {
                        ""
                    };
                    let cvt = if method == "FLOOR" {
                        "hac_to_zhu"
                    } else {
                        "hac_to_zhu_checked"
                    };
                    format!(
                        "var coins = balance_coin({av})\nassert buf_left(12,coins) == 0x000000000000000000000000\nvar amt = buf_left_drop(12,coins)\n{soft}\nvar q = {cvt}(amt) as u64"
                    )
                }
            };
            let read = format!("{logic}\nstatus_put(\"k\",q)\nreturn nil");
            let (mut immediate, mut deferred) = (read.as_str(), "return nil");
            if site == "FINAL" {
                immediate = "defer(nil)\nreturn nil";
                deferred = &read
            }
            let src = format!(
                "contract Quote {{
                abstract PayableHAC(sender:address,amtin:bytes){{
                    assert sender == {av}
                    assert amtin == 0xf80101
                    {immediate}
                }}
                abstract Deferred(){{ {deferred} }}
            }}"
            );
            programs.insert((method, site), install(&base, b, &src));
        }
    }
    let main = main_src(&format!(
        "transfer_hac_from_to({av},{bv},0xf80101)\nreturn nil"
    ));
    let t = tx(
        3,
        &[&p, &a],
        zhu(FEE),
        99,
        2,
        vec![req(&[&a]), select(1, 1, vec![main, pay(addr(&f), zhu(1))])],
    );
    let make_close = |gift| {
        let mut acts = vec![close()];
        if gift {
            acts.push(pay(aa, Amount::small(9, 239)))
        }
        tx(2, &[&p, &a, &r], zhu(FEE), 0, 1, acts)
    };
    let closings = [make_close(false), make_close(true)];
    histories(
        "FRC",
        include_str!("../../../semantics/hvm/fractions.tsv"),
        17,
        192,
        |row| {
            let h = H + num(row, 2);
            let fine = row[1] == "FINE";
            let first = opened(
                aa,
                addr(&r),
                if fine {
                    Amount::small(10, 247)
                } else {
                    Amount::mei(1)
                },
                Amount::zero(),
                H,
                1,
            );
            let parent = advance(
                &load(&programs[&(row[4], row[5])], &first, 10_000_000_000),
                h,
            );
            assert_eq!(
                first.left_bill.balance.hacash.encode(),
                if fine { [247, 1, 10] } else { [248, 1, 1] }
            );
            let next = row[6] == "NEXT";
            let why = match row[13] {
                "native fault" => "zhu|exact|native|precision|convert|fraction",
                "host fault" => "zhu|exact|precision|fraction|fungible",
                "late refusal" => "revert|deferred|return",
                _ => "",
            };
            let txs = [closings[usize::from(num(row, 3) > 0)].clone(), t.clone()];
            let History {
                out,
                receipts,
                reports,
            } = run_pair(&c, &parent, &txs, next, row[17], why, 1);
            let gain = num(row, 8);
            assert_eq!(gain + num(row, 3), num(row, 9));
            assert_eq!(
                (num(row, 10), num(row, 11)),
                (num(row, 9) / 10, num(row, 9) % 10)
            );
            let survived = (num(row, 18) + num(row, 19)) as usize;
            assert_eq!(receipts.len(), survived);
            tx_ids(&out, &txs, h, next, survived);
            let mut totals = mint(&parent);
            let end = if num(row, 18) == 1 {
                totals.channel_deposit_238 = Default::default();
                totals.opening_channel = Default::default();
                totals.channel_interest_238 = field::Uint8::from(num(row, 26));
                totals.channel_close_total = field::Uint8::from(1);
                totals.channel_closed_hac_volume_238 = field::Uint12::from(10_000_000_000);
                closed(first, h)
            } else {
                first
            };
            assert_eq!(channel(&out), Some(end));
            assert_eq!(mint(&out), totals);
            assert_eq!(
                units(&recon(&out).channel_interest, 238),
                num(row, 26) as u128
            );
            assert_eq!(at(&out, aa, 239), num(row, 21) as u128);
            assert_eq!(at(&out, b.to_addr(), 239), num(row, 22) as u128);
            assert_eq!(zbal(&out, addr(&f)), num(row, 23));
            assert_eq!(zbal(&out, addr(&r)), 0);
            let quote = if row[24] == "∅" {
                Value::Nil
            } else {
                Value::U64(num(row, 24))
            };
            status(&out, b, &[("k", quote)]);
            let fees = survived as u64 * FEE;
            let gas = check_fees(&parent, &out, fees, fees, 0);
            assert_eq!(
                gas,
                receipts
                    .iter()
                    .map(|t| t.gas_charged as u64 * PRICE)
                    .sum::<u64>()
            );
            assert_eq!(
                at(&out, addr(&p), 239),
                ((100 * HAC - fees - gas - num(row, 23)) * 10 - num(row, 27)) as u128
            );
            assert_eq!(zbal(&out, c.miner), 8 * HAC * num(row, 20) + fees);
            let diag = &reports[0];
            assert_eq!(diag.error.is_some(), row[17] == "REJECT");
            assert_eq!(diag.cost[2], num(row, 16) as i64);
            assert_eq!(diag.cost[3], 40 * num(row, 14) as i64);
            assert_eq!(diag.frames.len(), 2 + num(row, 15) as usize);
            if row[4] != "HOST" {
                let raw = Amount::coin(num(row, 9), 239).encode();
                let mut full = vec![0; 12];
                full.extend_from_slice(&raw);
                note(format!("expected balance suffix={}", hex::encode(&raw)));
                assert!(
                    diag.frames
                        .iter()
                        .flat_map(|f| &f.sites)
                        .filter_map(|s| s.resumed.as_ref())
                        .flatten()
                        .any(|v| matches!(v,Value::Bytes(b) if b==&full)),
                    "missing BalanceCoin observation"
                );
            }
        },
    );
}

fn refusal(yes: bool) -> &'static str {
    if yes { "return true" } else { "return nil" }
}

#[test]
fn custody() {
    let [a, b, p, f, m] = [
        "holding A",
        "holding B",
        "holding P",
        "holding F",
        "holding M",
    ]
    .map(account);
    let c = Chain::new(addr(&m));
    let ctr = contract(&p, 1);
    let aa = addr(&a);
    let bb = addr(&b);
    let cc = ctr.to_addr();
    let base = init(&c, H, &[(&p, 100 * HAC)]);
    let (av, bv, cv) = (fit_addr(aa), fit_addr(bb), fit_addr(cc));
    let x = name(2).to_readable();
    let mut programs = HashMap::new();
    for mode in ["ok", "receive", "permit", "resume", "late"] {
        let checks = |owner: Address, ids: &[u32], key: &str| {
            format!("assert hacd_owner_addrs(0x01 ++ \"{x}\") == ({} as bytes)
                assert balance_fungible({cv},u64_to_fold64(3)) == {}
                assert hacd_insc_num(\"{x}\") == 1
                var item = hacd_insc_get(\"{x}\",0 as u8)
                if item == \"ol\" {{ status_put(\"{key}\",0 as u8) }} else {{ assert item == \"ok\"\nstatus_put(\"{key}\",1 as u8) }}",fit_addr(owner),ids.len())
        };
        let src = format!(
            "contract Custody {{
            abstract PayableHACD(sender:address,n:u32,names:bytes){{
                assert sender == {av}
                assert n == 1
                assert names == \"{x}\"
                assert balance_fungible({av},u64_to_fold64(3)) == {}
                {}
                defer(nil)
                {}
            }}
            abstract PermitHACD(to:address,n:u32,names:bytes){{
                assert to == {bv}
                assert n == 1
                assert names == \"{x}\"
                assert balance_fungible({bv},u64_to_fold64(3)) == {}
                {}
                {}
            }}
            abstract Deferred(){{ {}\n{} }}
        }}",
            2,
            checks(cc, &[5, 2], "i"),
            refusal(mode == "receive"),
            2,
            checks(bb, &[5], "o"),
            refusal(mode == "permit"),
            checks(bb, &[5], "z"),
            refusal(mode == "late")
        );
        programs.insert(mode, install(&base, ctr, &src));
    }
    let action_x = format!("transfer_hacd_from_to({av},{cv},0x01 ++ \"{x}\")\n");
    let action_y = format!("transfer_hacd_from_to({cv},{bv},0x01 ++ \"{x}\")\n");
    let edit_x = host_edit(2);
    histories(
        "HLD",
        include_str!("../../../semantics/hvm/custody.tsv"),
        8,
        100,
        |r| {
            let parent = seed(
                &programs[r[4]],
                &[(aa, &[1, 2, 3]), (bb, &[4]), (cc, &[5])],
                &[(2, H - num(r, 2), vec![content(1, b"ol")])],
            );
            let sign = if r[3] == "yes" {
                vec![&p, &a, &b]
            } else {
                vec![&p, &a]
            };
            let body = match r[1] {
                "BEFORE" => format!("{edit_x}{action_x}{action_y}"),
                "HELD" => format!("{action_x}{edit_x}{action_y}"),
                "AFTER" => format!("{action_x}{action_y}{edit_x}"),
                _ => format!("{action_x}{action_y}"),
            } + refusal(r[4] == "resume");
            let mut txs = vec![tx(
                3,
                &sign,
                zhu(FEE),
                99,
                1,
                vec![
                    req(&sign[1..]),
                    select(1, 1, vec![main_src(&body), pay(addr(&f), zhu(1))]),
                ],
            )];
            let next = r[1] == "NEXT";
            if (next || r[1] == "SAME") && r[4] != "late" {
                txs.push(tx(
                    3,
                    &sign,
                    zhu(FEE),
                    99,
                    2,
                    vec![req(&sign[1..]), edit(2, 0, 10, content(1, b"ok"))],
                ))
            }
            let why = match r[7] {
                "cooldown" => "cooldown",
                "contract owner" => "privakey",
                "missing B" => "sign",
                "late refusal" => "deferred|revert|return",
                _ => "",
            };
            let History {
                out,
                receipts,
                reports,
            } = run_pair(&c, &parent, &txs, next, r[8], why, 0);
            let ids = match r[9] {
                "T" => 1,
                "TJ" => 2,
                _ => 0,
            };
            assert_eq!(receipts.len(), ids);
            tx_ids(&out, &txs, H, next, ids);
            let as_list = |s: &str| {
                s.bytes()
                    .map(|b| match b {
                        b'a' => 1,
                        b'x' => 2,
                        b'b' => 3,
                        b'y' => 4,
                        b'd' => 5,
                        _ => unreachable!(),
                    })
                    .collect::<Vec<_>>()
            };
            for (k, a) in [aa, bb, cc].into_iter().enumerate() {
                rights(&parent, &out, a, &as_list(r[k + 12]))
            }
            let owner = if r[11] == "A" { aa } else { bb };
            assert_eq!(
                read(&out, 2),
                primary(owner, num(r, 16), vec![content(1, r[15].as_bytes())])
            );
            assert_eq!(num(r, 17), num(r, 16) + 200);
            status(
                &out,
                ctr,
                &[
                    ("i", value(r[18])),
                    ("o", value(r[19])),
                    ("z", value(r[20])),
                ],
            );
            let fallback = num(r, 21);
            let burn = num(r, 22);
            sponsor(
                &c,
                &parent,
                &out,
                addr(&p),
                &receipts,
                num(r, 10),
                fallback,
                burn / 100,
            );
            assert_eq!(zbal(&out, addr(&f)), fallback);
            let mut t = mint(&parent);
            t.dia_insc_edit = field::Uint8::from(num(r, 23));
            t.diamond_insc_burn_238 = field::Uint12::from(burn as u128);
            assert_eq!(mint(&out), t);
            let evs = business_events(&receipts);
            assert_eq!(evs.len(), num(r, 23) as usize);
            if let Some(event) = evs.first() {
                assert!(
                    matches!(event,MainnetEvent::InscriptionEdit(e) if e.owner==if r[6]=="B"{bb}else{aa}&&e.payer==addr(&p))
                )
            }
            let local = |at: usize| reports.iter().map(|d| d.cost[at] as u64).sum::<u64>();
            assert_eq!(local(2), num(r, 27));
            let frames = reports.iter().map(|d| d.frames.len()).sum::<usize>();
            assert_eq!(48 + (frames - 1) as u64 * 80, num(r, 24));
            let top = matches!(r[1], "SAME" | "NEXT");
            assert_eq!(local(3), num(r, 25) + if top { num(r, 26) } else { 0 });
            if !top {
                assert!(local(1) >= num(r, 26))
            }
            assert!(reports.last().unwrap().error.is_some() == (r[8] == "REJECT"));
            let q = tx(
                3,
                &[&p, if r[11] == "A" { &a } else { &b }],
                zhu(FEE),
                99,
                3,
                vec![
                    req(&[if r[11] == "A" { &a } else { &b }]),
                    edit(2, 0, 10, content(1, b"ok")),
                ],
            );
            let tip = decide(&c, &advance(&out, num(r, 28)), &[q], "ACCEPT", "");
            assert_eq!(read(&tip, 2).prev_engraved_height.uint(), num(r, 28));
        },
    );
}

fn proof(payer: Address, to: Address) -> (Address, Act) {
    let policy = mainnet::params::address_policy();
    let src = format!(
        "param {{ witness kind target amount rest }}
        assert witness == 0xaa
        assert tx_main_addr() == {}
        assert kind == (14 as u16)
        assert target == {}
        assert amount == 0xf80102
        assert rest is nil
        return nil",
        fit_addr(payer),
        fit_addr(to)
    );
    let ir = vm::lang::lang_to_ircode(&src, &policy).unwrap();
    let leaf = vm::action::P2shLeafSpec {
        adrlibs: Default::default(),
        codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
        lockbox: field::BytesW2::from(vm::ir::convert_ir_to_bytecode(&ir).unwrap()).unwrap(),
    };
    let tree = vm::action::P2shTool::build_canonical_tree(vec![leaf], &policy).unwrap();
    let (a, proof) = fullnodetest::wire::checked_unlock(
        &tree,
        900000,
        0,
        field::BytesW2::from(vec![0xaa]).unwrap(),
    )
    .unwrap();
    (a, Act::P2SHScriptProve(proof))
}

fn title_program(policy: &str, payer: Address, script: Address, buyer: Address) -> String {
    let pay = fit_addr(payer);
    let s = fit_addr(script);
    let c = fit_addr(buyer);
    let owner = format!(
        "hacd_owner_addrs(0x01 ++ \"{}\") == ({c} as bytes)",
        name(1).to_readable()
    );
    let vote = match policy {
        "COUNT" => "if n == 0 { return true }",
        "NAME" => "if mine == false { return true }",
        _ => "",
    };
    let veto = if policy == "VETO" {
        "if mine == false { return true }"
    } else {
        ""
    };
    let choose = match policy {
        "CLOSE" => "if d == 0 { return 2 }".to_string(),
        "LIVE" => format!("if ({owner}) == false {{ return 2 }}"),
        _ => String::new(),
    };
    format!(
        "contract Title {{
        abstract PayableHAC(sender:address,amount:bytes){{
            assert sender == {s}
            assert amount == 0xf80102
            var n = balance_fungible({c},u64_to_fold64(3)) as u8
            var mine = {owner}
            if mine {{ status_put(\"k\",(n + 2) as u8) }} else {{ status_put(\"k\",n) }}
            defer(nil)
            {vote}
            return nil
        }}
        abstract Deferred(){{
            var mine = {owner}
            if mine {{ status_put(\"d\",1 as u8) }} else {{ status_put(\"d\",0 as u8) }}
            {veto}
            return nil
        }}
        function external choose() -> u8 {{
            var d = status_get(\"d\")
            var r = status_get(\"r\")
            if d is nil {{ return 0 }}
            if r is not nil {{ return 0 }}
            {choose}
            return 1
        }}
        abstract PermitHAC(target:address,amount:bytes){{
            assert tx_main_addr() == {pay}
            assert amount == 0xf80102
            var choice = self:choose()
            assert choice != 0
            if choice == 1 {{ assert target == {c} }} else {{ assert target == {s} }}
            status_put(\"r\",choice)
            if tx_message_single() == 0x02 {{ return 1 as u8 }}
            return nil
        }}
    }}"
    )
}
fn maker(user: &Account, cells: Vec<protocol::tex::TexCell>) -> Act {
    Act::TexCellExecute(
        protocol::tex::TexCellExecute::create_signed(addr(user), cells, user).unwrap(),
    )
}
#[test]
fn titles() {
    use field::Fold64;
    use protocol::tex::TexCell::*;
    let [p, d, c, v, f, m] = [
        "title P", "title D", "title C", "title V", "title F", "title M",
    ]
    .map(account);
    let chain = Chain::new(addr(&m));
    let ctr = contract(&p, 7);
    let a = ctr.to_addr();
    let (s, w) = proof(addr(&p), a);
    let base = init(&chain, 900000, &[(&p, 100 * HAC), (&c, 9), (&v, 9)]);
    let base = seed(&fund(&base, s, 9 * HAC), &[(addr(&d), &[1, 2])], &[]);
    let mut programs = HashMap::new();
    for policy in ["COUNT", "NAME", "CLOSE", "LIVE", "VETO"] {
        programs.insert(
            policy,
            install(&base, ctr, &title_program(policy, addr(&p), s, addr(&c))),
        );
    }
    let av = fit_addr(a);
    let cv = fit_addr(addr(&c));
    let sv = fit_addr(s);
    let booking = select(
        1,
        1,
        vec![
            main_src(&format!(
                "transfer_hac_from_to({sv},{av},0xf80102)\nreturn nil"
            )),
            pay(addr(&f), zhu(1)),
        ],
    );
    let claim = select(
        1,
        1,
        vec![
            main_src(&format!(
                "lib X = 1: {}
        var choice = X:choose()
        if choice == 0 {{ return true }}
        if choice == 1 {{
            transfer_hac_from_to({av},{cv},0xf80102)
        }} else {{
            transfer_hac_from_to({av},{sv},0xf80102)
        }}
        if tx_message_single() == 0x01 {{ return true }}
        return nil",
                ctr.to_readable()
            )),
            pay(addr(&f), zhu(2)),
        ],
    );
    let mut claims = HashMap::new();
    for n in 0..=2 {
        for x in 0..3 {
            let mut acts = vec![Act::Message(protocol::guard::Message::new(
                field::BytesW1::from(vec![n]).unwrap(),
            ))];
            let mut who = vec![&p];
            if x != 0 {
                let (src, dst) = if x == 1 { (&c, &v) } else { (&v, &c) };
                who.push(src);
                acts.push(send(addr(src), addr(dst), 1));
            }
            acts.push(claim.clone());
            claims.insert(
                (n, x),
                signed(3, &who, &[addr(&p), a], zhu(FEE), 99, NOW - 3, acts),
            );
        }
    }
    let recovery = signed(
        3,
        &[&p],
        &[addr(&p), a],
        zhu(FEE),
        99,
        NOW - 1,
        vec![
            Act::Message(protocol::guard::Message::new(
                field::BytesW1::from(vec![0]).unwrap(),
            )),
            claim,
        ],
    );
    let mut sales = HashMap::new();
    let buy = |who: &Account, z| {
        maker(
            who,
            vec![
                DiaGet { dianum: 1 },
                ZhuPay {
                    haczhu: Fold64::from(z).unwrap(),
                },
            ],
        )
    };
    let bc = buy(&c, 3);
    let bv = buy(&v, 4);
    for ab in [false, true] {
        for gap in [false, true] {
            let sell = maker(
                &d,
                vec![
                    DiaPay {
                        diamonds: batch(if ab { &[1, 2] } else { &[2, 1] }),
                    },
                    ZhuGet {
                        haczhu: Fold64::from(if gap { 8 } else { 7 }).unwrap(),
                    },
                ],
            );
            for first in [false, true] {
                for early in [false, true] {
                    for hand in [false, true] {
                        let mut acts = vec![w.clone()];
                        if early {
                            acts.push(booking.clone())
                        }
                        acts.push(sell.clone());
                        if first {
                            acts.extend([bc.clone(), bv.clone()])
                        } else {
                            acts.extend([bv.clone(), bc.clone()])
                        }
                        if !early {
                            acts.push(booking.clone())
                        }
                        let mut who = vec![&p];
                        if hand {
                            let (src, dst) = if first == ab { (&c, &v) } else { (&v, &c) };
                            who.push(src);
                            acts.push(send(addr(src), addr(dst), 1));
                        }
                        sales.insert(
                            (ab, gap, first, early, hand),
                            tx(3, &who, zhu(FEE), 99, 1, acts),
                        );
                    }
                }
            }
        }
    }
    histories(
        "TTL",
        include_str!("../../../semantics/hvm/titles.tsv"),
        14,
        960,
        |r| {
            let parent = &programs[r[5]];
            let ab = r[1] == "ab";
            let first = r[2] == "CV";
            let early = r[3] == "early";
            let hand = r[4] == "inT";
            let cut = r[6] == "1";
            let gap = r[7] == "gap";
            let owner = if ab == first { 1 } else { 2 };
            let t = &sales[&(ab, gap, first, early, hand)];
            let signal = match r[7] {
                "soft" => 1,
                "hard" => 2,
                _ => 0,
            };
            let j = &claims[&(signal, if r[4] == "inJ" { owner } else { 0 })];
            let mut txs = vec![t.clone()];
            if !cut || !matches!(r[13], "TEX residual" | "T Deferred") {
                txs.push(j.clone())
            }
            let why = match r[13] {
                "TEX residual" => "coin settlement",
                "T Deferred" => "deferred|revert|return",
                "J Permit" => "permit|return|fault|abort",
                _ => "",
            };
            let History {
                out,
                receipts,
                reports,
            } = run_pair(&chain, parent, &txs, cut, r[14], why, 0);
            let survived = match r[15] {
                "TJ" => 2,
                "T" => 1,
                "∅" => 0,
                _ => unreachable!(),
            };
            assert_eq!(receipts.len(), survived);
            tx_ids(&out, &txs, 900000, cut, survived);
            let ids = |s: &str| -> &[u32] {
                match s {
                    "ab" => &[1, 2],
                    "ba" => &[2, 1],
                    "a" => &[1],
                    "b" => &[2],
                    "∅" => &[],
                    _ => unreachable!(),
                }
            };
            let people = [addr(&d), addr(&c), addr(&v)];
            for (i, user) in people.into_iter().enumerate() {
                rights(parent, &out, user, ids(r[17 + i]));
                assert_eq!(zbal(&out, user), num(r, 20 + i));
            }
            assert_eq!(mint(&out), mint(parent));
            assert_eq!(zbal(&out, s), num(r, 23) * HAC);
            assert_eq!(zbal(&out, a), num(r, 24) * HAC);
            assert_eq!(zbal(&out, addr(&f)), num(r, 25));
            status(
                &out,
                ctr,
                &[
                    ("k", value(r[26])),
                    ("d", value(r[27])),
                    ("r", value(r[28])),
                ],
            );
            sponsor(
                &chain,
                parent,
                &out,
                addr(&p),
                &receipts,
                num(r, 16),
                num(r, 25),
                0,
            );
            let sum = |k: usize| reports.iter().map(|r| r.cost[k]).sum::<i64>();
            assert_eq!(sum(3), 40 * num(r, 32) as i64);
            assert_eq!(sum(2), num(r, 34) as i64);
            let charged = reports
                .iter()
                .take(receipts.len())
                .map(|r| r.cost[2])
                .sum::<i64>();
            assert_eq!(charged, num(r, 35) as i64);
            let mut entries = 0;
            if !gap || early {
                entries += 192
            }
            if r[10] != "-" {
                entries += 80
            }
            if reports.len() == 2 {
                entries += 48
            }
            if r[12] != "-" {
                entries += 80
            }
            assert_eq!(entries, num(r, 33));
            if survived > 0 {
                let entitled = if (owner == 1) ^ hand { 2u64 } else { 0 };
                let paid = (zbal(&out, addr(&c)) - 6) / HAC;
                assert_eq!(entitled.saturating_sub(paid), num(r, 29));
                assert_eq!(paid.saturating_sub(entitled), num(r, 30));
                assert_eq!(paid + num(r, 23) + num(r, 24), 9)
            }
            if r[31] == "reserve open" {
                let pay_c = match r[5] {
                    "LIVE" => r[18].contains('a'),
                    "CLOSE" => r[27] == "1",
                    _ => true,
                };
                let tip = decide(&chain, &out, std::slice::from_ref(&recovery), "ACCEPT", "");
                assert_eq!(zbal(&tip, a), 0);
                assert_eq!(zbal(&tip, s), if pay_c { 7 * HAC } else { 9 * HAC });
                assert_eq!(zbal(&tip, addr(&c)), if pay_c { 2 * HAC + 6 } else { 6 });
                status(
                    &tip,
                    ctr,
                    &[
                        ("k", value(r[26])),
                        ("d", value(r[27])),
                        ("r", Value::U8(if pay_c { 1 } else { 2 })),
                    ],
                );
            }
        },
    );
}
// Supplemental custody and title program deployment. The five old names,
// inscription and seller records remain separately qualified assumptions.
#[test]
fn signed_origin_custody_and_title() {
    let early = Chain::new(addr(&account("prior M")));
    let [a, b, p] = ["holding A", "holding B", "holding P"].map(account);
    let ctr = contract(&p, 1);
    let (aa, bb, cc) = (addr(&a), addr(&b), ctr.to_addr());
    let (av, bv, cv) = (fit_addr(aa), fit_addr(bb), fit_addr(cc));
    let x = name(2).to_readable();

    for mode in ["ok", "receive", "permit", "resume", "late"] {
        let checks = |owner: Address, ids: &[u32], key: &str| {
            format!("assert hacd_owner_addrs(0x01 ++ \"{x}\") == ({} as bytes)
                assert balance_fungible({cv},u64_to_fold64(3)) == {}
                assert hacd_insc_num(\"{x}\") == 1
                var item = hacd_insc_get(\"{x}\",0 as u8)
                if item == \"ol\" {{ status_put(\"{key}\",0 as u8) }} else {{ assert item == \"ok\"\nstatus_put(\"{key}\",1 as u8) }}",fit_addr(owner),ids.len())
        };
        let src = format!(
            "contract Custody {{
            abstract PayableHACD(sender:address,n:u32,names:bytes){{
                assert sender == {av}
                assert n == 1
                assert names == \"{x}\"
                assert balance_fungible({av},u64_to_fold64(3)) == {}
                {}
                defer(nil)
                {}
            }}
            abstract PermitHACD(to:address,n:u32,names:bytes){{
                assert to == {bv}
                assert n == 1
                assert names == \"{x}\"
                assert balance_fungible({bv},u64_to_fold64(3)) == {}
                {}
                {}
            }}
            abstract Deferred(){{ {}\n{} }}
        }}",
            2,
            checks(cc, &[5, 2], "i"),
            refusal(mode == "receive"),
            2,
            checks(bb, &[5], "o"),
            refusal(mode == "permit"),
            checks(bb, &[5], "z"),
            refusal(mode == "late")
        );

        verify(&format!("ORIGIN.HLD.{mode}"), "BLOCK", || {
            let base = init(&early, H - 2, &[(&p, 1000 * HAC)]);
            crate::books::origin::deployed(&early, &base, &p, 1, &src, vec![], 100 * HAC);
        });
    }
    let [p, c] = ["title P", "title C"].map(account);
    let (s, _) = proof(addr(&p), contract(&p, 7).to_addr());
    for policy in ["COUNT", "NAME", "CLOSE", "LIVE", "VETO"] {
        verify(&format!("ORIGIN.TTL.{policy}"), "BLOCK", || {
            let base = init(&early, 899998, &[(&p, 1000 * HAC)]);
            let src = title_program(policy, addr(&p), s, addr(&c));
            crate::books::origin::deployed(&early, &base, &p, 7, &src, vec![], 100 * HAC);
        });
    }
    finish();
}
