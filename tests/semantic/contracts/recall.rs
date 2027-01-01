use super::*;

struct Recall {
    base: Snap,
    clean: Snap,
    images: Vec<ContractSto>,
    admission: String,
}

// Bind RCL's stated size bands with an unreachable private routine. The
// additional export in L1 is a separate function in the paid edit packet.
fn size500(mut image: ContractSto) -> ContractSto {
    let mut filler = vec![NOP as u8; 500 - image.size() - 13 - 2];
    filler.extend(bc![P0, RET]);
    let mut funcs = image.userfuncs.as_list().to_vec();
    funcs.push(u(7, false, filler));
    image.userfuncs = ContractUserFuncList::from(funcs).unwrap();
    assert_eq!(image.size(), 500);
    image
}
impl Recall {
    fn setup(f: &Fixture, hold: bool, new: bool) -> Self {
        let bridge = |local| {
            u(
                2,
                false,
                bc![if local { CALLSELF } else { CALLTHIS }, 0, 0, 0, 3, RET],
            )
        };
        let dummy = u(3, false, bc![PU8, 9, RET]);
        let l = size500(image(
            &[],
            &[],
            vec![hook(1, bc![END])],
            vec![bridge(false), dummy.clone()],
        ));
        let k = size500(image(&[], &[], vec![], vec![bridge(false), dummy]));
        let mut body = bc![P1, P1, SGET, P1, CALL, 5, 0, 0, 0, 0, 2, POP];
        if !hold {
            body.extend(bc![POP, P1, SGET]);
        }
        body.extend(bc![P1, ADD, SPUT, P0, RET]);
        let work = u(1, true, body);
        let parent = size500(image(&[], &[f.c(1)], vec![], vec![work.clone()]));
        let tick = u(3, false, bc![P1, P1, SGET, P1, ADD, SPUT, P0, RET]);
        let mut images = vec![l, k, parent];
        for n in 4..=8 {
            let (parents, funcs) = if n >= 7 {
                (vec![f.c(3)], vec![tick.clone()])
            } else {
                (vec![], vec![work.clone(), tick.clone()])
            };
            images.push(size500(image(
                &parents,
                &[f.c(if n <= 5 { 1 } else { 2 })],
                vec![hook(0, bc![P1, PU8, 4, SPUT, END])],
                funcs,
            )));
        }
        let mut updates = Vec::new();
        if new {
            let edit = packet(1, vec![], vec![bridge(true), u(8, true, bc![P0, RET])]);
            updates.push(f.tx(7, 99, f.c(1), vec![update(f.c(1), edit.clone())]));
            let base = f.setup(&images[..6], &updates);
            images[0] = edited(&images[0], &edit);
            assert_eq!(images[0].size(), 515);
            Self::prepare(f, base, images)
        } else {
            let base = f.setup(&images[..6], &[]);
            Self::prepare(f, base, images)
        }
    }
    fn prepare(f: &Fixture, base: Snap, images: Vec<ContractSto>) -> Self {
        let mut model = base.clone();
        let mut admission = String::new();
        // U's library declares Change. Verify the failed deployment
        // separately. Do not modify the declared inheritance to make it fit.
        for n in 7..=8 {
            let contract = &images[n as usize - 1];
            let tx = f.deployment(n, contract);
            let err = f
                .chain
                .block(&base, &[tx])
                .err()
                .expect("D/E inheritance admission unexpectedly changed");
            assert!(err.contains("inherited dependency"), "{err}");
            admission = err;
            model = seed_image(&model, f.c(n), contract);
            model = seed_status(&model, f.c(n), &slots(&[4]));
        }
        Self {
            base: fund(&model, f.p, 10_000_000_000),
            clean: fund(&base, f.p, 10_000_000_000),
            images,
            admission,
        }
    }

    // Changing the parent list alone still fails because the original L
    // declares Change. Deploy separate locked variants at revision zero.
    // They cannot witness an in-place update of L.
    fn signed_opening(&self, f: &Fixture) -> (Snap, Vec<ContractSto>) {
        let mut records = self.images.clone();
        for nonce in 7..=8 {
            let mut image = records[nonce as usize - 1].clone();
            image.inherit = ContractAddrListW1::from(vec![f.c(3), f.c(1)]).unwrap();
            assert_eq!(image.library.as_list(), &[f.c(2)]);
            let denial = f
                .chain
                .block(&self.clean, &[f.deployment(nonce, &image)])
                .err()
                .unwrap();
            assert!(denial.contains("must be update-locked"), "{denial}");
        }
        records[0].metas.revision = 0u16.into();
        records[0].abstcalls = ContractAbstCallList::default();
        // Rebind only the unreachable selector 7 to keep every size band.
        for i in [0usize, 6, 7] {
            let expected = self.images[i].size();
            let delta = expected as isize - records[i].size() as isize;
            let filler = records[i]
                .userfuncs
                .as_mut()
                .iter_mut()
                .find(|x| x.sign[3] == 7)
                .unwrap();
            let pad = filler
                .code_stuff
                .data
                .as_ref()
                .len()
                .checked_add_signed(delta)
                .unwrap()
                - 2;
            *filler = u(7, false, [vec![NOP as u8; pad], bc![P0, RET]].concat());
            assert_eq!(records[i].size(), expected);
        }
        note(format!(
            "CONTROL signed immutable L revision 0, {} bytes, bridge {}, D/E parents [U], local library [K]. Separate deployment. No upgrade in this history.",
            records[0].size(),
            if self.images[0].metas.revision.uint() == 1 {
                "Self"
            } else {
                "This"
            }
        ));
        let signed = fund(&f.setup(&records, &[]), f.p, 10_000_000_000);
        for (i, image) in records.iter().enumerate() {
            let kv = if i < 3 { vec![] } else { slots(&[4]) };
            check_record(&signed, f.c(i as u32 + 1), image, &kv, 0);
        }
        (signed, records)
    }

