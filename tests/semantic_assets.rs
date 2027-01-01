//! Authenticated strict Mainnet execution on detached parents. Historical proofs
//! are immutable inputs. Synthetic birth records stand only for prior ownership.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/stability.rs"]
mod stability;
#[path = "semantic/support.rs"]
mod s;
use base::corestate::{CoreStateRead, HacReconciliation, balance_key};
use field::{Address, Amount, Balance, Encode, Uint4};
use hvm::state::{KEY_CONTRACT, KEY_CONTRACT_EDITION, StatusMap, VMStateRead, state_key};
use protocol::{
    guard::RequiredSigners,
    mainnet::state::{MintStateRead, MintTotal},
    transfer::TransferHacTo,
};
use s::*;
use sys::Account;
use vmwire::rt::{ContractAddress, Value};

#[path = "semantic/assets/audit.rs"]
mod audit;
#[path = "semantic/assets/channels.rs"]
mod channels;
#[path = "semantic/assets/diamonds.rs"]
mod diamonds;
#[path = "semantic/assets/histories.rs"]
mod histories;
#[path = "semantic/assets/inscriptions.rs"]
mod inscriptions;
#[path = "semantic/assets/issuance.rs"]
mod issuance;

const HAC: u64 = 100_000_000;
const PRICE: u64 = 500;
const FEE: u64 = 10_000;

