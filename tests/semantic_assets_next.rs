//! Additional signed asset probes. Representatives are selected from frozen
//! projections before loading any outcomes. Each reuses a focal signed payload
//! and opening, then forks its surviving tip. No balance or storage overrides.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use common::*;
use engine::receipts::ExecuteProduct;
use field::{Address, Amount, ChannelId};
use hvm::state::{VMStateRead, ValueSto};
use protocol::mainnet::state::MintStateRead;
use s::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use validation::{Gate, V};
use vmwire::rt::{ContractAddress, Value as Scalar};

const F: u64 = 10_000;
const T: u64 = V - 99;
type Row = Vec<&'static str>;

struct Fork {
    chain: Chain,
    gate: Gate,
    tip: Snap,
    txs: Vec<Tx>,
}
fn focal(packet: &Value, row: &Row) -> usize {
    let (start, blocks, txs) = match row[0].split_once('-').unwrap().0 {
        "FRC" => (0, 0, 2),
        "TTL" => (H, 0, 2),
        "RXP" => (H, 0, 3),
        "RDM" | "ASSET" | "RBT" => (H, 1, 0),
        "NET" => {
            let mut terms = row[7].split_whitespace();
            let txs = if terms.next() == Some("ONE") {
                2
            } else {
                terms.next().unwrap().split('+').count() + 1
            };
            (H, 0, txs)
        }
        "HLD" => (1_000_000, if row[7].contains("NEXT") { 2 } else { 1 }, 0),
        "CHN" => (1_000_000, 1, 0),
        _ => unreachable!(),
    };
    let items = packet["blocks"].as_array().unwrap();
    let offset = items
        .iter()
        .position(|x| start == 0 || x["height"] == start)
        .unwrap();
    let mut consumed = 0;
    for (i, b) in items.iter().enumerate().skip(offset) {
        if b["publication"]["status"] == "UNCHANGED" {
            return i;
        }
        consumed += b["gas"].as_array().unwrap().len() - 1;
        if i + 1 - offset == blocks || consumed == txs {
            return i;
        }
    }
    panic!("missing focal observation")
}
impl Fork {
    fn restore(packet: &Value, row: &Row) -> Self {
        let pos = focal(packet, row);
        let item = &packet["blocks"][pos];
        let h = item["height"].as_u64().unwrap();
        let bytes = input::bytes(&item["wire"]);
        let author = Address::from(<[u8; 21]>::try_from(&bytes[90..111]).unwrap());
        let chain = Chain::new(author);
        let mut gate = Gate::new(author, h, V - 302, V - 2, V);
        let (mut tip, mut expected) = input::restore(&chain, item, gate.parent.hash(), None);
        let original = chain
            .engine
            .decode_block(sys::Bytes::from_vec(bytes))
            .unwrap();
        let txs = original.block().txs[1..].to_vec();
        let bound = gate.build(author, &txs);
        assert_eq!(&bound.bytes()[89..], &original.bytes()[89..]);
        note(format!(
            "{} focal {pos} at {h} under synthetic header, unchanged coinbase and transaction bytes",
            row[0]
        ));
        let result = gate.admit(&chain, &tip, &bound);
        assert_eq!(item["outcome"], row[8]);
        if row[8] == "ACCEPT" {
            tip = result.unwrap().snapshot;
            input::project(item, &mut expected);
            assert_eq!(tip.bind().block_hash, bound.hash());
            gate = Gate::new(author, h + 1, V - 2, V - 1, V);
            gate.parent = bound;
        } else {
            assert_eq!(row[8], "REJECT");
            let msg = result.err().expect("expected original failure");
            let saved = item["error"].as_str().unwrap();
            assert!(
                saved.contains(&format!("msg: {msg:?},")),
                "{msg} vs {saved}"
            );
        }
        assert_eq!(s::publication::materialize(&tip), expected);
        Self {
            chain,
            gate,
            tip,
            txs,
        }
    }
    fn submit(&self, txs: &[Tx]) -> Result<ExecuteProduct, String> {
        for tx in txs {
            assert_eq!(index(&self.tip, tx), None);
        }
        let start = s::publication::materialize(&self.tip);
        let block = self.gate.build(self.chain.miner, txs);
        let result = self.gate.admit(&self.chain, &self.tip, &block);
        assert_eq!(s::publication::materialize(&self.tip), start);
        if let Ok(out) = &result {
            assert_eq!(out.snapshot.bind().block_hash, block.hash());
            for tx in txs {
                assert_eq!(index(&out.snapshot, tx), Some(self.tip.bind().height + 1));
            }
        }
        result
    }
}

