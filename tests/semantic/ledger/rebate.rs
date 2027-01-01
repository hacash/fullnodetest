//! Explicit meter-input action in a derived engine. No Mainnet selector
//! handles this action, as checked against every ordinary candidate's bytes.
use crate::{common::*, meter, s::*};
use base::{
    ActOut, ActScope, ActionConf, ActionDispatch, ActionWire, CoreStateRead,
    types::{BlockBuilder, BlockHeader, BlockRef, Transaction, TxBuilder, TxRef},
};
use engine::{
    BlockHasher, Engine,
    memstore::MemStorage,
    receipts::{DEFAULT_FEATURES, ExecuteProduct, FEE, Features, GAS_FEE, REWARD, ReceiptConfig},
};
use field::{Address, Amount, Decode, Encode, Hash};
use hvm::state::{VMStateRead, ValueSto};
use mainnet::{CoinbaseTx, DerivedEngine, X16rs};
use protocol::receipt::{BURN_GAS_FEE_KIND, EventData};
use serde_json::json;
use sys::Ret;
use vmwire::rt::{Bytecode::*, Value, ValueKey};

const AT: u64 = 810000;
const MODEL_ID: u32 = 61002;
const F: u64 = 1_000_000; // u238

const STARTING: u64 = 10 * ONE; // zhu

// The action supplies only the abstract operations. The generic block
// engine performs authentication, escrow, final billing and publication.
#[derive(Clone, Debug)]
struct Probe(u8);
impl Encode for Probe {
    fn size(&self) -> usize {
        3
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend(Self::KIND.to_be_bytes());
        out.push(self.0);
    }
}
impl<C: Copy> Decode<C> for Probe {
    fn validate(&self, _: C) -> Ret<()> {
        if !matches!(self.0, 0 | 47 | 48) {
            return Err(sys::err("unknown rebate input"));
        }
        Ok(())
    }
    fn decode(bytes: &[u8], ctx: C) -> Ret<(Self, usize)> {
        if bytes.len() < 3 || bytes[..2] != Self::KIND.to_be_bytes() {
            return Err(sys::err("meter probe kind"));
        }
        let value = Self(bytes[2]);
        value.validate(ctx)?;
        Ok((value, 3))
    }
}
impl ActionWire for Probe {
    const NAME: &'static str = "rebate_probe";
}
impl ActionConf for Probe {
    const KIND: u16 = 61002;
    const MIN_TX_TYPE: u8 = 3;
    const SCOPE: ActScope = ActScope::TOP;
}
impl mainnet::MintAction for Probe {
    fn hacd_mint(&self) -> Option<&mainnet::HacdMint> {
        None
    }
}
impl ActionDispatch for Probe {
    type TxExt = hvm::HvmTx;
    fn dispatch(&self, session: &mut base::ExecSession<'_, hvm::HvmTx>) -> Ret<ActOut> {
        let mut gas = session.gas();
        assert_eq!((gas.used(), gas.remaining()), (0, 147));
        gas.charge(100)?;
        gas.rebate(120)?;
        assert_eq!((gas.used(), gas.remaining()), (100, 47));
        if self.0 > 0 {
            let debit = gas.charge(i64::from(self.0));
            if self.0 == 48 {
                assert_eq!((gas.used(), gas.remaining()), (100, 47));
            }
            debit?;
        }
        assert_eq!(gas.remaining(), 47 - i64::from(self.0));
        Ok(ActOut::none())
    }
}

type Model = DerivedEngine<Probe>;
type ModelTx = TxRef<Probe, CoinbaseTx>;

fn block(
    height: u64,
    prev_hash: Hash,
    miner: Address,
    tx: Option<&ModelTx>,
) -> BlockRef<Probe, CoinbaseTx> {
    let policy = mainnet::params::address_policy();
    let ctx = policy.context();
    let mut builder = BlockBuilder::new(BlockHeader {
        height,
        prev_hash,
        timestamp: (if height == 0 {
            NOW - 2000
        } else {
            NOW + height - AT
        })
        .into(),
        ..Default::default()
    });
    let coin = CoinbaseTx {
        address: miner,
        reward: Amount::mei(if height == 0 { 1 } else { 8 }),
        ..Default::default()
    };
    builder
        .push_transaction(TxRef::from_transaction(Transaction::Prelude(coin), ctx).unwrap())
        .unwrap();
    if let Some(t) = tx {
        builder.push_transaction(t.clone()).unwrap()
    }
    builder.update_mrklroot();
    builder.finalize(X16rs::HASH, ctx).unwrap()
}

