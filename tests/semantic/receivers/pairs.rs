//! Compose local ticket and script transitions with a real block boundary.
//! A joined rejection loses the successful prefix and a split one retains it.
use super::scripts::Script;
use super::tickets::{price, rid_program, rid_trace, rid_tx};
use super::*;

struct Pair<'a> {
    world: &'a World,
    script: Option<Script>,
    profile: &'a str,
    rows: &'a [Row],
}
impl<'a> Pair<'a> {
    fn new(world: &'a World, rows: &'a [Row], profile: &'a str, script: bool) -> Self {
        Self {
            world,
            script: script.then(|| Script::new(world, profile, true)),
            profile,
            rows,
        }
    }
    fn parent(&self, x: u64) -> Snap {
        let w = self.world;
        if let Some(script) = &self.script {
            return script.parent(w, H, x, 30_000);
        }
        let (d, y) = rid_program(w, self.profile);
        fund(
            &fund(&w.parent(H, x, d, y), addr(&w.i), 5 * HAC),
            addr(&w.n),
            5 * HAC,
        )
    }
    fn tx(&self, step: u64, m: u8) -> Tx {
        match &self.script {
            Some(script) => script.rsp_tx(self.world, self.profile, step, m),
            None => rid_tx(self.world, self.profile, step, m),
        }
    }
    fn band(&self, before: &str, y: u64) -> &Row {
        let mut candidates = self.rows.iter().filter(|r| {
            r[1] == self.profile && r[3] == before && (num(r[4])..=num(r[5])).contains(&y)
        });
        let r = candidates
            .next()
            .unwrap_or_else(|| panic!("missing {} from {before} at {y}", self.profile));
        assert!(candidates.next().is_none(), "overlap at {y}");
        r
    }
    fn check(&self, head: &Snap, kept: &str) {
        let w = self.world;
        if let Some(script) = &self.script {
            script.check(w, head, kept);
            return;
        }
        for (account, key) in [(addr(&w.i), "I"), (addr(&w.n), "N"), (w.v, "V")] {
            assert_eq!(zbal(head, account), at(kept, key) * HAC, "{key} in {kept}");
        }
        let entries = kept
            .split('.')
            .skip(1)
            .filter(|s| !s.ends_with('n'))
            .map(|s| {
                let n = s.as_bytes()[1] - b'0';
                match s.as_bytes()[0] {
                    b'r' => (1, price(n)),
                    b's' => (2, price(n)),
                    key => (key, Value::U8(n)),
                }
            })
            .collect::<Vec<_>>();
        w.status(head, &entries);
    }
    fn trace(&self, r: &Row, y: u64, log: &Report) {
        if let Some(script) = &self.script {
            script.trace(self.world, log, r, y, true);
        } else {
            rid_trace(self.world, r, y, log);
        }
    }
    fn bill(&self, r: &Row) -> Bill {
        let bitmap = if self.script.is_some() {
            r[23]
        } else if r[13].ends_with('R') {
            "02"
        } else {
            "01"
        };
        Bill::local(r, 8).selected(bitmap)
    }
    fn initial(&self) -> &'static str {
        if self.script.is_some() {
            "X30000.V0.r-.d-"
        } else {
            "I5N5V0.rn.sn.an.bn"
        }
    }

    fn history(&self, x: u64, cut: bool, m1: u8, m2: u8, case: Option<&Row>) {
        let w = self.world;
        let parent = self.parent(x);
        let first = self.tx(1, m1);
        let second = self.tx(2, m2);
        let y1 = x - reserve(m1);
        let r1 = self.band("ROOT", y1);
        let b1 = self.bill(r1);
        let mut bills = vec![b1];
        let mut attempted = vec![r1[0]];
        let y2 = y1 as i64 + reserve(m1) as i64 + b1.delta
            - (b1.gross() * PRICE + FEE + reserve(m2)) as i64;
        let r2 = if b1.accept() && y2 >= 0 {
            Some(self.band(r1[14], y2 as u64))
        } else {
            None
        };
        if b1.accept() {
            attempted.push(r2.map_or("RESERVE", |r| r[0]));
            bills.push(r2.map_or(
                Bill {
                    cost: [0; 4],
                    delta: 0,
                    stop: "reserve",
                    bitmap: "-",
                },
                |r| self.bill(r),
            ));
        }
        let (head, logs) = if cut {
            let (h, mut trace) = w.run(&parent, std::slice::from_ref(&first), &bills[..1]);
            self.check(&h, r1[16]);
            if b1.accept() {
                let (end, more) = w.run(&h, std::slice::from_ref(&second), &bills[1..]);
                trace.extend(more);
                (end, trace)
            } else {
                (h, trace)
            }
        } else {
            w.run(&parent, &[first.clone(), second.clone()], &bills)
        };
        self.trace(r1, y1, &logs[0]);
        if let Some(r) = r2 {
            self.trace(r, y2 as u64, &logs[1]);
        } else if b1.accept() {
            assert!(logs[1].frames.is_empty(), "reserve failed after a VM entry");
        }
        let success = bills.last().unwrap().accept();
        let retained = if success {
            r2
        } else if cut && b1.accept() {
            Some(r1)
        } else {
            None
        };
        let kept = retained.map_or(self.initial(), |r| r[16]);
        self.check(&head, kept);
        let indexed = |tx: &Tx| {
            CoreStateRead::wrap(&reader(&head))
                .tx_exist(&tx.id())
                .unwrap()
                .map(|h| h.uint())
        };
        assert_eq!(indexed(&first), retained.is_some().then_some(H));
        assert_eq!(indexed(&second), success.then_some(H + u64::from(cut)));
        if let Some(row) = case {
            assert_eq!(row[15].split(',').next().unwrap(), attempted.join(">"));
            assert_eq!(at(row[15], "y1="), y1);
            if b1.accept() {
                let second_y = row[15]
                    .split_once("y2=")
                    .unwrap()
                    .1
                    .split(',')
                    .next()
                    .unwrap()
                    .parse::<i64>()
                    .unwrap();
                assert_eq!(second_y, y2);
            }
            assert_eq!(row[8] == "ACCEPT", success);
            assert_eq!(at(row[10], "Head "), head.bind().height);
            let suffix = retained.map_or("ROOT", |r| r[14]);
            assert!(row[10].contains(&format!("{suffix} {kept}")));
            assert!(row[10].contains(retained.map_or("MISS", |r| r[18])));
            w.check_primary(&head, row);
            let retained_count = if success {
                2
            } else {
                usize::from(retained.is_some())
            };
            let burn = PRICE
                * bills[..retained_count]
                    .iter()
                    .map(|b| b.gross())
                    .sum::<u64>();
            assert_eq!(at(row[12], "burn "), burn);
            assert_eq!(
                at(row[12], "refund "),
                reserve(57) * retained_count as u64 - burn
            );
            if self.script.is_none() {
                w.probe(&head, &w.i);
                w.probe(&head, &w.n);
            }
        }
    }

    // Local second intervals have an independent sponsor opening. First create
    // their exact receiver and buyer/script state by executing a real prefix,
    // then bind the independent P position on a separate snapshot.
    fn intervals(&self, r: &Row) {
        let before = if r[3] == "ROOT" {
            self.parent(0)
        } else {
            let prior = self
                .rows
                .iter()
                .find(|p| p[1] == self.profile && p[2] == "1" && p[14] == r[3] && p[6] == "ACCEPT")
                .unwrap();
            let base = self.parent(num(prior[4]) + reserve(57));
            let (prefix, logs) = self
                .world
                .run(&base, &[self.tx(1, 57)], &[self.bill(prior)]);
            self.trace(prior, num(prior[4]), &logs[0]);
            self.check(&prefix, prior[16]);
            prefix
        };
        for m in [57, 58, 99] {
            let tx = self.tx(num(r[2]), m);
            for y in endpoints(r, 4) {
                let parent = fund(&before, self.world.p, y + reserve(m));
                let (head, logs) =
                    self.world
                        .run(&parent, std::slice::from_ref(&tx), &[self.bill(r)]);
                self.trace(r, y, &logs[0]);
                self.check(&head, r[16]);
            }
        }
    }
}