fn repair(f: &Fork, channel: bool) {
    let [a, b, donor] = if channel {
        ["channel A", "channel B", "channel P"]
    } else {
        ["issuer A", "issuer B", "issuer D"]
    }
    .map(account);
    let [aa, bb] = [addr(&a), addr(&b)];
    let recipient = if channel { bb } else { aa };
    assert_eq!(
        zbal(&f.tip, recipient),
        if channel { 2 * ONE } else { 8 * ONE }
    );
    assert_eq!(f.txs.len(), 1);
    let block = |amount| {
        let grant = signed(
            2,
            &[&donor],
            &[],
            zhu(F),
            0,
            T,
            vec![pay(recipient, zhu(amount))],
        );
        f.submit(&[grant, f.txs[0].clone()])
    };
    note(
        "A signed grant precedes the exact refused payload. One zhu short then exact on sibling branches.",
    );
    let err = failure(block(ONE - 1), "insufficient");
    assert!(err.contains(&recipient.to_readable()), "{err}");
    let out = block(ONE).unwrap().snapshot;
    assert_eq!(zbal(&out, recipient), 0);
    assert_eq!(
        zbal(&out, addr(&donor)),
        99 * ONE - F - if channel { ONE / 100 } else { 0 }
    );
    let read = reader(&out);
    let ledger = MintStateRead::wrap(&read);
    let total = ledger.get_mint_total().unwrap();
    if channel {
        assert_eq!(zbal(&out, aa), 98 * ONE);
        let k = ledger.channel(&ChannelId::from([1; 16])).unwrap().unwrap();
        assert_eq!(k.status.uint(), 0);
        assert_eq!(k.open_height.uint(), 1_000_000);
        assert_eq!(k.reuse_version.uint(), 1);
        assert_eq!((k.left_bill.address, k.right_bill.address), (aa, bb));
        assert_eq!(k.left_bill.balance.hacash, Amount::mei(2));
        assert_eq!(k.right_bill.balance.hacash, Amount::mei(3));
        assert_eq!(total.channel_deposit_238.uint(), 50_000_000_000);
    } else {
        assert_eq!(holding(&out, aa, 1101), 0);
        assert_eq!(holding(&out, bb, 1101), 100);
        assert_eq!(total.asset_issue_burn_238.uint(), 80_000_000_000);
        assert_eq!(total.created_asset.uint(), 1);
    }
}

