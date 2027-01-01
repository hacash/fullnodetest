//! Check both beneficiary views with a fresh signed YZ assertion and two
//! independent controls. Exactly one expected tag is changed in each control.
use super::*;

impl Roles {
    fn assert_views(&self, w: &World, r: &Row) {
        let (start, _) = self.setup(w, r[2], r[5]);
        let extras = match r[1] {
            "joint" | "veto" => vec![&self.o, &self.n, &self.x, &self.y],
            "short" => vec![&self.o, &self.n, &self.x],
            "noO" => vec![&self.n, &self.x, &self.y, &self.z],
            "noN" => vec![&self.o, &self.x, &self.y, &self.z],
            _ => unreachable!(),
        };
        let mut rotate = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1];
        if r[1] == "veto" {
            rotate.extend(bc![POP, PTRUE]);
        }
        rotate.push(RET as u8);
        let amount = num(&r[3][1..]);
        let asked = if r[3].starts_with('O') { 1 } else { 2 };
        let who = addr(if asked == 1 { &self.o } else { &self.n });
        let txs = [
            extra_tx(
                w,
                w.v,
                &extras,
                0,
                vec![one(vec![maincall(rotate), pay(w.o, 1)])],
            ),
            w.tx(99, 1, None, vec![pay(w.v, 2 * HAC)]),
            self.claim(w, who, amount, r[4] == "YZ", 2),
        ];
        let mut head = start;
        let mut first = 0;
        for end in 0..3 {
            if end < 2 && r[6].as_bytes()[end] == b'0' {
                continue;
            }
            match w.chain.block(&head, &txs[first..=end]) {
                Ok(next) => {
                    assert!(end < 2 || r[27] == "ACCEPT");
                    head = next;
                }
                Err(e) => {
                    assert_eq!((end, r[27]), (2, "REJECT"));
                    assert!(e.contains(".Deferred return error code 1"));
                }
            }
            first = end + 1;
        }
        assert_eq!(head.bind().height, H - 1 + num(r[29]));
        let tag = |name: &str| match name {
            "unbooked" => 0,
            "O" => 1,
            "N" => 2,
            "closed" => 3,
            _ => unreachable!(),
        };
        let values = [tag(r[44]), tag(r[45])];
        for wrong in [None, Some(0), Some(1)] {
            let mut expected = values;
            if let Some(i) = wrong {
                expected[i] = (expected[i] + 1) % 4;
            }
            let mut code = bc![PTRUE];
            for (j, v) in expected.into_iter().enumerate() {
                code.extend(bc![PNIL, CALLEXTVIEW, 1, 0, 0, 0, j + 2, PU8, v, EQ, AND]);
            }
            code.extend(bc![NOT, RET]);
            let q = extra_tx(w, w.v, &[&self.y, &self.z], 12, vec![maincall(code)]);
            let stop = if wrong.is_some() { "M.true" } else { "-" };
            let (after, reports) = w.run(&head, &[q], &[Bill::subtotal(stop, 0)]);
            assert_eq!(
                head.get(&w.status_key()).unwrap(),
                after.get(&w.status_key()).unwrap()
            );
            let observed = sites(&reports[0], CALLEXTVIEW as u8)
                .map(|(_, s)| reply(s).unwrap().clone())
                .collect::<Vec<_>>();
            assert_eq!(observed, values.map(Value::U8));
        }
    }
}

#[test]
fn signed_origin_mnd_views() {
    let w = World::new("mandate");
    let roles = Roles::new();
    let schedules = table(include_str!("../../../semantics/hvm/mandates.tsv"));
    for c in cases("MND") {
        verify(&format!("ORIGIN.NEXT.{}", c[0]), "BLOCK", || {
            let r = schedules.iter().find(|t| c[15].starts_with(t[0])).unwrap();
            assert!(c[13].starts_with(&format!("Fresh YZ views x→{}, y→{}.", r[44], r[45])));
            roles.assert_views(&w, r);
        });
    }
    finish();
}