fn suite(topic: &str, rows: Vec<Row>, counts: (usize, usize)) {
    let primary = cases(topic);
    assert_eq!((primary.len(), rows.len()), counts);
    let script = topic == "RSP";
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let profile = row[6].split(',').next().unwrap();
            let w = World::new(&format!("{topic}/{profile}"));
            let pair = Pair::new(&w, &rows, profile, script);
            let x = at(row[6], "P=");
            let cut = row[15].contains("cuts=C");
            assert_eq!(at(row[15], "x="), x);
            pair.history(x, cut, 57, 57, Some(row));
            if script {
                let other = &primary[at(row[13], "RSP-") as usize - 1];
                let other_profile = other[6].split(',').next().unwrap();
                let other_x = at(other[6], "P=");
                assert_eq!(at(row[13], "x="), other_x);
                assert!(row[13].contains(other[8]));
                note(format!("independent sibling {}", other[0]));
                let sibling = World::new(&format!("{topic}/{other_profile}"));
                Pair::new(&sibling, &rows, other_profile, true).history(
                    other_x,
                    other[15].contains("cuts=C"),
                    57,
                    57,
                    Some(other),
                );
            }
        });
    }
    for r in &rows {
        verify(r[0], "BLOCK", || {
            let w = World::new(&format!("{topic}/{}", r[1]));
            Pair::new(&w, &rows, r[1], script).intervals(r);
        });
    }
    finish();
}

#[test]
fn rid_repeated_ticket_orders() {
    suite(
        "RID",
        table(include_str!("../../../semantics/hvm/ticket-reuse.tsv")),
        (83, 108),
    );
}
#[test]
fn rsp_repeated_script_draws() {
    suite(
        "RSP",
        table(include_str!("../../../semantics/hvm/grant-reuse.tsv")),
        (82, 154),
    );
}

fn paired_funding(script:bool,all:bool){
    let (topic,local)=if script{
        ("RSP",table(include_str!("../../../semantics/hvm/grant-reuse.tsv")))
    }else{
        ("RID",table(include_str!("../../../semantics/hvm/ticket-reuse.tsv")))
    };
    for profile in local.iter().map(|r|r[1]).collect::<std::collections::BTreeSet<_>>(){
        if !all&&!matches!(profile,"ONCE"|"FRESH"){continue}
        let w=World::new(&format!("{topic}/{profile}"));
        let pair=Pair::new(&w,&local,profile,script);
        crate::shared::run(topic,profile,&w.chain,&pair.parent(100_000_000),&w.sponsor,&local,
            |i,m|pair.tx(i as u64,m),
            |p,last|pair.check(p,last.map_or(pair.initial(),|r|r[16])),
            |r,y,report|pair.trace(r,y,report),all)
    }
}
#[test]
fn sample_shared_pairs(){paired_funding(false,false);paired_funding(true,false)}
#[test]
#[cfg_attr(debug_assertions,ignore="All shared RSP vertices, credits and cuts run in release")]
fn full_shared_scripts(){paired_funding(true,true)}
#[test]
#[cfg_attr(debug_assertions,ignore="All shared RID vertices, credits and cuts run in release")]
fn full_shared_tickets(){paired_funding(false,true)}