fn fractions(f: &Fork, x: &Row) {
    let [payer, a, r] = ["fraction P", "fraction A", "fraction R"].map(account);
    let ticks = x[21].parse::<u64>().unwrap();
    let make = |n| {
        signed(
            2,
            &[&payer, &a],
            &[],
            zhu(F),
            0,
            T,
            vec![move_hac(addr(&a), addr(&r), Amount::coin(n, 239))],
        )
    };
    assert_eq!(hac(&f.tip, addr(&a)), Amount::coin(ticks, 239));
    assert_eq!(zbal(&f.tip, addr(&r)), 0);
    note(format!(
        "Sponsor P, A to R. Exact {ticks} ticks at unit 239, tail {}. Reject one extra tick.",
        ticks % 10
    ));
    let err = failure(f.submit(&[make(ticks + 1)]), "insufficient");
    assert!(err.contains(&addr(&a).to_readable()), "{err}");
    if ticks > 0 {
        let tip = f.submit(&[make(ticks)]).unwrap().snapshot;
        assert_eq!(zbal(&tip, addr(&a)), 0);
        assert_eq!(hac(&tip, addr(&r)), Amount::coin(ticks, 239));
        assert_eq!(
            hac(&tip, addr(&payer)).add_exact(&zhu(F)).unwrap(),
            hac(&f.tip, addr(&payer))
        );
    } else {
        assert_eq!(x[25], "open");
        assert_eq!(f.txs.len(), 2);
        let full = 1_000_000_000 + x[9].parse::<u64>().unwrap();
        note(format!(
            "Replay only the signed close and then spend the unlocked {full} ticks."
        ));
        let tip = f.submit(&[f.txs[0].clone(), make(full)]).unwrap().snapshot;
        assert_eq!(zbal(&tip, addr(&a)), 0);
        assert_eq!(hac(&tip, addr(&r)), Amount::coin(full, 239));
    }
}
fn title_choice(x: &Row) -> u8 {
    if x[27] == "∅" || x[28] != "∅" {
        return 0;
    }
    match x[5] {
        "CLOSE" if x[27] == "0" => 2,
        "LIVE" if !x[18].contains('a') => 2,
        _ => 1,
    }
}
fn named(f: &Fork, x: &Row, ttl: bool) {
    use vmwire::rt::Bytecode::*;
    let payer = account(if ttl { "title P" } else { "holding P" });
    let pp = addr(&payer);
    let vault = contract_id(pp, if ttl { 7 } else { 1 });
    let (parties, labels, order) = if ttl {
        (
            ["title D", "title C", "title V"].map(|v| addr(&account(v))),
            &x[17..20],
            "ab",
        )
    } else {
        (
            [
                addr(&account("holding A")),
                addr(&account("holding B")),
                vault.to_addr(),
            ],
            &x[12..15],
            "axbyd",
        )
    };
    let label = |q: char| {
        [
            b"WTYUIAHXVMEKBSZN"[order.find(q).unwrap() + 1],
            b'W',
            b'W',
            b'W',
            b'W',
            b'W',
        ]
    };
    let owners = order
        .chars()
        .map(|q| {
            let k = labels.iter().position(|s| s.contains(q)).unwrap();
            parties[k]
        })
        .collect::<Vec<_>>();
    let program = |wrong: u8| {
        let mut code = Vec::new();
        let mut check = |op: u8, argument: Vec<u8>, expect: Vec<u8>| {
            code.extend([PBUF as u8, u8::try_from(argument.len()).unwrap()]);
            code.extend(argument);
            code.extend([
                ACTVIEW as u8,
                op,
                PBUF as u8,
                u8::try_from(expect.len()).unwrap(),
            ]);
            code.extend(expect);
            code.extend([EQ as u8, AST as u8]);
        };
        let mut predicted = owners.clone();
        if wrong == 1 {
            predicted[0] = *parties.iter().find(|a| **a != owners[0]).unwrap();
        }
        let mut args = vec![order.len() as u8];
        args.extend(order.chars().flat_map(label));
        check(
            0x14,
            args,
            predicted
                .iter()
                .flat_map(|a| a.as_ref().iter().copied())
                .collect(),
        );
        let mut list = vec![];
        if ttl {
            let expected = if wrong == 2 {
                (title_choice(x) + 1) % 3
            } else {
                title_choice(x)
            };
            let source = format!(
                "lib X = 1: {}\nvar answer = X:choose()\nassert answer == {expected}\nreturn nil",
                vault.to_readable()
            );
            let ir = vm::lang::lang_to_ircode(&source, &mainnet::params::address_policy()).unwrap();
            code.extend(vm::ir::convert_ir_to_bytecode(&ir).unwrap());
            list.extend([pp, vault.to_addr()]);
        } else {
            let mut value = x[15].as_bytes().to_vec();
            if wrong == 2 {
                value[1] ^= 1;
            }
            let mut arg = label('x').to_vec();
            arg.push(0);
            check(0x12, arg, value);
            code.extend([PBUF as u8, 6]);
            code.extend(label('x'));
            code.extend([
                ACTVIEW as u8,
                0x11,
                P1 as u8,
                EQ as u8,
                AST as u8,
                END as u8,
            ]);
        }
        signed(3, &[&payer], &list, zhu(F), 99, T, vec![maincall(code)])
    };
    note(format!(
        "Ordered names {labels:?} for {}. Correct, {}, then {}.",
        if ttl { "D/C/V" } else { "A/B/C" },
        "wrong owner",
        if ttl {
            format!("wrong choose() against {}", title_choice(x))
        } else {
            format!("wrong payload against {}", x[15])
        }
    ));
    f.submit(&[program(0)]).unwrap();
    for wrong in [1, 2] {
        failure(f.submit(&[program(wrong)]), "ThrowAbort(652)");
    }
}