fn open(book: &Book) -> std::sync::Arc<Engine<Model>> {
    let features = Features::from_groups(DEFAULT_FEATURES.iter().copied().chain([
        FEE,
        GAS_FEE,
        REWARD,
        protocol::receipt::BURN,
    ]));
    let store = MemStorage::with_receipts(Some(ReceiptConfig {
        features,
        open_height: 0,
        keep_blocks: 4096,
    }));
    let genesis = block(0, Hash::default(), book.ww, None);
    let config =
        DerivedEngine::<Probe>::new(MODEL_ID, genesis, vec![], mainnet::MainnetAction::host_fn)
            .unwrap();
    Engine::open(config, store).unwrap()
}

fn check_bill(b: &Book, p: &Snap, out: &ExecuteProduct, gross: i64, net: i64, budget: u64) {
    let escrow_amount = budget * 50_000;
    let cost = net as u64 * 50_000;
    let s = &out.snapshot;
    assert_eq!(zbal(s, b.aa), zbal(p, b.aa) - (F + cost) / 100);
    assert_eq!(zbal(s, b.mm), zbal(p, b.mm) + 8 * ONE + F / 100);
    assert_eq!(zbal(s, b.bb), 0);
    let (before, after) = (totals(p), totals(s));
    assert_eq!(
        after.tx_fee_pay_total_238.uint() - before.tx_fee_pay_total_238.uint(),
        u128::from(F)
    );
    assert_eq!(
        after.tx_fee_got_total_238.uint() - before.tx_fee_got_total_238.uint(),
        u128::from(F)
    );
    assert_eq!(
        after.tx_fee_burn90_238.uint(),
        before.tx_fee_burn90_238.uint()
    );
    assert_eq!(
        after.ast_vm_gas_burn_238.uint() - before.ast_vm_gas_burn_238.uint(),
        u128::from(cost)
    );
    assert_eq!(
        recon(s).protocol_burn,
        recon(p)
            .protocol_burn
            .add_exact(&Amount::unit238(cost))
            .unwrap()
    );
    let receipts = out.step.receipts().unwrap();
    assert_eq!(receipts.transactions.len(), 2);
    let t = &receipts.transactions[1];
    assert_eq!((t.gas_used, t.gas_charged), (gross, net));
    let mut counts = [0, 0, 0];
    for (_, ev) in events(out, 1) {
        match ev {
            EventData::GasFee {
                payer,
                escrow,
                refund,
                burned,
            } => {
                assert_eq!(
                    (payer, escrow, refund, burned),
                    (
                        b.aa,
                        Amount::unit238(escrow_amount),
                        Amount::unit238(escrow_amount - cost),
                        Amount::unit238(cost)
                    )
                );
                counts[0] += 1;
            }
            EventData::Fee {
                payer,
                paid,
                received,
            } => {
                assert_eq!(
                    (payer, paid, received),
                    (b.aa, Amount::unit238(F), Amount::unit238(F))
                );
                counts[1] += 1;
            }
            EventData::Burn {
                owner,
                asset: base::TransferAsset::Hac(amount),
                kind: BURN_GAS_FEE_KIND,
            } => {
                assert_eq!((owner, amount), (b.aa, Amount::unit238(cost)));
                counts[2] += 1;
            }
            _ => (),
        }
    }
    assert_eq!(counts, [1, 1, u8::from(cost != 0)]);
}

