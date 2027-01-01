//! Strict duplicate-number diagnostics. One archived proof is available.
//! A second signed declaration alone is expected to fail proof validation.
//! This isolates the reachable ordering of DIA-019 without assuming a second proof.
#[path = "semantic/support.rs"]
mod s;
use base::corestate::{
    CoreStateRead, HacReconciliation, base_total_key, diamond_key, diamond_name_key,
    diamond_owned_key, diamond_smelt_key, latest_diamond_key,
};
use engine::state::*;
use field::{Amount, BlockHeight, Decode, DiamondName, DiamondSmelt, Encode, Uint12};
use protocol::mainnet::{
    hacd::HacdMint,
    state::{MintStateRead, MintTotal},
};
use s::*;
use std::sync::{Arc, Mutex};

const HAC: u64 = 100_000_000;
const D: u128 = 720_000 * 10_000_000_000;

#[derive(Clone)]
struct Access {
    op: &'static str,
    key: Vec<u8>,
    value: Option<Vec<u8>>,
}
type Log = Arc<Mutex<Vec<Access>>>;
struct Parent(Snap, Log);
struct Overlay(Box<dyn StateOverlay>, Log);

impl StateRead for Parent {
    fn get(&self, key: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        self.0.get(key)
    }
}
impl StateSnapshot for Parent {
    fn fork(&self) -> Box<dyn StateOverlay> {
        Box::new(Overlay(self.0.fork(), self.1.clone()))
    }
    fn parent(&self) -> Option<Snap> {
        self.0.parent()
    }
    fn delta(&self) -> Option<&Arc<FrozenDelta>> {
        self.0.delta()
    }
    fn depth(&self) -> u64 {
        self.0.depth()
    }
    fn bind(&self) -> ParentBind {
        self.0.bind()
    }
    fn id(&self) -> SnapshotId {
        self.0.id()
    }
    fn checkpoint_record(&self) -> Checkpoint {
        self.0.checkpoint_record()
    }
}
impl Overlay {
    fn record(&self, op: &'static str, key: &[u8], value: Option<Vec<u8>>) {
        self.1.lock().unwrap().push(Access {
            op,
            key: key.to_vec(),
            value,
        });
    }
}
impl StateRead for Overlay {
    fn get(&self, key: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        let value = self.0.get(key)?;
        self.record("get", key, value.clone());
        Ok(value)
    }
}
impl StateOverlay for Overlay {
    fn set(&mut self, key: &[u8], value: Vec<u8>) {
        self.record("set", key, Some(value.clone()));
        self.0.set(key, value)
    }
    fn del(&mut self, key: &[u8]) {
        self.record("del", key, None);
        self.0.del(key)
    }
    fn checkpoint(&mut self) -> u64 {
        self.0.checkpoint()
    }
    fn commit_to(&mut self, t: u64) -> sys::Rerr {
        self.0.commit_to(t)
    }
    fn rollback_to(&mut self, t: u64) -> sys::Rerr {
        self.0.rollback_to(t)
    }
    fn freeze(self: Box<Self>) -> sys::Ret<(Snap, Arc<FrozenDelta>)> {
        self.0.freeze()
    }
    fn stamp_producing_bind(&mut self, b: ParentBind) {
        self.0.stamp_producing_bind(b)
    }
}

fn opening(chain: &Chain) -> (Snap, HacdMint, DiamondSmelt) {
    let values = include_str!("semantic/assets/proofs.tsv")
        .lines()
        .find(|s| s.starts_with("110001\t"))
        .unwrap()
        .split('\t')
        .collect::<Vec<_>>();
    let policy = mainnet::params::address_policy();
    let raw = hex::decode(values[3]).unwrap();
    let (proof, n) = HacdMint::decode(&raw, policy.context()).unwrap();
    assert_eq!((n, proof.encode()), (104, raw));
    let raw = hex::decode(values[4]).unwrap();
    let (mut prev, n) = DiamondSmelt::decode(&raw, policy.context()).unwrap();
    assert_eq!(n, raw.len());
    assert_eq!(prev.encode(), raw);
    assert_eq!(proof.d.prev_hash, prev.born_hash);
    assert_eq!(prev.number.uint(), 110000);
    assert_eq!(proof.d.number.uint(), 110001);
    assert_eq!(proof.d.diamond, DiamondName::from(*b"VMTSYV"));
    prev.born_height = BlockHeight::from(899995);
    let mut p = chain.parent(900000);
    for actor in ["diamond P", "diamond B"] {
        p = fund(&p, addr(&account(actor)), 100 * HAC);
    }
    let mut counters = CoreStateRead::wrap(&reader(&p)).get_base_total().unwrap();
    counters.tx_fee_burn90_238 = Uint12::from(D);
    counters.tx_fee_got_total_238 = Uint12::from(D / 9);
    counters.tx_fee_pay_total_238 = Uint12::from(D + D / 9);
    let mut recon = HacReconciliation::read(&reader(&p)).unwrap();
    recon.protocol_burn = Amount::coin_u128(D, 238);
    let totals = MintTotal {
        minted_diamond: prev.number,
        hacd_bid_burn_238: Uint12::from(D),
        ..Default::default()
    };
    let mut f = p.fork();
    f.set(&base_total_key(), counters.encode());
    f.set(HacReconciliation::KEY, recon.encode());
    f.set(MintStateRead::TOTAL_KEY, totals.encode());
    f.set(
        MintStateRead::HACD_BID_BURN_KEY,
        totals.hacd_bid_burn_238.encode(),
    );
    f.set(&diamond_name_key(prev.number), prev.diamond.encode());
    f.set(&diamond_smelt_key(&prev.diamond), prev.encode());
    f.set(&latest_diamond_key(), prev.encode());
    (f.freeze().unwrap().0, proof, prev)
}