type Projected = Option<(u64, u64, u8)>;
fn slots(p: &Snap, v: ContractAddress, h: u64, expected: &[Projected]) {
    let r = reader(p);
    for (i, item) in expected.iter().enumerate() {
        let read = VMStateRead::wrap(&r)
            .storage_get(
                &vmwire::rt::SpaceCap::new(0),
                &hvm::gas::GasExtra::new(0, 18009, 6100, 111911),
                h,
                &v,
                &Scalar::U8(i as u8 + 1),
            )
            .unwrap();
        assert_eq!(
            read,
            item.map(
                |(live, grace, b)| ValueSto::new(h, Scalar::U8(b), 21 * live, 21 * grace).unwrap()
            ),
            "key {}",
            i + 1
        );
    }
}
// Selector 1 adds one live period to 01. Selector 3 is the original fallback
// issuance of 02. Selector 4 consumes 02 into 03 and records attendance in 01.
fn rent(f: &Fork, row: &Row) {
    let p = account("RXP P");
    let v = contract_id(addr(&account("RXP I")), 1);
    let h = f.tip.bind().height + 1;
    let fields = row[13].split_whitespace().collect::<Vec<_>>();
    assert_eq!(fields[1], format!("{h},"));
    let mut expected = [None; 3];
    for (i, token) in fields[3].split('/').enumerate() {
        if token == "Nil" {
            continue;
        }
        let (times, data) = token.split_once('=').unwrap();
        let (l, g) = times.split_once('+').unwrap();
        let b = if data == "559" {
            assert_eq!(l, "0");
            i as u8 + 1
        } else {
            data.parse().unwrap()
        };
        expected[i] = Some((l.parse::<u64>().unwrap(), g.parse::<u64>().unwrap(), b));
    }
    slots(&f.tip, v, h, &expected);
    for selector in [1, 3, 4] {
        let mut result = expected;
        let issue = Some((100, 0, 2));
        let error = match selector {
            1 => match expected[0] {
                None => Some("StorageKeyNotFind(553)"),
                Some((l, g, b)) => {
                    result[0] = Some((l + 100, g, b));
                    None
                }
            },
            3 if expected[1].is_some() => Some("StorageKeyExists(560)"),
            3 => {
                result[1] = issue;
                None
            }
            4 => match expected {
                [_, None, _] => Some("StorageNilNotAllowed(561)"),
                [_, Some((0, _, _)), _] => Some("StorageNotActive(559)"),
                [_, _, Some(_)] => Some("StorageKeyExists(560)"),
                [None, _, _] => Some("StorageKeyNotFind(553)"),
                [Some((0, _, _)), _, _] => Some("StorageNotActive(559)"),
                [Some((l, g, _)), _, _] => {
                    result = [Some((l, g, 3)), None, issue];
                    None
                }
            },
            _ => unreachable!(),
        };
        note(format!(
            "From the same tip at {h}, selector {selector} expected {error:?}"
        ));
        let code = vec![0x25, 0x14, 1, 0, 0, 0, selector, 0x42, 0xef];
        let tx = signed(
            3,
            &[&p],
            &[addr(&p), v.to_addr()],
            zhu(F),
            99,
            T,
            vec![maincall(code)],
        );
        let probe = f.submit(&[tx]);
        if let Some(why) = error {
            failure(probe, why);
        } else {
            let product = probe.unwrap();
            slots(&product.snapshot, v, h, &result);
            let bill = &product.step.receipts().unwrap().transactions[1];
            let refund = if selector == 4 {
                1024 + 21 * expected[1].unwrap().0 as i64 / 100
            } else {
                0
            };
            assert_eq!(bill.gas_used - bill.gas_charged, refund);
            assert_eq!(
                zbal(&f.tip, addr(&p)) - zbal(&product.snapshot, addr(&p)),
                F + 500 * bill.gas_charged as u64
            );
        }
    }
}

