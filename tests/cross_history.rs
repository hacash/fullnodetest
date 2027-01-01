//! Strict, signed MODEL histories from semantics/review/CROSS.md.
//! All economic transactions are Type 2. Separate VM readers are Type 3.
#[path = "semantic/cross_history/inscriptions.rs"]
mod inscriptions;
#[path = "semantic/cross_history/issuance.rs"]
mod issuance;
#[path = "semantic/observer.rs"]
mod observer;
#[path = "semantic/support.rs"]
mod s;

use base::corestate::{CoreStateRead, HacReconciliation};
use base::types::TxProtocol;
use field::{Address, Amount, Balance, BytesW1, Encode, Uint1, Uint8, Uint12};
use protocol::mainnet::state::{MintStateRead, MintTotal};
use protocol::receipt::EventData;
use s::*;
use sys::Account;

const HAC: u64 = 100_000_000;
const UNIT: u128 = 10_000_000_000;

fn tx(signers: &[&Account], n: u64, actions: Vec<Act>) -> Tx {
    signed(2, signers, &[], Amount::mei(1), 0, NOW - 2000 + n, actions)
}

fn balance(p: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
fn totals(p: &Snap) -> MintTotal {
    MintStateRead::wrap(&reader(p)).get_mint_total().unwrap()
}
fn burned(p: &Snap) -> u64 {
    HacReconciliation::read(&reader(p))
        .unwrap()
        .protocol_burn
        .to_zhu_u64_exact()
        .unwrap()
}

struct Fixture {
    a: Account,
    b: Account,
    c: Account,
    m: Account,
    chain: Chain,
}
impl Fixture {
    fn new() -> Self {
        let [a, b, c, m] = ["cross A", "cross B", "cross C", "cross M"].map(account);
        let chain = Chain::new(addr(&m));
        Self { a, b, c, m, chain }
    }
    fn roles(&self) -> [Address; 4] {
        [&self.a, &self.b, &self.c, &self.m].map(addr)
    }
    fn opening(&self, height: u64, a: u64, b: u64) -> Snap {
        let [aa, bb, _, mm] = self.roles();
        let p = fund(&self.chain.parent(height), aa, a);
        let p = fund(&p, bb, b);
        fund(&p, mm, 10 * HAC)
    }
    fn cash(&self, p: &Snap, want: [u64; 4]) {
        assert_eq!(self.roles().map(|a| zbal(p, a)), want);
    }
    fn records(
        &self,
        p: &Snap,
        txs: &[Tx],
        reason: Option<&str>,
        miner: Address,
        got: &[u64],
        burn: u64,
    ) -> Snap {
        let alt;
        let chain = if miner == self.chain.miner {
            &self.chain
        } else {
            alt = Chain::new(miner);
            &alt
        };
        let (wrapped, tape) = observer::observe(p.clone());
        let candidate = chain.candidate(&wrapped, txs);
        let result = chain.run(&wrapped, &candidate);
        note(format!(
            "OVERLAY {}",
            serde_json::json!({
                "hash":hex::encode(candidate.hash().as_ref()),"events":tape.take()
            })
        ));
        for t in txs {
            assert!(
                CoreStateRead::wrap(&reader(p))
                    .tx_exist(&t.id())
                    .unwrap()
                    .is_none()
            );
        }
        if let Some(text) = reason {
            let error = result.err().expect("unexpected acceptance");
            assert!(
                error.to_lowercase().contains(text),
                "expected {text}, got {error}"
            );
            return p.clone();
        }
        let product = result.unwrap();
        let out = product.snapshot;
        assert_eq!(out.bind().height, p.bind().height + 1);
        if got.is_empty() {
            // Independent VM probe paid by M, on its own branch.
            assert_eq!(txs.len(), 1);
            return out;
        }
        let receipt = product.step.receipts().unwrap();
        assert_eq!(txs.len(), got.len());
        let mut business = 0;
        for ((t, r), &share) in txs.iter().zip(&receipt.transactions[1..]).zip(got) {
            assert_eq!((r.gas_used, r.gas_charged), (0, 0));
            let mut fees = 0;
            for e in r.events.iter() {
                match EventData::decode(e, mainnet::params::address_policy().context()).unwrap() {
                    EventData::Fee {
                        payer,
                        paid,
                        received,
                    } => {
                        assert_eq!(payer, t.tx().main());
                        assert_eq!(paid, Amount::mei(1));
                        assert_eq!(received.to_zhu_u64_exact().unwrap(), share);
                        fees += 1;
                    }
                    EventData::Burn {
                        kind: 16 | 33 | 36,
                        asset: base::TransferAsset::Hac(v),
                        owner,
                    } => {
                        assert_eq!(owner, t.tx().main());
                        business += v.to_zhu_u64_exact().unwrap();
                    }
                    _ => (),
                }
            }
            assert_eq!(fees, 1);
        }
        assert_eq!(business, burn);
        let sum = got.iter().sum::<u64>();
        let paid = txs.len() as u64 * HAC;
        assert_eq!(
            zbal(&out, miner),
            zbal(p, miner) + reward(out.bind().height) * HAC + sum
        );
        let base = |p: &Snap| CoreStateRead::wrap(&reader(p)).get_base_total().unwrap();
        let (a, b) = (base(p), base(&out));
        assert_eq!(
            b.tx_fee_pay_total_238.uint() - a.tx_fee_pay_total_238.uint(),
            100 * paid as u128
        );
        assert_eq!(
            b.tx_fee_got_total_238.uint() - a.tx_fee_got_total_238.uint(),
            100 * sum as u128
        );
        assert_eq!(
            b.tx_fee_burn90_238.uint() - a.tx_fee_burn90_238.uint(),
            100 * (paid - sum) as u128
        );
        assert_eq!(b.ast_vm_gas_burn_238, a.ast_vm_gas_burn_238);
        assert_eq!(burned(&out) - burned(p), paid - sum + burn);
        out
    }
    fn accept(&self, p: &Snap, txs: &[Tx], got: &[u64], burn: u64) -> Snap {
        self.records(p, txs, None, self.chain.miner, got, burn)
    }
    fn reject(&self, p: &Snap, txs: &[Tx], reason: &str) {
        let same = self.records(p, txs, Some(reason), self.chain.miner, &[], 0);
        assert_eq!(same.id(), p.id());
    }
    fn read(&self, p: &Snap, source: &str) {
        let source = format!("{source}\nreturn nil");
        let ir = vm::lang::lang_to_ircode(&source, &mainnet::params::address_policy())
            .unwrap_or_else(|e| panic!("{e:?} in {source}"));
        let body = vm::ir::convert_ir_to_bytecode(&ir).unwrap();
        let t = signed(
            3,
            &[&self.m],
            &[],
            zhu(10_000),
            99,
            NOW - 1,
            vec![maincall(body)],
        );
        self.records(p, &[t], None, addr(&account("cross reader miner")), &[], 0);
    }
}
