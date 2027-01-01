//! An accepted prefix is executed on a sibling, never installed in the
//! parent of the full five-transaction candidate. Thus B's liquid amount at
//! each attempted position can be observed even if a later transaction fails.
use crate::{common::*, s::*, validation::*};
use field::{Address, Amount as A, ChannelId};
use protocol::mainnet::state::MintStateRead;
use std::collections::{HashMap, HashSet};
const HEIGHT: u64 = 810_001;
const FEE: u64 = 1_000_000;
fn key() -> ChannelId {
    ChannelId::from([64; 16])
}
struct Permutations {
    b: Book,
    g: Gate,
    p: Snap,
    opening: u64,
    e: Address,
    f: Address,
    items: HashMap<char, Tx>,
    prefixes: HashMap<String, Snap>,
}
impl Permutations {
    fn new(opening: u64) -> Self {
        let b = Book::new();
        let g = Gate::new(b.mm, HEIGHT, V - 301, V - 1, V);
        let e = addr(&account("order E"));
        let f = addr(&account("order F"));
        let mut p = g.bind(&b.parent(HEIGHT));
        for (who, v) in [(b.bb, opening), (b.cc, 1), (b.aa, 20), (b.mm, 10)] {
            p = fund(&p, who, v * ONE)
        }
        let payers = [&b.a, &b.b, &b.c];
        let tx = |n, actions| signed(2, &payers[..n], &[], zhu(FEE), 0, V - 2, actions);
        let items = HashMap::from([
            ('I', tx(1, vec![pay(b.bb, A::mei(3))])),
            ('O', tx(3, vec![channel_open(key(), b.bb, 3, b.cc, 1)])),
            ('X', tx(3, vec![channel_close(key())])),
            ('D', tx(2, vec![move_hac(b.bb, e, A::mei(1))])),
            ('G', tx(1, vec![floor(b.bb, A::mei(3), 0), pay(f, zhu(1))])),
        ]);
        assert_eq!(
            items.values().map(|t| t.id()).collect::<HashSet<_>>().len(),
            5
        );
        Self {
            b,
            g,
            p,
            opening,
            e,
            f,
            items,
            prefixes: HashMap::new(),
        }
    }
    fn list(&self, code: &str) -> Vec<Tx> {
        code.chars().map(|c| self.items[&c].clone()).collect()
    }
    fn attempt(&self, code: &str) -> Result<Snap, String> {
        let block = self.g.build(self.b.mm, &self.list(code));
        self.g
            .admit(&self.b.chain, &self.p, &block)
            .map(|o| o.snapshot)
    }
    fn prefix(&mut self, code: &str) -> Snap {
        if code.is_empty() {
            return self.p.clone();
        }
        if let Some(s) = self.prefixes.get(code) {
            return s.clone();
        }
        let out = self.attempt(code).expect("the earlier prefix must succeed");
        self.prefixes.insert(code.to_owned(), out.clone());
        out
    }
    fn closed(&self, s: &Snap) {
        let view = reader(s);
        let state = MintStateRead::wrap(&view);
        let k = state.channel(&key()).unwrap().unwrap();
        assert_eq!(k.reuse_version.uint(), 1);
        assert_eq!(k.open_height.uint(), HEIGHT);
        assert_eq!(k.close_height.uint(), HEIGHT);
        assert_eq!(k.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
        assert_eq!(
            (k.left_bill.address, k.right_bill.address),
            (self.b.bb, self.b.cc)
        );
        let dist = k.if_distribution.value();
        assert_eq!(dist.left_bill.hacash, A::mei(3));
        assert_eq!(dist.right_bill.hacash, A::mei(1));
        let totals = state.get_mint_total().unwrap();
        assert_eq!(totals.channel_deposit_238.uint(), 0);
        assert_eq!(totals.channel_interest_238.uint(), 0);
        assert_eq!(totals.opening_channel.uint(), 0);
        assert_eq!(
            (
                totals.channel_open_total.uint(),
                totals.channel_close_total.uint()
            ),
            (1, 1)
        );
    }
    fn case(&mut self, r: &[&str]) {
        let order = r[2];
        let result = self.attempt(order);
        focal_block();
        let mut seen = vec![];
        let mut failed = "-".to_owned();
        for (j, c) in order.char_indices() {
            let code = &order[..j];
            let before = self.prefix(code);
            let amount = zbal(&before, self.b.bb);
            assert_eq!(amount % ONE, 0);
            let expected = self.opening as i64 + 3 * i64::from(code.contains('I'))
                - i64::from(code.contains('D'))
                - 3 * i64::from(code.contains('O') && !code.contains('X'));
            assert_eq!(amount / ONE, expected as u64);
            seen.push(format!("{c}({expected})"));
            let channel = MintStateRead::wrap(&reader(&before))
                .channel(&key())
                .unwrap();
            let allowed = match c {
                'O' | 'G' => amount >= 3 * ONE,
                'X' => channel.is_some_and(|k| k.status == field::CHANNEL_STATUS_OPENING),
                'D' => amount >= ONE,
                'I' => true,
                _ => unreachable!(),
            };
            if !allowed {
                failed = c.to_string();
                break;
            }
        }
        let trace = seen.join("→");
        note(format!(
            "attempted in order {trace}, first shortfall {failed}"
        ));
        assert_eq!(trace, r[3]);
        assert_eq!(failed, r[4]);
        let b = &self.b;
        if r[6] == "REJECT" {
            let reason = match failed.as_str() {
                "G" => "lower than floor",
                "X" => "channel not found",
                "O" | "D" => "insufficient",
                _ => unreachable!(),
            };
            failure(result, reason);
            // The shortest refusing prefix supplies an independent failure
            // position even where O and D give the same balance diagnostic.
            failure(self.attempt(&order[..seen.len()]), reason);
            for tx in self.items.values() {
                assert_eq!(index(&self.p, tx), None)
            }
            assert_eq!(zbal(&self.p, b.mm), 10 * ONE);
            assert!(
                MintStateRead::wrap(&reader(&self.p))
                    .channel(&key())
                    .unwrap()
                    .is_none()
            );
            let retry = self.attempt("IGOXD").unwrap();
            self.closed(&retry);
            return;
        }
        let s = result.unwrap();
        self.closed(&s);
        let want = [
            (b.aa, 16 * ONE + 94_999_999),
            (b.bb, (self.opening + 2) * ONE),
            (b.cc, ONE),
            (self.e, ONE),
            (self.f, 1),
        ];
        for (a, z) in want {
            assert_eq!(zbal(&s, a), z)
        }
        assert_eq!(zbal(&s, b.mm), 18 * ONE + 5 * FEE);
        let t = totals(&s);
        assert_eq!(t.tx_fee_pay_total_238.uint(), 500_000_000);
        assert_eq!(t.tx_fee_got_total_238.uint(), 500_000_000);
        assert_eq!(recon(&s), recon(&self.p));
        b.exact(&s, &want);
        let mut reopen = vec![];
        if self.opening == 0 {
            // B has two HAC. Use a two-HAC lock to check ordered reuse.
            reopen.push(signed(
                2,
                &[&b.a, &b.b, &b.c],
                &[],
                zhu(FEE),
                0,
                V - 1,
                vec![channel_open(key(), b.bb, 2, b.cc, 1)],
            ));
        } else {
            reopen.push(signed(
                2,
                &[&b.a, &b.b, &b.c],
                &[],
                zhu(FEE),
                0,
                V - 1,
                vec![channel_open(key(), b.bb, 3, b.cc, 1)],
            ));
        }
        let reopened = b.chain.block(&s, &reopen).unwrap();
        let k = MintStateRead::wrap(&reader(&reopened))
            .channel(&key())
            .unwrap()
            .unwrap();
        assert_eq!(k.reuse_version.uint(), 2);
        assert_eq!(k.status, field::CHANNEL_STATUS_OPENING);
    }
}
#[test]
fn five_transaction_orders() {
    let rows = include_str!("../../../semantics/catalog/order.tsv")
        .lines()
        .skip(1)
        .map(|r| r.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 480);
    for initial in [0, 1, 3, 4] {
        let mut fixture = Permutations::new(initial);
        let mut permutations = HashSet::new();
        for r in rows
            .iter()
            .filter(|r| r[1].parse::<u64>().unwrap() == initial)
        {
            assert!(permutations.insert(r[2]));
            verify(r[0], "BLOCK", || fixture.case(r));
        }
        assert_eq!(permutations.len(), 120);
    }
    finish()
}