// An independent cash claim through the existing vault hook deletes one key
// and tries to recreate the destination in Deferred. A live retained key with
// no corresponding delete must conflict. A physically stale key cannot refund.
fn redeem(f: &Fork, row: &Row, x: &Row) {
    let w = account("RDM I");
    let who = addr(&w);
    let v = contract_id(who, 1);
    let h = f.tip.bind().height + 1;
    let new = Some((99, 0, 2));
    let mut before = match row[13] {
        "At 900001 live blocks 01/02 99/Nil" => [new, None],
        "At 900001 live blocks 01/02 Nil/99, expired 01 bytes remain" => [None, new],
        "Sibling at 900000 starts with physical OLD, 01 projects 1 live block, 02 absent" => {
            [Some((1, 0, 3)), None]
        }
        "Sibling at 900000 starts with physical OLD, 01 projects Nil, 02 absent" => [None, None],
        _ => unreachable!(),
    };
    slots(&f.tip, v, h, &before);
    let cash = zbal(&f.tip, v.to_addr());
    let mut actions = vec![];
    if cash == 0 {
        actions.push(pay(v.to_addr(), zhu(1)));
    }
    actions.push(from(v.to_addr(), zhu(1)));
    let del = usize::from(!matches!(x[1], "TOKEN" | "LAPSE" | "CASH"));
    let dst = usize::from(matches!(x[1], "COPY" | "TOPUP"));
    let tx = signed(3, &[&w], &[], zhu(F), 99, T, actions);
    let probe = f.submit(&[tx]);
    note(format!(
        "{} withdraw one zhu. Signed deposit first = {}. Delete 0{} then create 0{}.",
        x[1],
        cash == 0,
        del + 1,
        dst + 1
    ));
    let refund = before[del]
        .take()
        .map_or(0, |(l, _, _)| 1024 + 21 * l as i64 / 100);
    if before[dst].is_some() {
        failure(probe, "StorageKeyExists(560)");
    } else {
        before[dst] = Some((100, 0, 2));
        let out = probe.unwrap();
        slots(&out.snapshot, v, h, &before);
        let bill = &out.step.receipts().unwrap().transactions[1];
        assert_eq!(bill.gas_used - bill.gas_charged, refund);
        assert_eq!(zbal(&out.snapshot, v.to_addr()), cash.saturating_sub(1));
        assert_eq!(
            zbal(&out.snapshot, who) + F + 500 * bill.gas_charged as u64,
            zbal(&f.tip, who) + u64::from(cash > 0)
        );
        assert_eq!(
            holding(&out.snapshot, v.to_addr(), 1025),
            holding(&f.tip, v.to_addr(), 1025)
        );
        note(format!("Selected key refund {refund}"));
    }
}
fn selected() -> BTreeMap<&'static str, (&'static str, Row, Row)> {
    let mut all = BTreeMap::new();
    for (topic, src) in [
        ("CHN", ""),
        ("NET", include_str!("../semantics/hvm/rounding.tsv")),
        ("RBT", include_str!("../semantics/hvm/rebates.tsv")),
        ("ASSET", ""),
        ("TTL", include_str!("../semantics/hvm/titles.tsv")),
        ("HLD", include_str!("../semantics/hvm/custody.tsv")),
        ("FRC", include_str!("../semantics/hvm/fractions.tsv")),
        ("RXP", ""),
        ("RDM", include_str!("../semantics/hvm/redemption.tsv")),
    ] {
        let table = src
            .lines()
            .skip(1)
            .map(|line| {
                let row: Row = line.split('\t').collect();
                (row[0], row)
            })
            .collect::<BTreeMap<_, _>>();
        let mut seen = BTreeSet::new();
        for row in cases(topic) {
            let projection = row[15].split(',').next().unwrap();
            let x = if src.is_empty() {
                vec![]
            } else {
                table[projection].clone()
            };
            let key = match topic {
                "CHN" | "ASSET" if matches!(row[0], "CHN-008" | "ASSET-011") => row[0].to_owned(),
                "CHN" | "ASSET" => continue,
                "TTL" => format!(
                    "{} {:?} {} {} {}",
                    x[31],
                    &x[17..20],
                    x[27],
                    x[28],
                    title_choice(&x)
                ),
                "HLD" => format!("{} {:?}", x[9], &x[11..16]),
                "FRC" => format!("{} {} {}", x[21], x[22], x[25]),
                "RXP" => row[13].split_whitespace().last().unwrap().to_owned(),
                "NET" => format!("{} {} {} {}", x[4], x[9], x[11], row[8]),
                "RBT" => format!("{} {} {} {}", x[15], x[1], x[24], x[25]),
                "RDM" => format!("{} {}", x[1], row[8]),
                _ => unreachable!(),
            };
            if seen.insert(key) {
                all.insert(row[0], (topic, row, x));
            }
        }
        assert_eq!(
            seen.len(),
            match topic {
                "CHN" | "ASSET" => 1,
                "TTL" => 20,
                "HLD" => 6,
                "FRC" => 17,
                "RXP" => 30,
                "RDM" => 13,
                "NET" => 17,
                "RBT" => 12,
                _ => unreachable!(),
            },
            "{topic}"
        );
    }
    all
}