fn submit(engine: &Engine<Model>, book: &Book, p: &Snap, last: u8, role: &str) -> Option<Snap> {
    let policy = mainnet::params::address_policy();
    let h = p.bind().height + 1;
    let mut builder = TxBuilder::<Probe, CoinbaseTx>::standard_by(
        3,
        book.aa,
        Amount::unit238(F),
        NOW - 4 + h - AT,
    )
    .unwrap();
    builder.set_gas_max(1).unwrap();
    builder.push_action(Probe(last)).unwrap();
    builder.fill_sign_account(&book.a, &policy).unwrap();
    let tx = builder.finalize(policy.context()).unwrap();
    assert_eq!(tx.bytes().len(), 136);
    let body = block(h, p.bind().block_hash, book.mm, Some(&tx));
    let raw = body.bytes();
    let refusal = book
        .chain
        .engine
        .decode_block(raw.clone())
        .err()
        .expect("private model action must not decode on Mainnet");
    assert!(
        refusal
            .msg
            .contains("action kind 61002 is not on the MainnetAction list")
    );
    let decoded = engine.decode_block(raw.clone()).unwrap();
    assert_eq!(decoded.hash(), body.hash());
    assert_eq!(raw, decoded.bytes());
    assert!(
        CoreStateRead::wrap(&reader(p))
            .tx_exist(&tx.id())
            .unwrap()
            .is_none()
    );
    let durable = engine.durable_snapshot().id();
    let branch = publication::Branch::new(p);
    let result = engine.execute_block(p.clone(), &decoded, &engine.cap_strict());
    assert_eq!(engine.durable_snapshot().id(), durable);
    let Transaction::Standard(request) = tx.tx() else {
        unreachable!()
    };
    // Read counters in a separate replay. The result above decides admission.
    let meter = engine
        .begin_candidate_trial(p.clone(), &decoded.block().txs[0], NOW + h)
        .unwrap()
        .with_draft(&tx, 1, None, |ledger, _, ext| {
            let mut m = base::GasMeter::unstarted();
            let result = protocol::exec::execute_standard(
                request,
                &mut base::ExecSession::new(ledger, &mut m, ext),
            );
            if last == 48 {
                assert!(result.unwrap_err().is(sys::codes::OUT_OF_GAS))
            } else {
                result?;
            }
            Ok(m)
        })
        .unwrap();
    let gross = if last == 47 { 147 } else { 100 };
    let net = if last == 47 { 27 } else { 0 };
    assert_eq!(
        (
            meter.used(),
            meter.rebated(),
            meter.remaining(),
            meter.settled()
        ),
        (gross, 120, if last == 48 { 47 } else { 0 }, last != 48)
    );
    if meter.settled() {
        assert_eq!(meter.used_net(), net)
    }
    let mut packet = json!({
        "configuration":"RebateModel","chain_id":MODEL_ID,
        "genesis":hex::encode(engine.genesis_block().unwrap().hash().as_ref()),
        "params_digest":hex::encode(engine.params_digest()),
        "kind":Probe::KIND,"last":last,"role":role,"mainnet_decode_error":refusal.msg,
        "meter":{"gross":meter.used(),"rebate":meter.rebated(),"remaining_before_settlement":147-gross,"remaining":meter.remaining(),"settled":meter.settled()},
        "txid":hex::encode(tx.id().as_ref()),"height":h,"parent":hex::encode(p.id().as_bytes()),
        "hash":hex::encode(body.hash().as_ref()),"wire":hex::encode(raw.as_ref()),
    });
    let next = if last == 48 {
        let err = result.err().expect("gross exhaustion");
        assert!(err.is(sys::codes::OUT_OF_GAS), "{err:?}");
        assert_eq!(zbal(p, book.aa), STARTING);
        assert_eq!(zbal(p, book.mm), 0);
        assert!(
            CoreStateRead::wrap(&reader(p))
                .tx_exist(&tx.id())
                .unwrap()
                .is_none()
        );
        packet["outcome"] = json!("REJECT");
        packet["error"] = json!(format!("{err:?}"));
        packet["publication"] = branch.inspect(p, None);
        None
    } else {
        let out = result.unwrap();
        check_bill(book, p, &out, gross, net, 147);
        assert_eq!(out.step.parent(), p.id());
        assert_eq!(out.step.child(), out.snapshot.id());
        assert_eq!(out.snapshot.bind().block_hash, body.hash());
        assert_eq!(out.height, h);
        assert_eq!(
            CoreStateRead::wrap(&reader(&out.snapshot))
                .tx_exist(&tx.id())
                .unwrap()
                .unwrap()
                .uint(),
            h
        );
        let changes: Vec<_> = out
            .step
            .delta()
            .changes()
            .iter()
            .map(|(key, new)| {
                let old = p.get(key).unwrap();
                assert_eq!(&out.snapshot.get(key).unwrap(), new);
                json!([
                    hex::encode(key),
                    old.as_deref().map(hex::encode),
                    new.as_deref().map(hex::encode)
                ])
            })
            .collect();
        let receipt = out.step.receipts().unwrap();
        assert_eq!(receipt.block_hash, body.hash());
        packet["outcome"] = json!("ACCEPT");
        packet["child"] = json!(hex::encode(out.child_id.as_bytes()));
        packet["changes"] = json!(changes);
        packet["publication"] = branch.inspect(p, Some((&out, raw)));
        packet["receipts"] = json!(hex::encode(receipt.encode()));
        packet["gas"] = json!(
            receipt
                .transactions
                .iter()
                .map(|t| [t.gas_used, t.gas_charged])
                .collect::<Vec<_>>()
        );
        Some(out.snapshot)
    };
    note(format!("REBATE_MODEL {packet}"));
    next
}

