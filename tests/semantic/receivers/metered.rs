//! DMC. Meter both ends of every interval, then probe the two independent
//! status maps and leases from the resulting head.
use super::*;
use field::{AssetAmt, AssetSmelt, Fold64};
use protocol::mainnet::{asset::AssetCreate, state::MintStateRead};
use vmwire::rt::{
    Bytecode::*,
    bytecode::{decode_instruction, instructions},
};

fn fold(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
fn atoms(n: u64) -> AssetAmt {
    AssetAmt {
        serial: fold(1025),
        amount: fold(n),
    }
}
fn callback(profile: &str, role: char) -> Vec<u8> {
    if let Some(term) = profile.strip_prefix(role) {
        if term == "no" {
            return bc![P1, P2, SPUT, PTRUE, RET];
        }
        let [hi, lo] = (num(term) as u16).to_be_bytes();
        return bc![P1, P2, PU16, hi, lo, SNEW, END];
    }
    bc![P1, P2, SPUT, END]
}
fn padded(hooks: Vec<(u8, Vec<u8>)>) -> ContractSto {
    let mut methods = vec![user(
        1,
        vec![],
        None,
        bc![P1, SGET, POP, P1, SLOAD, POP, END],
    )];
    let mut img = image(hooks);
    let mut pad = bc![NOP];
    pad.extend(bc![END]);
    methods.push(user(2, vec![], None, pad));
    let len = functions(img.clone(), methods.clone()).size();
    let mut code = vec![NOP as u8; 481 - len];
    code.extend(bc![END]);
    methods[1] = user(2, vec![], None, code);
    img = functions(img, methods);
    assert_eq!(img.size(), 480);
    assert_eq!(load(&img), 40);
    img
}
struct Shipment {
    start: Snap,
    metadata: AssetSmelt,
}
impl Shipment {
    fn setup(w: &World, profile: &str) -> Self {
        let a = padded(vec![
            (50, callback(profile, 'A')),
            (58, bc![PNIL, NTCTL, 1, POP, END]),
            (68, bc![END]),
        ]);
        let mut payable = bc![PNIL, NTCTL, 1, POP];
        payable.extend(if matches!(profile, "retry" | "cancel") {
            bc![PTRUE, RET]
        } else {
            bc![END]
        });
        let b = padded(vec![(50, callback(profile, 'B')), (68, payable)]);
        let metadata = AssetSmelt {
            serial: fold(1025),
            issuer: addr(&w.n),
            supply: fold(2),
            decimal: 0u8.into(),
            ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
            name: BytesW1::from(b"Token".to_vec()).unwrap(),
        };
        let issue = signed(
            2,
            &[&w.n],
            &[],
            zhu(FEE),
            0,
            NOW - 500,
            vec![Act::AssetCreate(AssetCreate {
                metadata: metadata.clone(),
                protocol_cost: zhu(8 * HAC),
            })],
        );
        let setup = w.setup_tx(
            0,
            vec![Act::TransferAssetTo(TransferAssetTo::new(
                w.v.into(),
                atoms(2),
            ))],
        );
        let start = fund(&w.setup(&[a, b], &[issue, setup]), w.p, 100 * HAC);
        Self { start, metadata }
    }
    fn run(&self, w: &World, r: &Row, n: u64, primary: bool) {
        note(format!("{} n={n} misses {} bases {}", r[0], r[15], r[21]));
        let (route, profile) = r[1].split_once('-').unwrap();
        let [hi, lo] = (n as u16).to_be_bytes();
        let pad = maincall(bc![BURN, hi, lo, END]);
        let x = |to: Address| {
            Act::TransferAssetFromTo(TransferAssetFromTo::new(w.v.into(), to.into(), atoms(1)))
        };
        let first = if route == "host" {
            let body = [w.v.encode(), w.a(2).encode(), atoms(1).encode()].concat();
            assert_eq!(body.len(), 45);
            maincall([literal(&body), bc![ACTION, 19, END]].concat())
        } else {
            x(w.a(2))
        };
        let alt = if profile == "retry" {
            x(addr(&w.i))
        } else {
            pay(w.o, 1)
        };
        let tx = w.tx(num(r[2]) as u8, 1, None, vec![pad, one(vec![first, alt])]);
        let mut cost = vector(r, 9);
        cost[1] += n as i64;
        let stop = if r[7] == "LOGIC" { "D.true" } else { r[7] };
        let bill = Bill {
            cost,
            stop,
            delta: if r[14] == "F" { -1 } else { 0 },
            bitmap: if r[14] == "AB" { "01" } else { "02" },
        };
        let (head, reps) = w.run(&self.start, &[tx], &[bill]);
        let t = &reps[0];
        let entered = t
            .frames
            .iter()
            .filter(|f| f.code.starts_with(&bc![P1, P2]))
            .collect::<Vec<_>>();
        assert_eq!(entered.len(), r[19].trim_matches('-').len());
        let writes = t
            .frames
            .iter()
            .flat_map(|f| {
                f.sites.iter().filter_map(|s| {
                    ([SPUT as u8, SNEW as u8].contains(&f.code[s.pc]) && s.resumed.is_some())
                        .then_some(s)
                })
            })
            .count();
        assert_eq!(writes, r[20].trim_matches('-').len());
        if let Some((_, kind)) = r[8].split_once('.') {
            let f = if r[8] == "M.action" {
                t.frames
                    .iter()
                    .find(|f| f.code.starts_with(&bc![PBUF, 45]))
                    .unwrap()
            } else {
                t.frames.last().unwrap()
            };
            let opcode = match kind {
                "new" => Some(SNEW),
                "put" => Some(SPUT),
                "defer" => Some(NTCTL),
                "action" => Some(ACTION),
                "end" => Some(END),
                "true" => Some(PTRUE),
                "ret" => Some(RET),
                "term" => Some(PU16),
                "key" => Some(P1),
                "value" => Some(P2),
                "pop" => Some(POP),
                "push" => Some(PBUF),
                "base" => {
                    assert!(f.returned.is_some());
                    None
                }
                "vote" => {
                    assert_eq!(f.returned, Some(Value::Bool(true)));
                    None
                }
                "load" | "fee" => None,
                _ => unreachable!(),
            };
            if let Some(opcode) = opcode {
                let ins = if let Some(site) = f.sites.last().filter(|s| s.resumed.is_none()) {
                    decode_instruction(&f.code, site.pc).unwrap()
                } else {
                    instructions(&f.code)
                        .map(Result::unwrap)
                        .find(|ins| ins.end() == f.stopped_pc)
                        .unwrap()
                };
                assert_eq!(ins.opcode, opcode, "first unpaid instruction");
            }
        }
        let quantities = match r[14] {
            "AB" => [1, 1, 0],
            "AE" => [1, 0, 1],
            _ => [2, 0, 0],
        };
        for (a, q) in [w.v, w.a(2), addr(&w.i)].into_iter().zip(quantities) {
            let state = CoreStateRead::wrap(&reader(&head))
                .balance(&a)
                .unwrap()
                .unwrap_or_default();
            let expected = if q > 0 { vec![atoms(q)] } else { vec![] };
            assert_eq!(state.assets.as_list(), &expected);
        }
        assert_eq!(zbal(&head, w.o), u64::from(r[14] == "F"));
        assert_eq!(
            MintStateRead::wrap(&reader(&head))
                .asset(&fold(1025))
                .unwrap()
                .as_ref(),
            Some(&self.metadata)
        );
        let mut expected = vec![];
        for (role, i) in [('A', 1), ('B', 2)] {
            let wrote = r[14] == "AB" || (role == 'A' && r[14] == "AE");
            let rent = wrote && profile == format!("{role}5220");
            let stamp = wrote && !rent;
            if stamp {
                state_is(&head, w.c(i), &[(1, Value::U8(2))]);
            } else {
                state_is(&head, w.c(i), &[]);
            }
            let key = state::VMState::skey(
                &w.a(i),
                &Value::U8(1),
                64,
                &mainnet::params::address_policy(),
            )
            .unwrap();
            let lease = state::VMStateRead::wrap(&reader(&head))
                .ctrtkvdb(&key)
                .unwrap();
            if rent {
                let rec = lease.unwrap();
                assert_eq!(
                    (
                        rec.charge.uint(),
                        rec.live_credit.uint(),
                        rec.recover_credit.uint(),
                        rec.data
                    ),
                    (H, 2100 * 5220, 0, Value::U8(2))
                );
            } else {
                assert!(lease.is_none());
            }
            expected.push((stamp, rent));
        }
        if primary {
            let body = bc![
                PNIL,
                CALLEXTVIEW,
                1,
                0,
                0,
                0,
                1,
                POP,
                PNIL,
                CALLEXTVIEW,
                2,
                0,
                0,
                0,
                1,
                POP,
                END
            ];
            let probe = signed(
                3,
                &[&w.sponsor],
                &[w.p, w.v, w.a(2)],
                zhu(FEE),
                99,
                NOW - 1,
                vec![maincall(body)],
            );
            let (_, logs) = w.run(&head, &[probe], &[Bill::subtotal("-", 0)]);
            for (op, is_rent) in [(SGET, false), (SLOAD, true)] {
                let observed: Vec<_> = sites(&logs[0], op as u8)
                    .map(|(_, s)| reply(s).unwrap().clone())
                    .collect();
                let expected: Vec<_> = expected
                    .iter()
                    .map(|&(stamp, rent)| {
                        if if is_rent { rent } else { stamp } {
                            Value::U8(2)
                        } else {
                            Value::Nil
                        }
                    })
                    .collect();
                assert_eq!(observed, expected);
            }
        }
    }
}
#[test]
fn dmc_shipment_costs() {
    let w = World::new("metered");
    let mut setups = std::collections::HashMap::new();
    let cases = cases("DMC");
    let rows = table(include_str!("../../../semantics/hvm/drain-meter.tsv"));
    let full = std::env::var_os("SEMANTIC_FULL_DMC").is_some();
    for (index, c) in cases.iter().enumerate() {
        verify(c[0], "BLOCK", || {
            let focus = &rows[(at(c[15], "DRAING-") - 1) as usize];
            assert_eq!(c[8], focus[6]);
            let mut run = |r: &Row, n: u64, primary| {
                let profile = r[1].split_once('-').unwrap().1;
                setups
                    .entry(profile)
                    .or_insert_with(|| Shipment::setup(&w, profile))
                    .run(&w, r, n, primary);
            };
            let n = at(c[6], "n=");
            assert!((num(focus[4])..=num(focus[5])).contains(&n));
            run(focus, n, true);
            for r in rows.iter().skip(index).step_by(cases.len()) {
                if full {
                    for n in num(r[4])..=num(r[5]) {
                        run(r, n, false);
                    }
                } else {
                    for n in endpoints(r, 4) {
                        run(r, n, false);
                    }
                }
            }
        })
    }
    finish();
}