#[test]
fn asset_continuations() {
    let mut rows = selected();
    let Some(paths) = std::env::var_os("SEMANTIC_JOURNALS") else {
        verify("SAMPLE.ASSETS_NEXT", "BLOCK", || {
            let miner = addr(&account("channel M"));
            let chain = Chain::new(miner);
            let [a, b, p] = ["channel A", "channel B", "channel P"].map(account);
            let gate = Gate::new(miner, 1_000_000, V - 302, V - 2, V);
            let mut tip = gate.bind(&chain.parent(1_000_000));
            for (owner, n) in [(&a, 100), (&b, 2), (&p, 100)] {
                tip = fund(&tip, addr(owner), n * ONE);
            }
            let tx = signed(
                2,
                &[&p, &a, &b],
                &[],
                zhu(ONE / 100),
                0,
                T - 1,
                vec![channel_open(
                    ChannelId::from([1; 16]),
                    addr(&a),
                    2,
                    addr(&b),
                    3,
                )],
            );
            let fork = Fork {
                chain,
                gate,
                tip,
                txs: vec![tx],
            };
            failure(fork.submit(&fork.txs), "insufficient");
            repair(&fork, true);
        });
        finish();
        return;
    };
    for path in std::env::split_paths(&paths) {
        input::read(&path, |packet| {
            let id = packet["id"].as_str().unwrap();
            let Some((topic, row, x)) = rows.remove(id) else {
                return;
            };
            verify(&format!("NEXT.{id}"), "BLOCK", || {
                note(format!("Frozen continuation {}", row[13]));
                if let Some(projection) = x.first() {
                    note(format!("projection={projection}"));
                }
                let fork = Fork::restore(&packet, &row);
                match topic {
                    "CHN" | "ASSET" => repair(&fork, topic == "CHN"),
                    "TTL" | "HLD" => named(&fork, &x, topic == "TTL"),
                    "FRC" => fractions(&fork, &x),
                    "RXP" => rent(&fork, &row),
                    "RBT" => credits(fork, &x),
                    "NET" => rounding(&fork, &x),
                    "RDM" => redeem(&fork, &row, &x),
                    _ => unreachable!(),
                }
            })
        })
    }
    assert!(rows.is_empty(), "missing {:?}", rows.keys());
    finish()
}

