//! D02 is an open interpretation, including on an executable mainnet build.
//! Evaluate the two frozen accounting branches independently of the block.
//! The signed run observes which branch this build implements.
use super::*;

const OPENING: u64 = 200000 * HAC;
const Q: [u64; 7] = [255, 256, 65535, 65536, 65537, 16777215, 16777216];

fn detail(ok: bool, q: u64, sequence: &str) -> String {
    if ok {
        let owner = if sequence == "E" { 'A' } else { 'B' };
        format!(
            "{owner} owns ok, h=H. Debit A {} units, edit burn {} u238",
            q + 100,
            q * 100_000_000
        )
    } else {
        "A owns x0, h=H−200. No debit, transfer, edit or reward".into()
    }
}

#[test]
fn fee_width_d02() {
    let [a, b, m, history] = ["D02 A", "D02 B", "D02 M", "D02 setup"].map(account);
    let (aa, bb) = (addr(&a), addr(&b));
    let chain = Chain::new(addr(&m));
    let prior = Chain::new(addr(&history));
    let stamp = H - 200;
    let parent = init(&prior, stamp, &[(&a, OPENING + HAC), (&b, 100 * HAC)]);
    let seeded = seed(&parent, &[(aa, &[1])], &[]);
    let old = content(1, b"x0");
    let push = Act::HacdInscPush(HacdInscPush {
        diamonds: batch(&[1]),
        protocol_cost: WireAmount::from_amount(Amount::zero()),
        engraved_type: 1.into(),
        engraved_content: old.content.clone(),
    });
    let built = decide(
        &prior,
        &seeded,
        &[tx(2, &[&a], Amount::mei(1), 0, 1, vec![push])],
        "ACCEPT",
        "",
    );
    let p = advance(&built, H);
    assert_eq!(zbal(&p, aa), OPENING);
    assert_eq!(read(&p, 1), primary(aa, stamp, vec![old.clone()]));
    let mut count = 0;
    for line in include_str!("../../../semantics/review/alternatives.tsv")
        .lines()
        .skip(1)
    {
        let row = line.split('\t').collect::<Vec<_>>();
        if row[1] != "D02" {
            continue;
        }
        let k = count;
        count += 1;
        verify(row[0], "BLOCK", || {
            assert_eq!(row[0], format!("FORK-{:03}", 13 + k));
            assert_eq!(
                (row[2], row[4], row[5]),
                ("MAIN", "whole ≤4", "magnitude ≤4")
            );
            let q = Q[k / 3];
            let order = ["E", "E T", "T E"][k % 3];
            let width = (64 - q.leading_zeros() as usize).div_ceil(8);
            assert_eq!(row[3], format!("{order} with q={q}, bytes {width}+2"));
            let fee = Amount::coin(q, 246);
            let expected = [
                vec![246, width as u8],
                q.to_be_bytes()[8 - width..].to_vec(),
            ]
            .concat();
            assert_eq!(fee.encode(), expected);
            assert_eq!(fee.size(), width + 2);
            let whole = width + 2 <= 4;
            let magnitude = width <= 4;
            let verdict = |ok| if ok { "ACCEPT" } else { "REJECT" };
            for (allowed, col) in [(whole, 6), (magnitude, 7)] {
                assert_eq!(row[col], verdict(allowed));
                assert_eq!(row[col + 2], detail(allowed, q, order));
            }
            assert_eq!(
                row[10],
                if whole == magnitude {
                    "control"
                } else {
                    "admission"
                }
            );
            note(format!(
                "D02 OPEN q={q} order={order} bill={} whole={} magnitude={} distinction={}",
                hex::encode(&expected),
                row[6],
                row[7],
                row[10]
            ));
            note(format!(
                "whole prediction={} magnitude prediction={}",
                row[8], row[9]
            ));
            let sign = if order == "T E" {
                vec![&a, &b]
            } else {
                vec![&a]
            };
            let current = content(1, b"ok");
            let candidate = |name_no, id| {
                let e = edit(1, 0, q, current.clone());
                let Act::HacdInscEdit(ref packet) = e else {
                    unreachable!()
                };
                assert_eq!(packet.protocol_cost.encode(), expected);
                let transfer = one(bb, name_no);
                let acts = match order {
                    "E" => vec![e],
                    "T E" => vec![transfer, e],
                    _ => vec![e, transfer],
                };
                tx(2, &sign, Amount::mei(1), 0, id, acts)
            };
            let submitted = candidate(1, k as u64 + 5);
            let (out, rc) = verdict_with_receipts(
                &chain,
                &p,
                &[submitted],
                verdict(whole),
                "protocol cost amount size cannot exceed 4 bytes",
            );
            let owner = if whole && order != "E" { bb } else { aa };
            let edit_owner = if order == "T E" { bb } else { aa };
            let initial = mint(&p);
            let mut after = initial.clone();
            let (paid, credit, burn) = if whole {
                (HAC, HAC / 10, q * 1_000_000)
            } else {
                (0, 0, 0)
            };
            if whole {
                after.dia_insc_edit = Uint8::from(initial.dia_insc_edit.uint() + 1);
                after.diamond_insc_burn_238 = Uint12::from(
                    initial.diamond_insc_burn_238.uint() + u128::from(q) * 100_000_000,
                );
                assert_eq!(read(&out, 1), primary(owner, H, vec![current.clone()]));
                assert_eq!(rc.len(), 1);
                assert!(
                    matches!(&business_events(&rc)[..],[MainnetEvent::InscriptionEdit(e)]
                    if e.owner==edit_owner && e.payer==aa && e.diamond==name(1) && e.index.uint()==0 && e.inscription==current)
                );
                assert!(
                    matches!(&burns(&rc,34)[..],[(payer,base::TransferAsset::Hac(x))] if *payer==aa && units(x,246)==u128::from(q))
                );
                let handoffs = events(&rc)
                    .into_iter()
                    .filter_map(|e| match e {
                        EventData::Transfer { transfer } => Some(transfer),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(handoffs.len(), usize::from(order != "E"));
                if let Some(t) = handoffs.first() {
                    assert_eq!((t.from, t.to, t.action_kind), (aa, bb, 5));
                    assert_eq!(t.asset, base::TransferAsset::Diamond(batch(&[1])));
                }
            } else {
                assert_eq!(p.id(), out.id());
                assert_eq!(read(&out, 1), primary(aa, stamp, vec![old.clone()]));
                // A bad transfer ahead of E must stop first. The very same
                // transfer behind E cannot suppress the width rejection.
                if order != "E" {
                    decide(
                        &chain,
                        &p,
                        &[candidate(2, 66)],
                        "REJECT",
                        if order == "T E" {
                            "not exist|not found|diamond"
                        } else {
                            "amount size"
                        },
                    );
                }
                if order == "T E" {
                    let prefix = decide(
                        &chain,
                        &p,
                        &[tx(2, &[&a], Amount::mei(1), 0, 67, vec![one(bb, 1)])],
                        "ACCEPT",
                        "",
                    );
                    assert_eq!(read(&prefix, 1), primary(bb, stamp, vec![old.clone()]));
                    note(
                        "Separate signed transfer prefix reaches B. Failed full transaction publishes no owner change.",
                    );
                }
            }
            assert_eq!(mint(&out), after);
            assert_eq!(check_fees(&p, &out, paid, credit, burn), 0);
            assert_eq!(zbal(&out, aa), OPENING - paid - burn);
            assert_eq!(zbal(&out, bb), 100 * HAC);
            assert_eq!(
                zbal(&out, addr(&m)),
                if whole { 8 * HAC + credit } else { 0 }
            );
            rights(&p, &out, aa, if owner == aa { &[1] } else { &[] });
            rights(&p, &out, bb, if owner == bb { &[1] } else { &[] });
            let signer = if owner == aa { &a } else { &b };
            let again = || {
                tx(
                    2,
                    &[signer],
                    Amount::mei(1),
                    0,
                    75,
                    vec![edit(1, 0, 10, content(1, b"nx"))],
                )
            };
            let ready = if whole {
                decide(&chain, &out, &[again()], "REJECT", "cooldown");
                decide(
                    &chain,
                    &advance(&out, H + 199),
                    &[again()],
                    "REJECT",
                    "cooldown",
                );
                H + 200
            } else {
                H + 1
            };
            let fresh = decide(&chain, &advance(&out, ready), &[again()], "ACCEPT", "");
            assert_eq!(
                read(&fresh, 1),
                primary(owner, ready, vec![content(1, b"nx")])
            );
            note(format!(
                "Observed whole-packet branch, edit owner if reached={edit_owner:?}, owner={owner:?} burn_zhu={burn} next_edit={ready}. No policy approval."
            ));
        })
    }
    assert_eq!(count, 21);
    finish();
}