fn duplicate() {
    let [payer, bidder, c, r] = ["diamond P", "diamond B", "diamond C", "diamond R"].map(account);
    let chain = Chain::new(addr(&r));
    let (p, proof, prev) = opening(&chain);
    let mut other = proof.clone();
    let alphabet = b"WTYUIAHXVMEKBSZN";
    other.d.diamond =
        DiamondName::from(std::array::from_fn(|i| alphabet[(110002 >> (4 * i)) & 15]));
    other.d.address = addr(&c);
    let (y, z) = (other.d.diamond, proof.d.diamond);
    assert_ne!(y, z);
    assert_ne!(other.d.address, proof.d.address);
    let issue = |a: &sys::Account, bid: u64, act: &HacdMint| {
        signed(
            2,
            &[a],
            &[],
            Amount::mei(bid),
            0,
            NOW - 100,
            vec![Act::HacdMint(act.clone())],
        )
    };
    let one = issue(&payer, 10, &proof);
    let two = issue(&bidder, 11, &other);
    let second_valid = issue(&bidder, 11, &proof);
    assert_ne!(one.id(), two.id());
    let history = [one.clone(), two.clone()];
    let log = Log::default();
    let observed: Snap = Arc::new(Parent(p.clone(), log.clone()));
    let block = chain.candidate(&observed, &history);
    let id = block.hash();
    let error = chain
        .run(&observed, &block)
        .err()
        .expect("duplicate must reject");
    assert_eq!(error, "diamond number expected 110002 but got 110001");
    let recorded = log.lock().unwrap().clone();
    for step in &recorded {
        note(format!(
            "{} {} {}",
            step.op,
            hex::encode(&step.key),
            step.value.as_ref().map(hex::encode).unwrap_or_default()
        ));
    }
    let latest = recorded
        .iter()
        .enumerate()
        .filter(|(_, v)| v.key == latest_diamond_key())
        .collect::<Vec<_>>();
    let writes = latest
        .iter()
        .filter(|(_, v)| v.op == "set")
        .collect::<Vec<_>>();
    assert_eq!(writes.len(), 1);
    let (index, write) = *writes[0];
    assert!(
        latest
            .iter()
            .any(|(i, v)| *i < index && v.op == "get" && v.value == Some(prev.encode()))
    );
    let raw = write.value.as_ref().unwrap();
    let (staged, n) =
        DiamondSmelt::decode(raw, mainnet::params::address_policy().context()).unwrap();
    assert_eq!(n, raw.len());
    assert_eq!(staged.encode(), *raw);
    assert_eq!(staged.number.uint(), 110001);
    assert_eq!(staged.diamond, z);
    assert_eq!(staged.born_height.uint(), 900000);
    assert_eq!(staged.born_hash, id);
    assert_eq!(staged.miner_address, proof.d.address);
    assert_eq!(staged.prev_hash, prev.born_hash);
    assert_eq!(staged.average_bid_burn.uint(), 10);
    assert_eq!(staged.bid_fee, Amount::mei(10));
    let second_read = latest
        .iter()
        .filter(|(i, v)| *i > index && v.op == "get" && v.value == write.value)
        .map(|(i, _)| *i)
        .next_back()
        .unwrap();
    let placed = |k: &[u8]| {
        recorded[..second_read]
            .iter()
            .rposition(|e| e.key == k && e.op == "set")
            .unwrap()
    };
    let value = |k: &[u8]| recorded[placed(k)].value.as_ref().unwrap();
    let marker = |t: &Tx| [&[0x0a][..], t.id().as_ref()].concat();
    let first_mark = marker(&one);
    let second_mark = marker(&two);
    for k in [&first_mark, &second_mark] {
        assert_eq!(value(k), &BlockHeight::from(900000).encode());
    }
    assert!(placed(&first_mark) < index && index < placed(&second_mark));
    assert!(placed(&second_mark) < second_read);
    let staged_balance = |a| {
        let wire = value(&base::corestate::balance_key(&a));
        let (b, len) = field::Balance::decode(wire, ()).unwrap();
        assert_eq!(len, wire.len());
        b
    };
    assert_eq!(
        staged_balance(addr(&payer))
            .hacash
            .to_zhu_u64_exact()
            .unwrap(),
        90 * HAC
    );
    assert_eq!(staged_balance(proof.d.address).diamond.uint(), 1);
    assert!(
        recorded
            .iter()
            .all(|v| v.key != base::corestate::balance_key(&addr(&bidder)) || v.op == "get")
    );
    let burned = D + 90_000_000_000;
    let mut total = MintStateRead::wrap(&reader(&p)).get_mint_total().unwrap();
    total.minted_diamond = staged.number;
    total.hacd_bid_burn_238 = Uint12::from(burned);
    assert_eq!(value(MintStateRead::TOTAL_KEY), &total.encode());
    assert_eq!(value(&diamond_smelt_key(&z)), raw);
    assert_eq!(value(&diamond_name_key(staged.number)), &z.encode());
    assert_eq!(
        value(MintStateRead::HACD_BID_BURN_KEY),
        &Uint12::from(D + 90_000_000_000).encode()
    );
    let rights = value(&diamond_key(&z));
    assert_eq!(rights[0], 1);
    assert_eq!(&rights[1..22], proof.d.address.as_ref());
    assert!(value(&diamond_owned_key(&proof.d.address)).ends_with(z.as_ref()));
    assert!(
        recorded
            .iter()
            .all(|v| v.key != diamond_key(&y) || v.op == "get")
    );
    let mint = reader(&p);
    let state = MintStateRead::wrap(&mint);
    assert_eq!(state.latest_diamond().unwrap(), Some(prev));
    assert_eq!(state.get_hacd_bid_burn_238().unwrap().uint(), D);
    assert_eq!(state.get_mint_total().unwrap().hacd_bid_burn_238.uint(), D);
    assert!(state.diamond_name(staged.number).unwrap().is_none());
    assert!(state.diamond_owned(&proof.d.address).unwrap().is_none());
    assert_eq!(zbal(&p, addr(&payer)), 100 * HAC);
    assert_eq!(zbal(&p, addr(&bidder)), 100 * HAC);
    for name in [y, z] {
        assert!(state.diamond(&name).unwrap().is_none());
        assert!(state.diamond_smelt(&name).unwrap().is_none());
    }
    for t in [one.clone(), two.clone()] {
        assert!(
            CoreStateRead::wrap(&mint)
                .tx_exist(&t.id())
                .unwrap()
                .is_none()
        );
    }
    note(format!(
        "latest_write={index} repeated_read={second_read} first_marker={} second_marker={} first_issuer={} alternate={} rejected={error}",
        placed(&first_mark),
        placed(&second_mark),
        proof.d.address.to_readable(),
        other.d.address.to_readable()
    ));
    let invalid = chain
        .execute(&p, &[two])
        .err()
        .expect("mutated declaration cannot mint alone");
    note(format!("alternate-alone={invalid}"));
    assert_eq!(invalid, "diamond difficulty does not match");
    for (valid, bid, owner) in [(one, 10, &payer), (second_valid, 11, &bidder)] {
        let tag = valid.id();
        let out = chain.execute(&p, &[valid]).unwrap();
        let view = reader(&out.snapshot);
        let child = MintStateRead::wrap(&view);
        assert_eq!(child.diamond(&z).unwrap().unwrap().address, proof.d.address);
        let item = child.latest_diamond().unwrap().unwrap();
        assert_eq!(item.diamond, z);
        assert_eq!(item.bid_fee, Amount::mei(bid));
        assert_eq!(item.born_hash, out.snapshot.bind().block_hash);
        assert_eq!(
            child.get_hacd_bid_burn_238().unwrap().uint(),
            D + bid as u128 * 9_000_000_000
        );
        assert_eq!(zbal(&out.snapshot, addr(owner)), (100 - bid) * HAC);
        assert_eq!(
            CoreStateRead::wrap(&view)
                .tx_exist(&tag)
                .unwrap()
                .unwrap()
                .uint(),
            900000
        );
    }
    note(
        "The alternative declaration fails on its own. Both accepted controls use the one archived proof. No second valid proof was supplied.",
    );
}

#[test]
fn signed_mint_order() {
    verify("MINT.DIA-019.order", "BLOCK", duplicate);
    finish();
}
