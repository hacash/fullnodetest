use super::{issuance::*, *};
use field::{BytesW1, Uint8, Uint12};
use protocol::guard::Message;
use std::collections::HashMap;
pub fn reg(p: &Snap, s: u64, issuer: Address, q: u64, groups: &[(Address, u64)]) -> Snap {
    let mut m = meta(s, issuer, q);
    if s == 1025 || s == 1026 {
        let symbol = if s == 1025 { "X" } else { "Y" };
        m.ticket = BytesW1::from(symbol.as_bytes().to_vec()).unwrap();
        m.name = BytesW1::from(format!("Token{symbol}").into_bytes()).unwrap();
    }
    let mut out = set(p, &base::corestate::asset_key(&fold(s)), m.encode());
    let mut t = mint(p);
    t.created_asset = Uint8::from(t.created_asset.uint() + 1);
    t.asset_issue_burn_238 = Uint12::from(t.asset_issue_burn_238.uint() + 80_000_000_000);
    out = set(&out, MintStateRead::TOTAL_KEY, t.encode());
    for &(a, n) in groups {
        if n == 0 {
            continue;
        }
        let mut b = balance(&out, a);
        b.assets.push(atom(s, n)).unwrap();
        out = put_balance(&out, a, b)
    }
    out
}
pub fn amount(out: &Snap, a: Address, s: u64) -> u64 {
    balance(out, a)
        .asset(fold(s))
        .map_or(0, |x| x.amount.uint())
}
pub fn msg(data: &[u8]) -> Act {
    Act::Message(Message::new(BytesW1::from(data.to_vec()).unwrap()))
}
pub fn group(v: Vec<Act>) -> mainnet::AstSelect {
    let n = v.len() as u8;
    mainnet::AstSelect {
        exe_min: n,
        exe_max: n,
        actions: v,
    }
}
pub fn rows(topic: &str, run: impl Fn(usize, &[&str])) {
    for r in cases(topic) {
        verify(r[0], "BLOCK", || run(serial(r[0]), &r));
    }
    finish();
}
// Every frozen auxiliary row is executed in its own verify scope, including
// rows linked from one or more primary predictions. RDM intervals contribute
// both endpoints. Explicit point predictions retain their own filler amount.
pub fn project(topic: &str, table: &'static str, run: impl Fn(&[&str], Option<u64>)) {
    let mut lines = table.lines();
    let verdict = lines
        .next()
        .unwrap()
        .split('\t')
        .position(|x| x == "decision")
        .unwrap();
    let rows = lines
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    for r in cases(topic) {
        let key = r[15].split([',', ' ']).next().unwrap();
        let x = &rows[serial(key) - 1];
        verify(r[0], "BLOCK", || {
            note(format!("projection={key}"));
            assert_eq!(key, x[0]);
            assert_eq!(r[8], x[verdict]);
            run(x, (topic == "RDM").then(|| counts(r[7])[0]))
        });
    }
    for (j, x) in rows.iter().enumerate() {
        assert_eq!(serial(x[0]), j + 1);
        verify(x[0], "BLOCK", || {
            note(format!("projection={} topic={topic}", x[0]));
            if topic == "RDM" {
                let (lo, hi) = (n(x, 4), n(x, 5));
                run(x, Some(lo));
                if hi != lo {
                    run(x, Some(hi))
                }
            } else {
                run(x, None)
            }
        });
    }
    finish()
}
pub fn n(r: &[&str], k: usize) -> u64 {
    r[k].parse()
        .unwrap_or_else(|_| panic!("{} field {} value {}", r[0], k, r[k]))
}
pub fn byte(s: &str) -> Value {
    match s {
        "-" | "∅" | "." => Value::Nil,
        _ => Value::U8(s.parse().unwrap()),
    }
}
pub fn counts(s: &str) -> Vec<u64> {
    s.split(|v: char| !v.is_ascii_digit())
        .filter_map(|d| d.parse().ok())
        .collect()
}
pub fn meter_note(r: &meter::Report) {
    note(format!(
        "meter={:?} rebate={} error={:?}",
        r.cost, r.rebate, r.error
    ))
}
// Reconstruct the ordered payment schedule without using the runtime gas
// table. Local usage identifies which edge or surcharge could not be paid.
fn gate_path(budget: &[&str], used: u64) {
    let (b, x, q, limit) = (n(budget, 1), n(budget, 2), n(budget, 3), n(budget, 5));
    let route = if b + x > q {
        "Y"
    } else if b + x == q {
        "YW"
    } else if b > 0 {
        "Z"
    } else {
        "ZW"
    };
    assert_eq!(route, budget[6]);
    let mut edges = vec![
        ("I.edge", 40),
        ("condition", 40),
        ("X.edge", 40),
        ("X.charge", if x < 32 { 234 } else { 243 }),
        ("first.floor", 40),
    ];
    if b + x >= q {
        edges.extend([
            ("Y.group", 40),
            ("Y.edge", 40),
            ("Y.charge", 234),
            ("Y.floor", 40),
        ]);
    } else {
        edges.extend([("Z.group", 40), ("Z.edge", 40), ("Z.floor", 40)]);
    }
    if route.ends_with('W') {
        edges.push(("W.edge", 40));
    }
    let mut total = 0;
    let mut stop = "-";
    for (at, cost) in edges {
        if total + cost > limit && stop == "-" {
            stop = at;
            assert_eq!(total, used);
        }
        total += cost;
    }
    assert_eq!(n(budget, 7), total);
    assert_eq!(budget[8], stop);
    if stop == "-" {
        assert_eq!(total, used)
    }
}
#[test]
fn gates() {
    let [a, b, c, d, m] = ["gate A", "gate B", "gate C", "gate D", "gate M"].map(account);
    let chain = Chain::new(addr(&m));
    let [aa, bb, cc, dd] = [&a, &b, &c, &d].map(addr);
    let historical = Chain::new(addr(&account("prior gate miner")));
    let issuer = account("prior gate sponsor");
    let mut openings = HashMap::new();
    for b in 0..=2 {
        let par = init(&historical, 899999, &[(&issuer, 100 * HAC)]);
        let mut actions = vec![issue(meta(1025, aa, 100), Amount::mei(8))];
        let mut signers = vec![&issuer];
        if b != 0 {
            actions.push(payment(addr(&issuer), aa, bb, 1025, b));
            signers.push(&a);
        }
        let tip = decide(
            &historical,
            &par,
            &[tx(2, &signers, Amount::mei(1), 0, 79, actions)],
            "ACCEPT",
            "",
        );
        assert_eq!(amount(&tip, aa, 1025), 100 - b);
        assert_eq!(amount(&tip, bb, 1025), b);
        openings.insert(b, tip);
    }
    let gates = include_str!("../../../semantics/catalog/gates.tsv")
        .lines()
        .skip(1)
        .map(|r| r.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let execute = |i: usize, budget: &[&str], cash: u64, decision: &str, late: Option<u64>| {
        let (b, x, q, gas) = (n(budget, 1), n(budget, 2), n(budget, 3), n(budget, 4));
        let dh = if i >= 56 { 9 } else { 0 };
        let p = fund(&fund(&openings[&b], aa, cash), dd, dh);
        let ff = |q| floor(bb, 1025, q);
        let branch = Act::AstIf(mainnet::AstIf::new(
            group(vec![payment(aa, aa, bb, 1025, x), ff(q)]),
            group(vec![payment(aa, aa, cc, 1025, 1), ff(q + 1)]),
            group(vec![pay(cc, zhu(1)), ff(1)]),
        ));
        let w = || pay(dd, zhu(2));
        let fallback = if i >= 56 {
            Act::TransferHacFrom(protocol::transfer::TransferHacFrom::new(dd.into(), zhu(2)))
        } else {
            w()
        };
        let mut actions = vec![select(1, 1, vec![branch, fallback])];
        if (46..=52).contains(&i) {
            actions.push(ff(late.unwrap()))
        }
        let sign = if i == 57 { vec![&a, &d] } else { vec![&a] };
        let focal_gate = actions[0].clone();
        let mut txs = vec![tx(3, &sign, zhu(FEE), gas as u8, 1, actions)];
        if (53..=55).contains(&i) {
            txs.push(tx(
                2,
                &[&a],
                zhu(FEE),
                0,
                2,
                vec![ff(if i == 55 { 1 } else { 2 }), w()],
            ))
        }
        let why = match i {
            37..=45 => "balance|insufficient",
            46..=55 => "floor",
            56 => "sign",
            _ => "gas|budget",
        };
        let split = matches!(i, 54 | 55);
        let (out, rs) = if split {
            let (one, mut events) = verdict_with_receipts(&chain, &p, &txs[..1], "ACCEPT", "");
            let (two, second) = verdict_with_receipts(&chain, &one, &txs[1..], decision, why);
            events.extend(second);
            (two, events)
        } else {
            verdict_with_receipts(&chain, &p, &txs, decision, why)
        };
        if i != 56 {
            let report = meter::measure(&chain, &p, &txs, 0);
            meter_note(&report);
            assert_eq!(report.used(), if i == 37 { 0 } else { n(budget, 9) as i64 });
            if i != 37 {
                gate_path(budget, report.used() as u64)
            }
            if i == 0 {
                assert_eq!(report.cost[..3], [0, 0, 0]);
                assert_eq!(report.rebate, 0);
                assert_eq!(report.error.is_some(), budget[10] == "REJECT");
            }
        }
        let kept = !rs.is_empty();
        let paid = FEE * rs.len() as u64;
        let burn = check_fees(&p, &out, paid, paid, 0);
        let mut aa_cash = cash;
        if kept {
            assert_eq!(rs[0].gas_charged as u64, n(budget, 9));
            assert_eq!(burn, n(budget, 19));
            let ev = events(&rs);
            assert!(ev.iter().any(|e|matches!(e,EventData::GasFee{payer,escrow,refund,burned} if *payer==aa && units(escrow,240)==(500*n(budget,5)) as u128 && units(refund,240)==n(budget,20) as u128 && units(burned,240)==burn as u128)));
            let choices = ev
                .iter()
                .filter_map(|e| {
                    if let EventData::AstSelect { selected, .. } = e {
                        Some(hex::encode(selected))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let expected = match budget[6] {
                "Y" => vec!["03", "03", "01"],
                "Z" => vec!["03", "01"],
                _ => vec!["02"],
            };
            assert_eq!(choices, expected);
            assert_eq!(choices.last().unwrap(), budget[11]);
            aa_cash -= paid + burn + n(budget, 16) + n(budget, 17) + if i == 55 { 2 } else { 0 };
        }
        assert_eq!(zbal(&out, aa), aa_cash);
        assert_eq!(zbal(&out, cc), if kept { n(budget, 16) } else { 0 });
        assert_eq!(
            zbal(&out, dd),
            dh + if kept { n(budget, 17) } else { 0 } + if i == 55 { 2 } else { 0 }
        );
        assert_eq!(
            zbal(&out, chain.miner),
            8 * HAC * (out.bind().height - p.bind().height) + paid
        );
        for (j, who) in [aa, bb, cc].into_iter().enumerate() {
            assert_eq!(
                amount(&out, who, 1025),
                if kept {
                    n(budget, j + 12)
                } else {
                    [100 - b, b, 0][j]
                }
            )
        }
        note(format!(
            "{} first unpaid={} prefix={}",
            budget[0], budget[8], budget[9]
        ));
        if i != 0 {
            audit::gate_control(i, &chain, &p, &out, [&a, &d], [bb, cc], &focal_gate, gas as u8, cash, budget);
            let amount_b = amount(&out, bb, 1025);
            let amount_c = amount(&out, cc, 1025);
            probe(
                &chain,
                &out,
                &format!(
                    "assert balance_fungible({},u64_to_fold64(1025)) == ({amount_b} as u64)\nassert balance_fungible({},u64_to_fold64(1025)) == ({amount_c} as u64)",
                    fit_addr(bb),
                    fit_addr(cc)
                ),
            );
            let above = tx(2, &[&a], zhu(FEE), 0, 86, vec![ff(amount_b + 1), w()]);
            decide(&chain, &out, &[above], "REJECT", "floor");
            if amount_b > 0 && zbal(&out, aa) >= FEE + 2 {
                decide(
                    &chain,
                    &out,
                    &[tx(2, &[&a], zhu(FEE), 0, 87, vec![ff(amount_b), w()])],
                    "ACCEPT",
                    "",
                );
            }
        }
        if i == 0 {
            assert_eq!(zbal(&out, aa), n(budget, 15));
            assert_eq!(zbal(&out, chain.miner), n(budget, 18));
            assert_eq!(burn, n(budget, 19));
            assert_eq!(
                out.bind().height,
                if budget[21] == "-" {
                    899999
                } else {
                    n(budget, 21)
                }
            );
        }
    };
    for r in cases("GAT") {
        let pre = counts(r[6]);
        let [b, x, gas] = pre[..3].try_into().unwrap();
        let q = counts(r[7])[0];
        let budget = gates
            .iter()
            .find(|v| [n(v, 1), n(v, 2), n(v, 3), n(v, 4)] == [b, x, q, gas])
            .unwrap();
        let i = serial(r[0]);
        let cash = if (37..=45).contains(&i) {
            pre[3]
        } else {
            10 * HAC
        };
        verify(r[0], "BLOCK", || {
            execute(i, budget, cash, r[8], counts(r[7]).get(1).copied())
        });
    }
    for budget in gates {
        verify(budget[0], "BLOCK", || {
            execute(0, &budget, 10 * HAC, budget[10], None)
        });
    }
    finish()
}

fn rounding(program: &str, round: &str, p: Address) -> String {
    let op = match round {
        "Floor" => "floor",
        "Ceil" => "ceil",
        "HalfUp" => "half_up",
        "HalfEven" => "half_even",
        "Exact" => "exact",
        _ => unreachable!(),
    };
    let source = match program {
        "LEG" => "v",
        "TOTAL" => "balance_fungible(context_address(),u64_to_fold64(1025))",
        "TX" => "memory_get(\"m\") as u64",
        _ => unreachable!(),
    };
    let mut calc = format!("var q = mul_div_{op}({source},1 as u64,2 as u64)");
    if program != "TOTAL" {
        calc += "\nvar prev = status_get(\"k\")\nif prev is not nil { q = q + (prev as u64) }"
    }
    calc += "\nstatus_put(\"k\",q)";
    let (immediate, late) = if program == "TX" {
        ("var old = memory_get(\"m\")
        if old is nil { memory_put(\"m\",v)\ndefer(nil) } else { memory_put(\"m\",(old as u64) + v) }",calc.as_str())
    } else {
        (calc.as_str(), "")
    };
    format!(
        "contract Quote {{
        abstract PayableAsset(sender:address,s:u64,v:u64){{
            assert sender == {}
            assert s == 1025
            assert v > 0
            assert v <= 6
            {immediate}
            return nil
        }}
        abstract Deferred(){{ {late}\nreturn nil }}
        function external quote() -> u64 {{ return status_get(\"k\") as u64 }}
    }}",
        fit_addr(p)
    )
}
#[test]
fn rounding_by_receipt_tx_or_total() {
    let [p, c, f, m] = ["round P", "round C", "round F", "round M"].map(account);
    let chain = Chain::new(addr(&m));
    let a = addr(&p);
    let b = contract(&p, 5);
    let base = reg(
        &init(&chain, 900000, &[(&p, 100 * HAC)]),
        1025,
        a,
        6,
        &[(a, 6)],
    );
    let mut parents = HashMap::new();
    for prog in ["LEG", "TX", "TOTAL"] {
        for round in ["Floor", "Ceil", "HalfUp", "HalfEven", "Exact"] {
            parents.insert((prog, round), install(&base, b, &rounding(prog, round, a)));
        }
    }
    let release = main_src(&format!(
        "lib B = 1: {}\nvar q = B:quote()\nif q == 0 {{ return true }}\ntransfer_hac_to({},zhu_to_hac(q))\nreturn nil",
        b.to_readable(),
        fit_addr(addr(&c))
    ));
    let z = signed(
        3,
        &[&p],
        &[a, b.to_addr()],
        zhu(FEE),
        99,
        NOW - 1,
        vec![select(1, 1, vec![release, pay(addr(&f), zhu(1))])],
    );
    let deposit = |idx, parts: &[u64]| {
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            idx,
            parts
                .iter()
                .map(|&q| payment(a, a, b.to_addr(), 1025, q))
                .collect(),
        )
    };
    project(
        "NET",
        include_str!("../../../semantics/hvm/rounding.tsv"),
        |r, _| {
            let parent = &parents[&(r[4], r[5])];
            let parts = counts(r[2]);
            assert_eq!(parts.iter().sum::<u64>(), 6);
            let mut payments = if r[3] == "ONE" {
                vec![deposit(1, &parts)]
            } else {
                parts
                    .iter()
                    .enumerate()
                    .map(|(j, &x)| deposit(j as u64, &[x]))
                    .collect()
            };
            if r[7] == "REJECT" && r[3] == "BLOCKS" {
                payments.truncate(n(r, 6) as usize)
            }
            let mut groups = if r[3] == "BLOCKS" {
                payments.into_iter().map(|t| vec![t]).collect::<Vec<_>>()
            } else {
                vec![payments]
            };
            if r[7] == "ACCEPT" {
                groups.last_mut().unwrap().push(z.clone())
            }
            let mut state = parent.clone();
            let mut receipts = vec![];
            let mut local = [0; 4];
            let mut hooks = 0;
            let mut local_writes = Vec::new();
            let mut deferred = 0;
            for (j, group) in groups.iter().enumerate() {
                let expect = if j + 1 == groups.len() {
                    r[7]
                } else {
                    "ACCEPT"
                };
                let (child, rs) = verdict_with_receipts(
                    &chain,
                    &state,
                    group,
                    expect,
                    "mul_div_exact|arithmetic",
                );
                for (idx, t) in group.iter().enumerate() {
                    let report = meter::trace(&chain, &state, group, idx);
                    meter_note(&report);
                    if let Some(ev) = rs.get(idx) {
                        assert_eq!(report.used(), ev.gas_used)
                    }
                    if t.id() != z.id() {
                        hooks += report.frames.len() as u64;
                        if r[4] == "TX" {
                            deferred += 1;
                        }
                        for frame in &report.frames {
                            for site in &frame.sites {
                                if frame.code[site.pc] == vmwire::rt::Bytecode::SPUT as u8 {
                                    let Some(Value::U64(q)) = site.operands.last() else {
                                        panic!("U64 quote")
                                    };
                                    local_writes.push(*q);
                                }
                            }
                        }
                    }
                    for (v, c) in local.iter_mut().zip(report.cost) {
                        *v += c as u64
                    }
                    if report.error.is_some() {
                        break;
                    }
                }
                receipts.extend(rs);
                state = child;
            }
            assert_eq!(receipts.len() as u64, n(r, 14));
            assert_eq!(state.bind().height - parent.bind().height, n(r, 15));
            assert_eq!(hooks, n(r, 17) + n(r, 18));
            assert_eq!(deferred, n(r, 18));
            assert_eq!(80 * hooks + if r[7] == "ACCEPT" { 48 } else { 0 }, n(r, 20));
            assert_eq!(local_writes, counts(r[8]));
            assert_eq!(local[3], n(r, 19) + n(r, 21));
            assert_eq!(amount(&state, b.to_addr(), 1025), n(r, 10));
            assert_eq!(amount(&state, a, 1025), n(r, 11));
            let q = if r[9] == "∅" {
                Value::Nil
            } else {
                Value::U64(n(r, 9))
            };
            status(&state, b, &[("k", q)]);
            assert_eq!(zbal(&state, addr(&c)), n(r, 12));
            assert_eq!(zbal(&state, addr(&f)), n(r, 13));
            let fees = n(r, 16);
            let gas = check_fees(parent, &state, fees, fees, 0);
            assert_eq!(
                gas,
                receipts
                    .iter()
                    .map(|t| t.gas_charged as u64 * PRICE)
                    .sum::<u64>()
            );
            assert_eq!(
                zbal(&state, a),
                100 * HAC - fees - gas - n(r, 12) - n(r, 13)
            );
            assert_eq!(zbal(&state, chain.miner), 8 * HAC * n(r, 15) + fees);
            let writes = counts(r[8]);
            if r[0] == "ROUND-1401" {
                audit::double_quote(&chain, parent, &groups[0], &p, b, addr(&c));
            }
            assert_eq!(n(r, 22), 288 * writes.len() as u64);
            assert!(local[2] >= n(r, 22));
            if r[7] == "REJECT" {
                let tip = decide(
                    &chain,
                    &state,
                    &[deposit(33, &[n(r, 11)]), z.clone()],
                    "ACCEPT",
                    "",
                );
                status(&tip, b, &[("k", Value::U64(3))])
            }
        },
    )
}
pub fn pair_hac(a: Address, b: Address, v: Amount) -> Act {
    Act::TransferHacFromTo(protocol::transfer::TransferHacFromTo::new(
        a.into(),
        b.into(),
        v,
    ))
}
const REGISTER: &str = "if memory_get(\"m\") is nil { memory_put(\"m\",1 as u8)\ndefer(nil) }";
fn clearing_contract(a: bool, p: Address, peer: Address, limit: u64) -> String {
    let hook = |hac: bool| {
        let tag = if hac { 14 } else { 19 };
        let permit = hac == a;
        let method = if permit { "Permit" } else { "Payable" };
        let (suffix, arguments, units, key) = if hac {
            (
                "HAC",
                "amount:bytes",
                "var lots = (hac_to_mei(amount) / 3) as u8",
                "h",
            )
        } else {
            (
                "Asset",
                "serial:u64,amount:u64",
                "assert serial == 1025\nvar lots = (amount / 2) as u8",
                "x",
            )
        };
        let vote = if permit {
            format!("if mode == 0x{tag:02x}01 {{ return true }}")
        } else {
            format!(
                "if mode == 0x{tag:02x}02 {{ return true }}\nif mode == 0x{tag:02x}03 {{ return 1 as u8 }}"
            )
        };
        format!(
            "abstract {method}{suffix}(who:address,{arguments}){{
            assert who == {}
            assert tx_main_addr() == {}
            {units}
            assert lots > 0
            var mode = tx_message_single()
            var old = status_get(\"{key}\")
            if old is not nil {{ lots = lots + (old as u8) }}
            assert lots <= 3
            status_put(\"{key}\",lots)
            {REGISTER}
            {vote}
            return nil
        }}",
            fit_addr(peer),
            fit_addr(p)
        )
    };
    let (own, other) = if a { ("h", "x") } else { ("x", "h") };
    format!(
        "contract Book {{
        {}
        {}
        abstract Deferred(){{
            var h = status_get(\"h\")
            var x = status_get(\"x\")
            if h is nil {{ h = 0 as u8 }}
            if x is nil {{ x = 0 as u8 }}
            var mine = 0 as u8
            var peer = 0 as u8
            if {own} > {other} {{ mine = {own} - {other} }} else {{ peer = {other} - {own} }}
            var prior = global_get(\"g\")
            if prior is nil {{
                global_put(\"g\",(mine + 1) as u8)
                prior = 0 as u8
            }} else {{ assert prior == (peer + 1) }}
            status_put(\"w\",(mine * 10 + prior) as u8)
            if mine > {limit} {{ return true }}
            return nil
        }}
    }}",
        hook(true),
        hook(false)
    )
}
#[test]
fn bilateral_credit() {
    use super::histories::{History, run_pair, sponsor};
    let [p, f, m] = ["credit P", "credit F", "credit M"].map(account);
    let chain = Chain::new(addr(&m));
    let ca = contract(&p, 1);
    let cb = contract(&p, 2);
    let (aa, bb, pp) = (ca.to_addr(), cb.to_addr(), addr(&p));
    let base = reg(
        &fund(&init(&chain, 900000, &[(&p, 100 * HAC)]), aa, 9 * HAC),
        1025,
        bb,
        6,
        &[(bb, 6)],
    );
    let mut parents = HashMap::new();
    for a in 1..=2 {
        for b in 1..=2 {
            let parent = install(&base, ca, &clearing_contract(true, pp, bb, a));
            parents.insert(
                (a, b),
                install(&parent, cb, &clearing_contract(false, pp, aa, b)),
            );
        }
    }
    let hac = |lots| pair_hac(aa, bb, Amount::mei(lots * 3));
    let asset = |lots| payment(pp, bb, aa, 1025, lots * 2);
    let create = |id, tag, mode, action| {
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            id,
            vec![
                msg(&[tag, mode]),
                select(1, 1, vec![action, pay(addr(&f), zhu(1))]),
            ],
        )
    };
    project(
        "CLR",
        include_str!("../../../semantics/hvm/clearing.tsv"),
        |r, _| {
            let parent = &parents[&(n(r, 5), n(r, 6))];
            let hx = r[1] == "HX";
            let (first, second) = if hx {
                (hac(n(r, 3)), asset(n(r, 4)))
            } else {
                (asset(n(r, 4)), hac(n(r, 3)))
            };
            let tag = if hx { 19 } else { 14 };
            let vote = match r[7] {
                "ok" => 0,
                "permit" => 1,
                "payable" => 2,
                "number" => 3,
                _ => unreachable!(),
            };
            let cut = r[2] == "CUT";
            let txs = if r[2] == "JOIN" {
                vec![create(1, tag, vote, select(2, 2, vec![first, second]))]
            } else {
                let mut txs = vec![create(1, tag, vote, first)];
                if !cut || !r[14].starts_with("T1.") {
                    txs.push(create(2, tag, vote, second))
                }
                txs
            };
            let why = if r[14].ends_with('!') {
                "fault|abort|return|payable"
            } else {
                "deferred|revert|return"
            };
            let History {
                out,
                receipts,
                reports,
            } = run_pair(&chain, parent, &txs, cut, r[15], why, 0);
            assert_eq!(receipts.len() as u64, n(r, 17));
            sponsor(&chain, parent, &out, pp, &receipts, n(r, 18), n(r, 23), 0);
            assert_eq!(zbal(&out, addr(&f)), n(r, 23));
            for (j, ctr) in [ca, cb].into_iter().enumerate() {
                assert_eq!(zbal(&out, ctr.to_addr()), n(r, 19 + 2 * j) * HAC);
                assert_eq!(amount(&out, ctr.to_addr(), 1025), n(r, 20 + 2 * j));
                status(
                    &out,
                    ctr,
                    &[
                        ("h", byte(r[24])),
                        ("x", byte(r[25])),
                        ("w", byte(r[26 + j])),
                    ],
                );
            }
            let paid = zbal(&out, bb) / (3 * HAC);
            let shipped = amount(&out, aa, 1025) / 2;
            assert_eq!(paid.min(shipped), n(r, 28));
            assert_eq!(paid.saturating_sub(shipped) * 2, n(r, 29));
            assert_eq!(shipped.saturating_sub(paid) * 3, n(r, 30));
            let sum = |idx: usize| reports.iter().map(|t| t.cost[idx] as u64).sum::<u64>();
            let vectors = |idx: usize| counts(r[idx]).into_iter().sum::<u64>();
            assert_eq!(sum(2), vectors(43));
            assert_eq!(sum(3), vectors(44) + vectors(45));
            assert_eq!(
                reports.iter().map(|t| t.frames.len() as u64).sum::<u64>(),
                vectors(37) + vectors(39)
            );
            assert!(sum(0) >= vectors(41));
            assert!(sum(1) >= vectors(42));
            assert_eq!(
                reports
                    .iter()
                    .take(receipts.len())
                    .map(|t| t.cost[2] as u64)
                    .sum::<u64>(),
                n(r, 46)
            );
            let probe = match r[33] {
                "read" => return,
                "HX1" => create(3, 19, 0, select(2, 2, vec![hac(1), asset(1)])),
                s if s.starts_with('X') => create(3, 19, 0, asset(counts(s)[0])),
                s => create(3, 14, 0, hac(counts(s)[0])),
            };
            let tip = decide(&chain, &out, &[probe], "ACCEPT", "");
            let z = n(r, 34);
            assert_eq!(zbal(&tip, aa), (9 - 3 * z) * HAC);
            assert_eq!(amount(&tip, aa, 1025), 2 * z);
            for (j, ctr) in [ca, cb].into_iter().enumerate() {
                status(
                    &tip,
                    ctr,
                    &[
                        ("h", Value::U8(z as u8)),
                        ("x", Value::U8(z as u8)),
                        ("w", byte(r[35 + j])),
                    ],
                )
            }
        },
    );
}

pub fn with_status(p: &Snap, c: ContractAddress, items: &[(&str, Value)]) -> Snap {
    use hvm::state::{KEY_CONTRACT_STATUS, StatusSto};
    let mut map = StatusMap::default();
    for (k, v) in items {
        map.set_or_remove(k.as_bytes().to_vec(), v.clone()).unwrap()
    }
    assert!(!map.is_empty());
    set(
        p,
        &state_key(KEY_CONTRACT_STATUS, &c),
        StatusSto::from_status_map(&map).unwrap().encode(),
    )
}
fn order_contract(a: bool, profile: &str, p: Address, peer: Address) -> String {
    let hook = |leg: &str| {
        let name = match (leg, a) {
            ("H", true) | ("R", false) => "PermitHAC",
            ("H", false) | ("R", true) => "PayableHAC",
            ("X", true) => "PayableAsset",
            _ => "PermitAsset",
        };
        let (args, test) = if leg == "X" {
            (
                "serial:u64,v:u64",
                "assert serial == (1024 + i)\nassert v == 1",
            )
        } else {
            ("v:bytes", "assert v == 0xf80103")
        };
        let body = match (leg, a) {
            ("H", true) => {
                "var x = status_get(\"p\")\nif (x & i) != 0 { return true }\nstatus_put(\"p\",x + i)"
            }
            ("X", true) => {
                "var x = status_get(\"d\")\nif (x & i) != 0 { return true }\nstatus_put(\"d\",x + i)"
            }
            ("R", true) => {
                "var x = status_get(\"p\")\nvar y = status_get(\"d\")\nif (x & i) == 0 { return true }\nif (y & i) != 0 { return true }\nstatus_put(\"p\",x - i)"
            }
            ("H", false) => {
                "var x = status_get(k)\nif (x & 1) != 0 { return true }\nstatus_put(k,x + 1)"
            }
            ("X", false) => {
                "var x = status_get(k)\nif (x & 2) != 0 { return true }\nstatus_put(k,x + 2)"
            }
            ("R", false) if profile == "STALE" => {
                "var x = status_get(k)\nif (x & 1) == 0 { return true }\nstatus_put(k,x)"
            }
            _ => "var x = status_get(k)\nif (x & 1) == 0 { return true }\nstatus_put(k,x - 1)",
        };
        let k = if a {
            ""
        } else {
            "var k = \"1\"\nif i == 2 { k = \"2\" }"
        };
        format!(
            "abstract {name}(other:address,{args}){{
            assert other == {}
            assert tx_main_addr() == {}
            var i = tx_message_single() as u8
            assert i >= 1
            assert i <= 2
            {test}
            {k}
            {body}
            {REGISTER}
            return nil
        }}",
            fit_addr(peer),
            fit_addr(p)
        )
    };
    let (x, y) = if a { ("p", "d") } else { ("1", "2") };
    let vote = match (a, profile) {
        (true, "PAIR") => "if x != y { return true }",
        (true, _) => "if ((x & 1) + (x / 2)) < ((y & 1) + (y / 2)) { return true }",
        (false, "PAIR") => {
            "if x == 1 { return true }\nif x == 2 { return true }\nif y == 1 { return true }\nif y == 2 { return true }"
        }
        (false, "POOL") => "if ((x & 1) + (y & 1)) < ((x / 2) + (y / 2)) { return true }",
        (false, _) => "if x == 2 { return true }\nif y == 2 { return true }",
    };
    format!(
        "contract Orders {{
        {}\n{}\n{}
        abstract Deferred(){{
            var x = status_get(\"{x}\")
            var y = status_get(\"{y}\")
            {vote}
            return nil
        }}
    }}",
        hook("H"),
        hook("X"),
        hook("R")
    )
}
// Agreement is reconstructed from committed balance changes. Contract flags
// can be stale and do not define obligations or erase an earlier shortfall.
#[derive(Clone, Copy, Default)]
struct Orders {
    paid: [bool; 2],
    shipped: [bool; 2],
    invalid: bool,
}
impl Orders {
    fn advance(mut self, from: &Snap, to: &Snap, aa: Address, bb: Address, op: &str) -> Self {
        let index = (op.as_bytes()[1] - b'1') as usize;
        let delta = zbal(from, aa) as i64 - zbal(to, aa) as i64;
        assert_eq!(delta, zbal(to, bb) as i64 - zbal(from, bb) as i64);
        if delta != 0 {
            assert_eq!(delta.unsigned_abs(), 3 * HAC);
            assert_eq!(self.paid[index], delta < 0);
            self.paid[index] = delta > 0;
        }
        for j in 0..2 {
            let v = amount(to, aa, 1025 + j as u64);
            assert!(v <= 1);
            if v != u64::from(self.shipped[j]) {
                assert_eq!(j, index);
                assert_eq!(v, 1);
                self.shipped[j] = true;
            }
            self.invalid |= self.shipped[j] && !self.paid[j];
        }
        self
    }
    fn verify(self, row: &[&str]) {
        let mut due = [String::new(), String::new(), String::new()];
        for i in 0..2 {
            let state = match (self.paid[i], self.shipped[i]) {
                (false, false) => "idle",
                (true, false) => "paid",
                (false, true) => "short",
                (true, true) => "done",
            };
            assert_eq!(row[16 + i], state);
            let mark = char::from(b'1' + i as u8);
            if state == "paid" {
                due[0].push(mark)
            }
            if state == "short" {
                due[1].push(mark)
            }
            if !self.paid[i] && n(row, 8 + i) & 1 != 0 {
                due[2].push(mark)
            }
        }
        for (i, value) in due.iter().enumerate() {
            assert_eq!(
                row[18 + i],
                if value.is_empty() {
                    "-"
                } else {
                    value.as_str()
                }
            )
        }
        assert_eq!(
            n(row, 4),
            u64::from(self.paid == [true; 2] && self.shipped == [true; 2])
        );
        assert_eq!(n(row, 5), u64::from(!self.invalid));
    }
}
fn atomic_path(rep: &meter::Report, r: &[&str], rs: &[TxReceipt]) {
    use vmwire::rt::Bytecode::{NTCTL, SGET, SPUT};
    let hooks = r[6].split('>').collect::<Vec<_>>();
    let mut reads = 0;
    let mut writes = Vec::new();
    let mut drains = Vec::new();
    let mut registrations = String::new();
    for (j, f) in rep.frames.iter().enumerate() {
        let mut got = Vec::new();
        let mut set = Vec::new();
        let mut registered = 0;
        for s in &f.sites {
            let op = f.code[s.pc];
            if op == SGET as u8 {
                reads += 1;
                got.push(s.resumed.as_ref().unwrap().last().unwrap().clone());
            }
            if op == SPUT as u8 {
                let v = s.operands.last().unwrap();
                let key = &s.operands[s.operands.len() - 2];
                let Value::U8(v) = v else {
                    panic!("unexpected write {v:?}")
                };
                let Value::Bytes(k) = key else {
                    panic!("unexpected key {key:?}")
                };
                assert_eq!(k.len(), 1);
                let owner = if matches!(k[0], b'p' | b'd') {
                    'A'
                } else {
                    'B'
                };
                let text = format!("{owner}{}={v}", k[0] as char);
                writes.push(text.clone());
                set.push(text)
            }
            if op == NTCTL as u8 {
                registered += 1;
            }
        }
        if j < hooks.len() {
            let expected = hooks[j];
            let revert = expected.ends_with('~');
            assert_eq!(f.returned == Some(Value::Bool(true)), revert);
            assert_eq!(got.len(), if expected.starts_with("A65") { 2 } else { 1 });
            assert_eq!(set.len(), usize::from(!revert));
            assert!(registered <= 1);
            if registered == 1 {
                assert!(!revert);
                registrations.push(set[0].as_bytes()[0] as char);
            }
            if !revert {
                assert_eq!(expected.as_bytes()[0], set[0].as_bytes()[0])
            }
        } else {
            assert!(set.is_empty());
            let [Value::U8(a), Value::U8(b)] = got.as_slice() else {
                panic!("deferred reads {got:?}")
            };
            let first = f.sites.iter().find(|s| f.code[s.pc] == SGET as u8).unwrap();
            let Some(Value::Bytes(key)) = first.operands.last() else {
                panic!("deferred key")
            };
            let owner = match key.as_slice() {
                b"p" => 'A',
                b"1" => 'B',
                _ => panic!("deferred key {key:?}"),
            };
            assert_eq!(owner, r[12].as_bytes()[j - hooks.len()] as char);
            drains.push(format!("{owner}{a}{b}"));
            assert_eq!(
                f.returned == Some(Value::Bool(true)),
                j + 1 == rep.frames.len() && r[12].ends_with('!')
            );
        }
    }
    assert_eq!(reads, n(r, 18));
    assert_eq!(writes.len() as u64, n(r, 19));
    let join = |x: Vec<String>| {
        if x.is_empty() {
            "-".into()
        } else {
            x.join(">")
        }
    };
    assert_eq!(join(writes), r[7]);
    assert_eq!(join(drains), r[11]);
    assert_eq!(registrations, r[8].replace(['/', '-'], ""));
    assert_eq!(if rs.is_empty() { 0 } else { rep.cost[2] as u64 }, n(r, 21));
    assert_eq!(if rs.is_empty() { 0 } else { n(r, 22) }, n(r, 23));
    if !rs.is_empty() {
        let bits = events(rs)
            .into_iter()
            .filter_map(|e| match e {
                EventData::AstSelect { selected, .. } => Some(hex::encode(selected)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(bits.last().unwrap(), r[10]);
    }
}

fn atomic_scenarios(layouts: Option<crate::s::layouts::Mode>) {
    let [p, f, m] = ["orders P", "orders F", "orders M"].map(account);
    let chain = Chain::new(addr(&m));
    let ca = contract(&p, 1);
    let cb = contract(&p, 2);
    let (aa, bb, pp) = (ca.to_addr(), cb.to_addr(), addr(&p));
    let mut base = fund(
        &fund(&init(&chain, 900000, &[(&p, 100 * HAC)]), aa, 9 * HAC),
        bb,
        3 * HAC,
    );
    for s in [1025, 1026] {
        base = reg(&base, s, bb, 2, &[(bb, 2)])
    }
    for (c, x, y) in [(ca, "p", "d"), (cb, "1", "2")] {
        base = with_status(&base, c, &[(x, Value::U8(0)), (y, Value::U8(0))])
    }
    let mut compiled = HashMap::new();
    for profile in ["PAIR", "ITEM", "POOL", "STALE"] {
        let p = install(&base, ca, &order_contract(true, profile, pp, bb));
        compiled.insert(
            profile,
            install(&p, cb, &order_contract(false, profile, pp, aa)),
        );
    }
    let nodes = include_str!("../../../semantics/hvm/atomic-nodes.tsv")
        .lines()
        .skip(1)
        .map(|s| s.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let node = |id: &str| &nodes[serial(id) - 1];
    let create = |op: &str, id: u64| {
        let i = op.as_bytes()[1] - b'0';
        let h = pair_hac(aa, bb, Amount::mei(3));
        let x = payment(pp, bb, aa, 1024 + i as u64, 1);
        let r = pair_hac(bb, aa, Amount::mei(3));
        let mut list = match op.as_bytes()[0] {
            b'H' => vec![h],
            b'X' => vec![x],
            b'R' => vec![r],
            _ => vec![
                select(2, 2, if i == 1 { vec![h, x] } else { vec![x, h] }),
                r,
            ],
        };
        list.push(pay(addr(&f), zhu(1)));
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            id,
            vec![msg(&[i]), select(1, 1, list)],
        )
    };
    let check = |out: &Snap, node: &[&str]| {
        status(out, ca, &[("p", byte(node[6])), ("d", byte(node[7]))]);
        status(out, cb, &[("1", byte(node[8])), ("2", byte(node[9]))]);
        for (i, who) in [aa, bb].into_iter().enumerate() {
            assert_eq!(zbal(out, who), n(node, 10 + i) * HAC);
            for j in 0..2 {
                assert_eq!(amount(out, who, 1025 + j as u64), n(node, 12 + i * 2 + j))
            }
        }
    };
    if crate::stability::requested() {
        let rules: Vec<Vec<_>> = include_str!("../../../semantics/hvm/atomic-edges.tsv")
            .lines()
            .skip(1)
            .map(|line| line.split('\t').collect())
            .collect();
        for profile in ["PAIR", "ITEM", "POOL", "STALE"] {
            crate::stability::traverse(
                "ATM",
                profile,
                &nodes,
                &rules,
                (compiled[profile].clone(), Orders::default()),
                |s| &s.0,
                |(p, ledger), src, r, dst, serial| {
                    check(p, src);
                    ledger.verify(src);
                    let tx = create(r[2], serial);
                    let out = decide(&chain, p, &[tx], r[4], "deferred|revert|return");
                    check(&out, dst);
                    let next = ledger.advance(p, &out, aa, bb, r[2]);
                    next.verify(dst);
                    (out, next)
                },
            );
        }
        finish();
        return;
    }
    if let Some(all)=layouts {
        for profile in ["PAIR","ITEM","POOL","STALE"] {
            crate::s::layouts::survey("ATM",profile,&chain,&compiled[profile],pp,Some(addr(&f)),
                |op,serial| create(op,serial),
                |p,node|check(p,node),all);
        }
        return
    }
    let witness = |source: &[&str]| {
        let mut par = compiled[source[1]].clone();
        let mut ledger = Orders::default();
        if source[3] != "-" {
            for (i, op) in source[3].split(',').enumerate() {
                let child = decide(&chain, &par, &[create(op, i as u64)], "ACCEPT", "");
                ledger = ledger.advance(&par, &child, aa, bb, op);
                par = child;
            }
        }
        check(&par, source);
        ledger.verify(source);
        (par, ledger)
    };
    for src in &nodes {
        verify(src[0], "BLOCK", || {
            let (s, _) = witness(src);
            let mut test = String::new();
            for (i, who) in [aa, bb].into_iter().enumerate() {
                for j in 0..2 {
                    test += &format!(
                        "assert balance_fungible({},u64_to_fold64({})) == ({} as u64)\n",
                        fit_addr(who),
                        1025 + j,
                        n(src, 12 + i * 2 + j)
                    );
                }
            }
            probe(&chain, &s, &test)
        });
    }
    project(
        "ATM",
        include_str!("../../../semantics/hvm/atomic-edges.tsv"),
        |r, _| {
            let (par, ledger) = witness(node(r[1]));
            let t = create(r[2], 90);
            let (out, rs) = verdict_with_receipts(
                &chain,
                &par,
                std::slice::from_ref(&t),
                r[4],
                "deferred|revert|return",
            );
            check(&out, node(r[3]));
            ledger.advance(&par, &out, aa, bb, r[2]).verify(node(r[3]));
            assert_eq!(zbal(&out, addr(&f)) - zbal(&par, addr(&f)), n(r, 15));
            let report = meter::trace(&chain, &par, &[t], 0);
            meter_note(&report);
            assert_eq!(report.frames.len() as u64 * 80, n(r, 17));
            atomic_path(&report, r, &rs);
            assert_eq!(report.cost[2] as u64, n(r, 20));
            assert_eq!(report.cost[3] as u64, n(r, 16) * 40 + n(r, 22));
            assert_eq!(report.error.is_some(), r[4] == "REJECT");
            let fees = rs.len() as u64 * FEE;
            let gas = check_fees(&par, &out, fees, fees, 0);
            assert_eq!(zbal(&par, pp) - zbal(&out, pp), gas + fees + n(r, 15));
            assert_eq!(
                zbal(&out, chain.miner) - zbal(&par, chain.miner),
                fees + rs.len() as u64 * 8 * HAC
            );
            if let Some(ev) = rs.first() {
                assert_eq!(ev.gas_used, report.used());
                assert_eq!(gas, ev.gas_charged as u64 * PRICE)
            }
            // Exercise the named successor on the actual focal tip, including
            // the unchanged source following an unsuccessful deferred check.
            for (primary, follow) in audit::atomic_successors(r) {
                let t = create(follow[2], 91);
                let (next, paid) = verdict_with_receipts(
                    &chain, &out, &[t], follow[4], "deferred|revert|return",
                );
                let target = node(follow[3]);
                check(&next, target);
                ledger.advance(&par, &out, aa, bb, r[2])
                    .advance(&out, &next, aa, bb, follow[2]).verify(target);
                assert_eq!(zbal(&next, addr(&f)) - zbal(&out, addr(&f)), n(&follow, 15));
                let fee = FEE * paid.len() as u64;
                let burnt = check_fees(&out, &next, fee, fee, 0);
                assert_eq!(burnt, PRICE * paid.iter().map(|e| e.gas_charged as u64).sum::<u64>());
                note(format!("{primary} signed continuation {} -> {}", follow[0], target[0]));
            }
        },
    )
}

#[test]
fn atomic_orders() {atomic_scenarios(None)}
#[test]
fn sample_atomic_cuts(){atomic_scenarios(Some(crate::s::layouts::Mode::Triples(false)))}
#[test]
#[cfg_attr(debug_assertions,ignore="Run every ATM layout in release")]
fn signed_atomic_cuts(){atomic_scenarios(Some(crate::s::layouts::Mode::Triples(true)))}

#[test]
fn sample_atomic_width(){atomic_scenarios(Some(crate::s::layouts::Mode::Widths{sample:true,lane:0,lanes:4}))}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_atomic_width_0(){atomic_scenarios(Some(crate::s::layouts::Mode::Widths{sample:false,lane:0,lanes:4}))}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_atomic_width_1(){atomic_scenarios(Some(crate::s::layouts::Mode::Widths{sample:false,lane:1,lanes:4}))}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_atomic_width_2(){atomic_scenarios(Some(crate::s::layouts::Mode::Widths{sample:false,lane:2,lanes:4}))}

#[test]
#[cfg_attr(debug_assertions,ignore="All qualified permutations execute in release mode")]
fn full_atomic_width_3(){atomic_scenarios(Some(crate::s::layouts::Mode::Widths{sample:false,lane:3,lanes:4}))}

// Expanded signed origins.
#[path = "origin.rs"]
pub(crate) mod origin;