fn verify(id: &str, level: &str, run: impl FnOnce()) {
    s::verify(id, level, || {
        if let Some(row) = audit::manifest().get(id) {
            note(format!(
                "frozen rule={} basis={} reach={} decision={} cost={} next={}",
                row[2], row[3], row[4], row[8], row[12], row[13]
            ));
        }
        run();
    })
}
fn serial(id: &str) -> usize {
    id.split_once('-').unwrap().1.parse().unwrap()
}
fn row_test(topic: &str, test: impl Fn(usize, &[&str])) {
    let rows = cases(topic);
    assert_eq!(rows.len(), 32);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(serial(row[0]), i + 1);
        verify(row[0], "BLOCK", || test(i + 1, row));
    }
    finish();
}
fn put_balance(p: &Snap, a: Address, b: Balance) -> Snap {
    set(p, &balance_key(&a), b.encode())
}
fn balance(p: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
fn mint(p: &Snap) -> MintTotal {
    MintStateRead::wrap(&reader(p)).get_mint_total().unwrap()
}
fn counters(p: &Snap) -> base::corestate::BaseTotal {
    CoreStateRead::wrap(&reader(p)).get_base_total().unwrap()
}
fn recon(p: &Snap) -> HacReconciliation {
    HacReconciliation::read(&reader(p)).unwrap()
}
fn init(c: &Chain, h: u64, people: &[(&Account, u64)]) -> Snap {
    people
        .iter()
        .fold(c.parent(h), |p, (a, n)| fund(&p, addr(a), *n))
}
fn req(signers: &[&Account]) -> Act {
    Act::RequiredSigners(
        RequiredSigners::create_by_addrs(signers.iter().map(|a| addr(a)).collect()).unwrap(),
    )
}
fn pay(to: Address, amount: Amount) -> Act {
    Act::TransferHacTo(TransferHacTo::new(to.into(), amount))
}
fn tx(ty: u8, people: &[&Account], fee: Amount, gas: u8, num: u64, acts: Vec<Act>) -> Tx {
    signed(ty, people, &[], fee, gas, NOW - 100 + num, acts)
}
fn stop(error: &str, expected: &str) {
    note(format!("rejected {error}"));
    let lower = error.to_ascii_lowercase();
    assert!(
        expected
            .split('|')
            .filter(|s| !s.is_empty())
            .any(|s| lower.contains(s)),
        "expected failure at {expected}, got {error}"
    );
}
fn decide(c: &Chain, p: &Snap, txs: &[Tx], verdict: &str, reason: &str) -> Snap {
    verdict_with_receipts(c, p, txs, verdict, reason).0
}
use engine::receipts::TxReceipt;
use protocol::{mainnet::receipt::MainnetEvent, receipt::EventData};
fn business_events(receipts: &[TxReceipt]) -> Vec<MainnetEvent> {
    receipts
        .iter()
        .flat_map(|t| t.events.iter())
        .filter_map(|e| {
            MainnetEvent::decode_event(e.kind, &e.data, mainnet::params::address_policy().context())
                .unwrap()
        })
        .collect()
}
fn events(receipts: &[TxReceipt]) -> Vec<EventData> {
    receipts
        .iter()
        .flat_map(|t| t.events.iter())
        .map(|e| EventData::decode(e, mainnet::params::address_policy().context()).unwrap())
        .collect()
}
fn burns(receipts: &[TxReceipt], kind: u16) -> Vec<(Address, base::TransferAsset)> {
    events(receipts)
        .into_iter()
        .filter_map(|e| match e {
            EventData::Burn {
                kind: k,
                owner,
                asset,
            } if k == kind => Some((owner, asset)),
            _ => None,
        })
        .collect()
}
fn verdict_with_receipts(
    c: &Chain,
    p: &Snap,
    txs: &[Tx],
    verdict: &str,
    reason: &str,
) -> (Snap, Vec<TxReceipt>) {
    let mut receipts = vec![];
    let h = p.bind().height + 1;
    let indexed = |s: &Snap, t: &Tx| {
        CoreStateRead::wrap(&reader(s))
            .tx_exist(&t.id())
            .unwrap()
            .map(|v| v.uint())
    };
    let out = match c.execute(p, txs) {
        Ok(product) => {
            audit::base_bill(
                c.miner,
                p,
                &product.snapshot,
                txs,
                product.step.receipts().unwrap(),
            );
            receipts = product.step.receipts().unwrap().transactions[1..].to_vec();
            let out = product.snapshot;
            assert_eq!(verdict, "ACCEPT", "unexpected success at {h}");
            assert_eq!(out.bind().height, h);
            for t in txs {
                assert_eq!(indexed(&out, t), Some(h))
            }
            out
        }
        Err(error) => {
            assert!(
                matches!(verdict, "REJECT" | "ABORT"),
                "expected {verdict} at {h}, got {error}"
            );
            stop(&error, reason);
            p.clone()
        }
    };
    for t in txs {
        assert_eq!(indexed(p, t), None)
    }
    (out, receipts)
}

// Use integers at a common scale, retaining sub-zhu channel interest.
fn units(amt: &Amount, u: u8) -> u128 {
    if amt.is_zero() {
        return 0;
    }
    assert!(amt.is_positive());
    let m = amt.byte().iter().fold(0u128, |a, b| a * 256 + *b as u128);
    if amt.unit() >= u {
        m * 10u128.pow((amt.unit() - u) as u32)
    } else {
        let d = 10u128.pow((u - amt.unit()) as u32);
        assert_eq!(m % d, 0);
        m / d
    }
}
fn at(s: &Snap, a: Address, u: u8) -> u128 {
    units(&balance(s, a).hacash, u)
}
fn check_fees(before: &Snap, out: &Snap, paid: u64, got: u64, business_burn: u64) -> u64 {
    let t = counters(before);
    let b = counters(out);
    assert_eq!(
        b.tx_fee_pay_total_238.uint() - t.tx_fee_pay_total_238.uint(),
        paid as u128 * 100
    );
    assert_eq!(
        b.tx_fee_got_total_238.uint() - t.tx_fee_got_total_238.uint(),
        got as u128 * 100
    );
    assert_eq!(
        b.tx_fee_burn90_238.uint() - t.tx_fee_burn90_238.uint(),
        (paid - got) as u128 * 100
    );
    let gas_burn = b.ast_vm_gas_burn_238.uint() - t.ast_vm_gas_burn_238.uint();
    assert_eq!(gas_burn % 100, 0);
    let checked = units(&recon(out).protocol_burn, 238) - units(&recon(before).protocol_burn, 238);
    assert_eq!(
        checked,
        (business_burn + paid - got) as u128 * 100 + gas_burn
    );
    note(format!(
        "paid={paid} got={got} burn={business_burn} gas_burn_238={gas_burn}"
    ));
    u64::try_from(gas_burn / 100).unwrap()
}

fn contract(a: &Account, index: u32) -> ContractAddress {
    ContractAddress::calculate(
        &addr(a),
        &Uint4::from(index),
        &mainnet::params::address_policy(),
    )
    .unwrap()
}
fn install(p: &Snap, a: ContractAddress, src: &str) -> Snap {
    let (code, ..) =
        vm::fitshc::compiler::compile_with_names(src, &[], &mainnet::params::address_policy())
            .unwrap_or_else(|e| panic!("{e:?} in {src}"));
    let sto = code.into_sto();
    let p = set(p, &state_key(KEY_CONTRACT, &a), sto.encode());
    set(
        &p,
        &state_key(KEY_CONTRACT_EDITION, &a),
        sto.calc_edition().encode(),
    )
}
fn main_src(src: &str) -> Act {
    let ir = vm::lang::lang_to_ircode(src, &mainnet::params::address_policy())
        .unwrap_or_else(|e| panic!("{e:?} in {src}"));
    maincall(vm::ir::convert_ir_to_bytecode(&ir).unwrap())
}
fn status(s: &Snap, a: ContractAddress, expect: &[(&str, Value)]) {
    let mut map = StatusMap::default();
    for (k, v) in expect {
        map.set_or_remove(k.as_bytes().to_vec(), v.clone()).unwrap()
    }
    let actual = VMStateRead::wrap(&reader(s)).ctrtstatus(&a).unwrap();
    assert_eq!(actual.is_none(), map.is_empty());
    assert_eq!(
        actual
            .map(|s| s.to_status_map().unwrap())
            .unwrap_or_default(),
        map
    );
}
fn probe(c: &Chain, out: &Snap, src: &str) {
    let verifier = account("assets independent probe");
    let detached = fund(out, addr(&verifier), 100 * HAC);
    let test = tx(
        3,
        &[&verifier],
        zhu(FEE),
        99,
        95,
        vec![main_src(&format!("{src}\nreturn nil"))],
    );
    let tip = decide(c, &detached, &[test], "ACCEPT", "");
    assert_eq!(tip.bind().height, out.bind().height + 1);
}

fn literal(bytes: &[u8]) -> String {
    let content = bytes
        .iter()
        .map(|b| format!("\\x{b:02x}"))
        .collect::<String>();
    format!("\"{content}\"")
}
fn fit_addr(a: Address) -> String {
    format!("({} as address)", literal(a.as_ref()))
}

#[path = "semantic/assets/books.rs"]
mod books;

#[path = "semantic/assets/rent.rs"]
mod rent;

#[path = "semantic/assets/store.rs"]
mod store;

#[path = "semantic/assets/pricing.rs"]
mod pricing;

#[path = "semantic/assets/filing.rs"]
mod filing;

#[path = "semantic/assets/vintage.rs"]
mod vintage;

#[path = "semantic/assets/mixed.rs"]
mod mixed;