#[test]
fn exact_inputs_in_derived_engine() {
    let b = Book::new();
    let engine = open(&b);
    for (number, last) in [(30, 0), (31, 48)] {
        verify(&format!("REBATE.GAS-{number:03}"), "MODEL_BLOCK", || {
            let p = fund(&advance(&engine.durable_snapshot(), AT), b.aa, STARTING);
            let result = submit(&engine, &b, &p, last, "focal");
            if last == 48 {
                assert!(result.is_none());
                submit(&engine, &b, &p, 47, "replacement").unwrap();
            } else {
                let child = result.unwrap();
                assert_eq!(zbal(&child, b.aa), STARTING - F / 100);
                submit(&engine, &b, &child, 0, "next_height").unwrap();
            }
        });
    }
    finish()
}

macro_rules! bc { ($($x:expr),* $(,)?)=>{vec![$($x as u8),*]} }

fn slot(p: &Snap, owner: Address) -> Option<ValueSto> {
    let key = ValueKey::from([&[0][..], owner.as_ref(), &[1][..]].concat());
    VMStateRead::wrap(&reader(p)).ctrtkvdb(&key).unwrap()
}
fn standard(b: &Book, m: u8, time: u64, program: Vec<u8>) -> Tx {
    signed(
        3,
        &[&b.a],
        &[],
        Amount::unit238(F),
        m,
        time,
        vec![maincall(program)],
    )
}

// The initial endowment covers the signed setup and exactly 10 HAC at H.
// The miner at H-1 differs from M.
fn rent(b: &Book, long: bool) -> Snap {
    let old = Chain::new(b.cc);
    let mut txs = vec![];
    let mut gas = vec![];
    if long {
        let mut create = bc![P1, PBUF, 171];
        create.extend([0x5a; 171]);
        create.extend(bc![PU16, 1, 244, SNEW, END]);
        txs.push(standard(b, 99, NOW - 100, create));
        gas.push(116 + 6 + 1024 + 191 * 500);
        for (i, periods) in [500, 500, 500, 500, 500, 142].into_iter().enumerate() {
            txs.push(standard(
                b,
                99,
                NOW - 90 + i as u64,
                bc![P1, PU16, periods >> 8, periods, SRENT, END],
            ));
            gas.push(115 + 191 * periods);
        }
    } else {
        txs.push(standard(b, 99, NOW - 100, bc![P1, P2, P1, SNEW, END]));
        gas.push(116 + 1045);
    }
    let cost = gas.iter().sum::<i64>() as u64 * 500 + F / 100 * txs.len() as u64;
    let p = fund(&b.parent(AT - 1), b.aa, STARTING + cost);
    let out = old.execute(&p, &txs).unwrap();
    let receipts = out.step.receipts().unwrap();
    for (i, v) in gas.into_iter().enumerate() {
        let t = &receipts.transactions[i + 1];
        assert_eq!((t.gas_used, t.gas_charged), (v, v));
    }
    let next = out.snapshot;
    let value = if long {
        Value::Bytes(vec![0x5a; 171])
    } else {
        Value::U8(2)
    };
    let live = if long { 60_012_200 } else { 2100 };
    assert_eq!(
        slot(&next, b.aa),
        Some(ValueSto::new(AT - 1, value, live, 0).unwrap())
    );
    assert_eq!(zbal(&next, b.aa), STARTING);
    assert_eq!(zbal(&next, b.mm), 0);
    assert_eq!(zbal(&next, b.bb), 0);
    next
}