fn script(source: &str) -> Act {
    let ir = vm::lang::lang_to_ircode(source, &mainnet::params::address_policy()).unwrap();
    maincall(vm::ir::convert_ir_to_bytecode(&ir).unwrap())
}
fn rounding(f: &Fork, x: &Row) {
    let p = account("round P");
    let a = addr(&p);
    let b = contract_id(a, 5);
    let left = x[11].parse::<u64>().unwrap();
    let quote = (x[9] != "∅").then(|| x[9].parse::<u64>().unwrap());
    let read = |ask, p_atoms| {
        let source = format!(
            "lib B = 1: {}\nvar q = B:quote()\nassert q == ({ask} as u64)\nassert balance_fungible(tx_main_addr(),u64_to_fold64(1025)) == ({p_atoms} as u64)\nreturn nil",
            b.to_readable()
        );
        signed(
            3,
            &[&p],
            &[a, b.to_addr()],
            zhu(F),
            99,
            T,
            vec![script(&source)],
        )
    };
    note(format!(
        "{} {}. Read B.quote() and P atoms {left}. The public u64 conversion maps both absent k and present zero to 0. Check presence before and after.",
        x[4], x[5]
    ));
    assert_eq!(holding(&f.tip, a, 1025), left);
    assert_eq!(holding(&f.tip, b.to_addr(), 1025), 6 - left);
    let status = |tip: &Snap| {
        VMStateRead::wrap(&reader(tip))
            .ctrtstatus(&b)
            .unwrap()
            .map(|s| s.to_status_map().unwrap().get(b"k"))
            .unwrap_or(Scalar::Nil)
    };
    let k = quote.map_or(Scalar::Nil, Scalar::U64);
    let n = quote.unwrap_or(0);
    assert_eq!(status(&f.tip), k);
    let readback = f.submit(&[read(n, left)]).unwrap();
    assert_eq!(status(&readback.snapshot), k);
    failure(f.submit(&[read(n + 1, left)]), "ThrowAbort(652)");
    if left > 0 {
        assert_eq!(x[5], "Exact");
        assert_eq!(left % 2, 0);
        note("Deposit the remaining even lot once. Quote at the next transaction must be three.");
        let transfer = Act::TransferAssetTo(protocol::transfer::TransferAssetTo::new(
            b.to_addr().into(),
            asset(1025, left),
        ));
        let settle = signed(3, &[&p], &[], zhu(F), 99, T - 1, vec![transfer]);
        let out = f.submit(&[settle, read(3, 0)]).unwrap();
        assert_eq!(holding(&out.snapshot, b.to_addr(), 1025), 6);
        assert_eq!(status(&out.snapshot), Scalar::U64(3));
        assert_eq!(holding(&out.snapshot, a, 1025), 0);
    }
}

// The funding transaction is signed by the earlier setup miner from its own
// credit. Rejected paths use height H for that transfer. Accepted paths use it
// as a preamble at H+1. Neither path rewrites A's account to pay for a read.
fn credits(mut f: Fork, x: &Row) {
    let prior = account("prior M");
    let a = account("RBT A");
    let credit = x[25].parse::<u64>().unwrap();
    assert_eq!(credit % 21, 0);
    let live = credit / 21;
    let grant = signed(
        2,
        &[&prior],
        &[],
        zhu(F),
        0,
        T - 1,
        vec![pay(addr(&a), Amount::mei(1))],
    );
    let mut prefix = vec![grant];
    if x[15] == "REJECT" {
        let block = f.gate.build(f.chain.miner, &prefix);
        let out = f.submit(&prefix).unwrap();
        assert_eq!(out.snapshot.bind().block_hash, block.hash());
        assert_eq!(zbal(&out.snapshot, addr(&a)), zbal(&f.tip, addr(&a)) + ONE);
        f.tip = out.snapshot;
        f.gate = Gate::new(f.chain.miner, H + 1, V - 2, V - 1, V);
        f.gate.parent = block;
        prefix.clear();
    }
    assert_eq!(f.tip.bind().height, H);
    note(format!(
        "Signed one-HAC grant from prior M. At H+1 check {live} live blocks, 02 absent, then try 01 allocation independently."
    ));
    let submit = |source: &str| {
        let mut txs = prefix.clone();
        txs.push(signed(3, &[&a], &[], zhu(F), 99, T, vec![script(source)]));
        f.submit(&txs)
    };
    let sentence = if live == 0 {
        "assert stat is nil\nassert storage_load(1 as u8) is nil".to_string()
    } else {
        format!(
            "assert item_get(stat,0) == ({live} as u64)\nassert item_get(stat,1) == 0\nassert storage_load(1 as u8) == 2"
        )
    };
    submit(&format!("var stat = storage_stat(1 as u8)\n{sentence}\nassert storage_stat(2 as u8) is nil\nreturn nil")).unwrap();
    let alloc =
        submit("storage_new(1 as u8,3 as u8,1)\nassert storage_load(1 as u8) == 3\nreturn nil");
    if live == 0 {
        alloc.unwrap();
    } else {
        failure(alloc, "StorageKeyExists(560)");
    }
}