    fn signed_composition(
        f: &Fixture,
        tx: &Tx,
        r: &Row,
        n: u16,
        cost: Cost,
        control: &(Snap, Vec<ContractSto>),
    ) {
        let (signed, records) = control;
        let out = run(
            f,
            signed,
            std::slice::from_ref(tx),
            "",
            &[Prediction::new(cost, r[7])],
            true,
        );
        Self::observe(f, r, n, records, &out);
        note(
            "CONTROL complete. The following focal block uses the original conditional [U] and the stipulated revision of L.",
        );
    }

    fn check(
        &self,
        f: &Fixture,
        r: &Row,
        n: u16,
        primary: bool,
        control: Option<&(Snap, Vec<ContractSto>)>,
    ) {
        let recipe = r[1].split('-').collect::<Vec<_>>();
        let [x, y] = *recipe[2].as_bytes().first_chunk::<2>().unwrap();
        let mut list = vec![f.c(4 + u32::from(x - b'A'))];
        if x != y {
            list.push(f.c(4 + u32::from(y - b'A')));
        }
        let [hi, lo] = n.to_be_bytes();
        let mut acts = vec![main_raw(bc![BURN, hi, lo, END])];
        if let Some(w) = recipe[0].strip_prefix('w') {
            let w = num::<usize>(w);
            let mut b = bc![P1, P1, P1, MULDIV, POP].repeat(w / 16);
            b.extend(vec![NOP as u8; w % 16]);
            b.extend(bc![PFALSE, RET]);
            acts.push(main_raw(b));
        }
        acts.push(s11(vec![
            main_raw(bc![P1, CALLEXT, 1, 0, 0, 0, 1, POP, PTRUE, RET]),
            main_raw(bc![P1, CALLEXT, list.len(), 0, 0, 0, 1, POP, PFALSE, RET]),
        ]));
        let tx = f.multi(8, num(r[2]), &list, acts, false);
        let mut cost = costs(r, 9);
        cost[1] += i64::from(n);
        let hypothetical = x >= b'D' || y >= b'D';
        if primary && hypothetical {
            note(
                "Sibling admission controls for D and E precede the conditional focal transaction.",
            );
            for nonce in 7..=8 {
                let req = f.deployment(nonce, &self.images[nonce as usize - 1]);
                let refusal = f.chain.block(&self.clean, &[req]).err().unwrap();
                assert!(refusal.contains("inherited dependency"));
            }
            Self::signed_composition(f, &tx, r, n, cost, &self.signed_opening(f));
        } else if hypothetical && let Some(control) = control {
            Self::signed_composition(f, &tx, r, n, cost, control);
        }
        let start = if hypothetical {
            &self.base
        } else {
            &self.clean
        };
        let out = run(f, start, &[tx], "", &[Prediction::new(cost, r[7])], true);
        let records = &self.images[..if hypothetical { 8 } else { 6 }];
        Self::observe(f, r, n, records, &out);
        if hypothetical {
            blocked(format!(
                "Focal MODEL execution checked on D/E records seeded as specified. Signed kind 40 deployment rejected: {}. U links L, a mutable inherited dependency.",
                self.admission
            ));
        } else {
            note("Signed deployment of L, K, U, A, B and C. No D/E records in this opening.");
        }
    }