#[test]
fn deletion_controls_on_mainnet() {
    let b = Book::new();
    for number in [30, 31] {
        verify(&format!("REBATE.MAIN-{number:03}"), "BLOCK", || {
            let p = rent(&b, false);
            for &padding in if number == 30 {
                &[22][..]
            } else {
                &[70, 69][..]
            } {
                let mut code = bc![P1, SDEL];
                code.extend(vec![NOP as u8; padding]);
                code.push(END as u8);
                let tx = standard(&b, 1, NOW - 4, code);
                let all = std::slice::from_ref(&tx);
                let out = b.chain.execute(&p, all);
                if padding != 69 {
                    focal_block()
                }
                let diag = meter::trace(&b.chain, &p, all, 0);
                note(format!(
                    "SDEL on Mainnet NOP={padding} buckets={:?} Q={} error={:?}",
                    diag.cost, diag.rebate, diag.error
                ));
                let used = if padding == 69 { 147 } else { 100 };
                assert_eq!(diag.cost, [used, 0, 0, 0]);
                assert_eq!(diag.rebate, 1024 + 2079 / 100);
                assert_eq!(diag.frames.len(), 1);
                assert_eq!(diag.frames[0].returned, Some(Value::Nil));
                if padding == 70 {
                    failure(out, "gas has run out");
                    assert_eq!(index(&p, &tx), None);
                    assert_eq!(zbal(&p, b.aa), STARTING);
                    assert_eq!(
                        slot(&p, b.aa),
                        Some(ValueSto::new(AT - 1, Value::U8(2), 2100, 0).unwrap())
                    );
                } else {
                    let out = out.unwrap();
                    assert_eq!(index(&out.snapshot, &tx), Some(AT));
                    assert_eq!(slot(&out.snapshot, b.aa), None);
                    check_bill(&b, &p, &out, used, 0, 147);
                    b.exact(&out.snapshot, &[(b.aa, STARTING - F / 100)]);
                }
            }
        });
    }
    finish()
}

#[test]
fn exact_credit_different_gross_on_mainnet() {
    let b = Book::new();
    verify("REBATE.MAIN-EDIT", "BLOCK", || {
        let p = rent(&b, true);
        // Old unit 191. After one block, clamp 60,012,009 to the
        // 60,000,000 live cap for an empty Bytes value. Rebate = 120.
        for (m, padding) in [(1, 0), (6, 13), (6, 12), (6, 0)] {
            let mut code = bc![P1, PBUF, 0, SEDIT];
            code.extend(vec![NOP as u8; padding]);
            code.push(END as u8);
            let tx = standard(&b, m, NOW - 4, code);
            let all = std::slice::from_ref(&tx);
            let out = b.chain.execute(&p, all);
            let diag = meter::trace(&b.chain, &p, all, 0);
            note(format!(
                "SEDIT on Mainnet tier={m} NOP={padding} buckets={:?} Q={} error={:?}",
                diag.cost, diag.rebate, diag.error
            ));
            let ok = m == 6 && padding <= 12;
            let comp = 67 + padding as i64 + if ok { 48 } else { 0 };
            assert_eq!(diag.cost, [comp, 0, 80, 0]);
            assert_eq!(diag.rebate, 120);
            assert_eq!(diag.frames[0].returned, Some(Value::Nil));
            if !ok {
                failure(out, "gas has run out");
                assert_eq!(index(&p, &tx), None);
                assert_eq!(zbal(&p, b.aa), STARTING);
                assert_eq!(slot(&p, b.aa).unwrap().live_credit.uint(), 60_012_200);
            } else {
                let out = out.unwrap();
                let gross = comp + 80;
                assert_eq!(index(&out.snapshot, &tx), Some(AT));
                assert_eq!(
                    slot(&out.snapshot, b.aa),
                    Some(ValueSto::new(AT, Value::Bytes(vec![]), 60_000_000, 0).unwrap())
                );
                check_bill(&b, &p, &out, gross, gross - 120, 207);
            }
        }
    });
    finish()
}