    fn observe(f: &Fixture, r: &Row, n: u16, records: &[ContractSto], out: &ResultState) {
        let trace = &out.reports[0];
        assert_eq!(out.kept == 1, r[6] == "ACCEPT");
        let mut actual = Vec::new();
        let mut attempt = 0;
        for frame in &trace.frames {
            if frame.code.starts_with(&bc![P1, CALLEXT]) {
                attempt += 1;
            }
            for site in &frame.sites {
                if let Some(after) = &site.resumed {
                    let (kind, value) = match frame.code[site.pc] {
                        op if op == SGET as u8 => ('r', after.last()),
                        op if op == SPUT as u8 => ('w', site.operands.last()),
                        _ => continue,
                    };
                    let Some(Value::U8(v)) = value else {
                        panic!("counter must stay U8")
                    };
                    actual.push((site.ordinal, format!("{attempt}{kind}{v}")));
                }
            }
        }
        actual.sort_by_key(|x| x.0);
        let expected = r[17]
            .split(',')
            .filter(|s| *s != "-" && !s.ends_with("skip"))
            .collect::<Vec<_>>();
        assert_eq!(
            actual.iter().map(|a| a.1.as_str()).collect::<Vec<_>>(),
            expected,
            "{} at n={n}",
            r[0]
        );
        for (i, record) in records.iter().enumerate() {
            let keys = if i < 3 {
                vec![]
            } else {
                let label = (b'A' + (i - 3) as u8) as char;
                let v = r[14].strip_prefix(label).map(num).unwrap_or(4);
                slots(&[v])
            };
            check_record(&out.snap, f.c(i as u32 + 1), record, &keys, 0);
        }
        note(format!("{} stop={} paid accesses={actual:?}", r[0], r[8]));
    }
}
fn fixture_index(profile: &str) -> usize {
    2 * usize::from(profile.starts_with("hold")) + usize::from(profile.contains("-new-"))
}
#[test]
fn recall_meter() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/recall-meter.tsv"));
    let primary = cases("RCL");
    assert_eq!((primary.len(), table.len()), (84, 2430));
    let fixtures = (0..4)
        .map(|i| Recall::setup(&f, i >= 2, i % 2 == 1))
        .collect::<Vec<_>>();
    for row in &primary {
        verify(row[0], "MODEL", || {
            let r = table.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            let n = number_after(row[15], "n=") as u16;
            assert!((num(r[4])..=num(r[5])).contains(&n));
            assert!(row[6].starts_with(r[1]));
            assert_eq!(number_after(row[6], "m="), num::<u64>(r[2]));
            assert_eq!(r[6], row[8]);
            fixtures[fixture_index(r[1])].check(&f, r, n, true, None);
        });
    }
    finish();
}

#[test]
fn recall_read_before() {
    recall_interval_endpoints(0)
}
#[test]
fn recall_read_after() {
    recall_interval_endpoints(1)
}
#[test]
fn recall_hold_before() {
    recall_interval_endpoints(2)
}
#[test]
fn recall_hold_after() {
    recall_interval_endpoints(3)
}
fn recall_interval_endpoints(slot: usize) {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/recall-meter.tsv"));
    let fixture = Recall::setup(&f, slot >= 2, slot % 2 == 1);
    for r in table.iter().filter(|r| fixture_index(r[1]) == slot) {
        verify(r[0], "MODEL", || {
            fixture.check(&f, r, num(r[4]), false, None);
            if r[4] != r[5] {
                fixture.check(&f, r, num(r[5]), false, None);
            }
        });
    }
    finish();
}

// Execute every n in each frozen interval. Origins involving D/E retain the
// blocked status even on exact agreement. Their first block is the admitted
// immutable variant. Their second uses the stated, hypothetical opening.
fn expanded_recall(slot: usize, lane: usize, lanes: usize) {
    let f = Fixture::new();
    let fixture = Recall::setup(&f, slot >= 2, slot % 2 == 1);
    let control = fixture.signed_opening(&f);
    let table = rows(include_str!("../../../semantics/hvm/recall-meter.tsv"));
    for r in table.iter().filter(|r| fixture_index(r[1]) == slot) {
        let lo = num::<u16>(r[4]);
        let hi = num::<u16>(r[5]);
        for n in (lo..=hi).skip(lane).step_by(lanes) {
            verify(&format!("R9.{}.{n}", r[0]), "MODEL", || {
                fixture.check(&f, r, n, false, Some(&control))
            });
        }
    }
    finish();
}

macro_rules! full_recall {
    ($name:ident, $slot:expr,$lane:expr,$lanes:expr) => {
        #[test]
        #[cfg_attr(
            debug_assertions,
            ignore = "Run the complete recall meter in release mode"
        )]
        fn $name() {
            expanded_recall($slot, $lane, $lanes)
        }
    };
}
full_recall!(full_meter_recall_read_old_a, 0, 0, 2);
full_recall!(full_meter_recall_read_old_b, 0, 1, 2);
full_recall!(full_meter_recall_read_new, 1, 0, 1);
full_recall!(full_meter_recall_hold_old, 2, 0, 1);
full_recall!(full_meter_recall_hold_new, 3, 0, 1);

// The first block deploys the six admissible images. New profiles include
// the actual Change of L. The two following D/E admissions must still fail.
#[test]
fn signed_origin_recall() {
    let f = Fixture::new();
    for (mode, hold) in [("read", false), ("hold", true)] {
        for (version, new) in [("old", false), ("new", true)] {
            verify(&format!("ORIGIN.RCL.{mode}.{version}"), "BLOCK", || {
                let r = Recall::setup(&f, hold, new);
                for (i, image) in r.images[..6].iter().enumerate() {
                    let cells = if i < 3 { vec![] } else { slots(&[4]) };
                    check_record(&r.clean, f.c(i as u32 + 1), image, &cells, 0);
                }
                let root = publication::digest(&publication::materialize(&r.clean));
                let seeded = publication::digest(&publication::materialize(&r.base));
                note(format!("ROOT {root}"));
                note(format!("SEEDED {seeded}"));
            });
        }
    }
    finish();
}
