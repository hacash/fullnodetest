//! Signed Mainnet executions for the receiver, payment-window and title models.
//! A conditional opening is a detached snapshot. We never import or mine a block.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/stability.rs"]
mod stability;
#[path = "semantic/support.rs"]
mod s;
use base::corestate::{CoreStateRead, HacReconciliation};
use base::types::TxProtocol;
use field::{AddrOrPtr, Address, Amount, BytesW1, BytesW2, Encode};
use hvm::state::{self, StatusMap, StatusSto};
use meter::Report;
use protocol::receipt::EventData;
use protocol::{
    guard::{Blob, HeightScope, Message},
    transfer::*,
};
use s::*;
use sys::Account;
use vmwire::{
    contract::P2SHScriptProve,
    rt::{
        CodeConf, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddress, ContractSto,
        Value,
    },
};

#[path = "semantic/receivers/grants.rs"]
mod grants;
#[path = "semantic/receivers/live.rs"]
mod live;
#[path = "semantic/receivers/locks.rs"]
mod locks;
#[path = "semantic/receivers/pairs.rs"]
mod pairs;
#[path = "semantic/receivers/scripts.rs"]
mod scripts;
#[path = "semantic/receivers/tickets.rs"]
mod tickets;
#[path = "semantic/receivers/titles.rs"]
mod titles;

const H: u64 = 900_000;
const HAC: u64 = 100_000_000;
const FEE: u64 = 10_000;
const PRICE: u64 = 500;
const REWARD: u64 = 8 * HAC;
type Row = Vec<&'static str>;

fn reserve(m: u8) -> u64 {
    match m {
        57 => 3_263_500,
        58 => 3_492_000,
        99 => 55_955_500,
        _ => panic!("unspecified gas byte {m}"),
    }
}
fn table(data: &'static str) -> Vec<Row> {
    data.lines()
        .skip(1)
        .map(|s| s.split('\t').collect())
        .collect()
}
fn num(s: &str) -> u64 {
    s.parse()
        .unwrap_or_else(|_| panic!("expected unsigned quantity, got {s:?}"))
}
fn at(s: &str, key: &str) -> u64 {
    let raw = s
        .split_once(key)
        .unwrap_or_else(|| panic!("missing {key} in {s}"))
        .1;
    num(raw.split(|c: char| !c.is_ascii_digit()).next().unwrap())
}
fn vector(r: &Row, i: usize) -> [i64; 4] {
    std::array::from_fn(|n| r[i + n].parse().unwrap())
}
fn endpoints(r: &Row, lo: usize) -> Vec<u64> {
    let mut points = vec![num(r[lo]), num(r[lo + 1])];
    assert!(points[0] <= points[1]);
    points.dedup();
    points
}
fn raw(s: &str) -> Vec<u8> {
    hex::decode(s).unwrap()
}
fn transfer(x: Address, v: Address, amount: u64) -> Act {
    Act::TransferHacFromTo(TransferHacFromTo::new(
        AddrOrPtr::Addr(x),
        AddrOrPtr::Addr(v),
        zhu(amount),
    ))
}
fn pay(to: Address, amount: u64) -> Act {
    Act::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), zhu(amount)))
}
fn income(from: Address, amount: u64) -> Act {
    Act::TransferHacFrom(TransferHacFrom::new(AddrOrPtr::Addr(from), zhu(amount)))
}
fn one(children: Vec<Act>) -> Act {
    select(1, 1, children)
}
fn all(children: Vec<Act>) -> Act {
    let n = children.len() as u8;
    select(n, n, children)
}
fn guard(start: u64, end: u64) -> Act {
    Act::HeightScope(HeightScope::new(start.into(), end.into()))
}
fn message(payload: impl Into<Vec<u8>>) -> Act {
    Act::Message(Message::new(BytesW1::from(payload.into()).unwrap()))
}
fn q(p: Address) -> Vec<u8> {
    [vec![0x22, 22], p.encode(), vec![1, 6, 3]].concat()
}
fn proof(lock: &[u8], witness: u8) -> (Address, Act) {
    let w = P2SHScriptProve {
        argvkey: BytesW2::from(vec![witness]).unwrap(),
        adrlibs: Default::default(),
        codeconf: Default::default(),
        lockbox: BytesW2::from(lock.to_vec()).unwrap(),
        merkels: Default::default(),
        marks: Default::default(),
    };
    let x = vmwire::rt::calc_scriptmh_from_lockbox(
        &w.adrlibs,
        CodeConf::parse(0).unwrap(),
        lock,
        &w.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    assert_eq!(x.version(), 5);
    (x, Act::P2SHScriptProve(w))
}

// The account labels, version and nonce bind the roles independently of the
// frozen result. P and V remain identical throughout a multi-block history.
struct World {
    chain: Chain,
    sponsor: Account,
    i: Account,
    n: Account,
    o: Address,
    v: Address,
    p: Address,
    contract: ContractAddress,
    spaced: bool,
}

impl World {
    fn new(profile: &str) -> std::rc::Rc<Self> {
        // Reuse immutable keys and the empty engine only. Every row still forks
        // a new parent and executes a newly sealed candidate.
        thread_local! {
            static CACHE: std::cell::RefCell<Option<(String,std::rc::Rc<World>)>> = const { std::cell::RefCell::new(None) };
        }
        CACHE.with_borrow_mut(|cache| {
            if cache.as_ref().is_none_or(|(p, _)| p != profile) {
                *cache = Some((profile.to_owned(), std::rc::Rc::new(Self::bind(profile))));
            }
            cache.as_ref().unwrap().1.clone()
        })
    }
    fn bind(profile: &str) -> Self {
        let key = |suffix: &str| account(&format!("receivers/{profile}/{suffix}"));
        let sponsor = key("P");
        let p = addr(&sponsor);
        let contract =
            ContractAddress::calculate(&p, &1u32.into(), &mainnet::params::address_policy())
                .unwrap();
        assert_eq!(contract.to_addr().version(), 1);
        Self {
            chain: Chain::new(addr(&key("M"))),
            sponsor,
            i: key("I"),
            n: key("N"),
            o: addr(&key("O")),
            v: contract.to_addr(),
            p,
            contract,
            spaced: profile == "lif",
        }
    }

    fn tx(&self, m: u8, index: u64, co: Option<&Account>, actions: Vec<Act>) -> Tx {
        let mut signers = vec![&self.sponsor];
        signers.extend(co);
        signed(3, &signers, &[], zhu(FEE), m, NOW - 30 + index, actions)
    }

    fn parent(&self, height: u64, x: u64, d: Vec<u8>, y: Vec<u8>) -> Snap {
        let len = 39 + d.len() + y.len();
        let hook = |sel: u8, bytes: Vec<u8>| ContractAbstCall {
            sign: [sel].into(),
            code_stuff: CodeStuff {
                conf: Default::default(),
                data: BytesW2::from(bytes).unwrap(),
            },
            ..Default::default()
        };
        let image = ContractSto {
            abstcalls: ContractAbstCallList::from(vec![hook(50, d), hook(65, y)]).unwrap(),
            ..Default::default()
        };
        assert_eq!(image.size(), len);
        let base = fund(&self.chain.parent(height), self.p, x);
        let mut fork = base.fork();
        fork.set(
            &state::state_key(state::KEY_CONTRACT, &self.contract),
            image.encode(),
        );
        fork.set(
            &state::state_key(state::KEY_CONTRACT_EDITION, &self.contract),
            image.calc_edition().encode(),
        );
        fork.freeze().unwrap().0
    }

    fn status_key(&self) -> Vec<u8> {
        state::state_key(state::KEY_CONTRACT_STATUS, &self.contract)
    }
    fn status(&self, head: &Snap, entries: &[(u8, Value)]) {
        let mut expected = StatusMap::default();
        for (key, value) in entries {
            expected.set_or_remove(vec![*key], value.clone()).unwrap();
        }
        let expected =
            (!expected.is_empty()).then(|| StatusSto::from_status_map(&expected).unwrap().encode());
        assert_eq!(
            head.get(&self.status_key()).unwrap(),
            expected,
            "entire receiver status record"
        );
    }

    // Always compare the external block result, including transactions that
    // rolled back as a group. Diagnostic replays are evidence about local work.
    fn run(&self, parent: &Snap, txs: &[Tx], predictions: &[Bill]) -> (Snap, Vec<Report>) {
        self.run_rebates(parent, txs, predictions, &[])
    }
    fn run_rebates(
        &self,
        parent: &Snap,
        txs: &[Tx],
        predictions: &[Bill],
        rebates: &[i64],
    ) -> (Snap, Vec<Report>) {
        assert!(
            txs.len() == predictions.len()
                || (txs.len() > predictions.len() && !predictions.last().unwrap().accept())
        );
        let height = parent.bind().height + 1;
        let result = if self.spaced {
            use base::types::{BlockBuilder, BlockHeader};
            use engine::BlockHasher;
            let original = self.chain.candidate(parent, txs);
            let mut builder = BlockBuilder::new(BlockHeader {
                height,
                prev_hash: parent.bind().block_hash,
                timestamp: field::Timestamp::from(NOW + 300 * (height - H + 1)),
                ..Default::default()
            });
            for tx in original.block().txs.iter() {
                builder.push_transaction(tx.clone()).unwrap();
            }
            builder.update_mrklroot();
            let candidate = builder
                .finalize(
                    mainnet::X16rs::HASH,
                    mainnet::params::address_policy().context(),
                )
                .unwrap();
            self.chain.run(parent, &candidate)
        } else {
            self.chain.execute(parent, txs)
        };
        let mut reports = Vec::new();
        let mut expected_p = zbal(parent, self.p) as i64;
        let mut charged_total = 0;
        for (i, bill) in predictions.iter().enumerate() {
            let report = meter::trace(&self.chain, parent, txs, i);
            note(format!(
                "H{height} tx{} {:?} gross {} exit {:?}",
                i + 1,
                report.cost,
                report.used(),
                report.error.as_ref().map(|e| &e.msg)
            ));
            for (component, (&expected, actual)) in bill.cost.iter().zip(report.cost).enumerate() {
                if expected >= 0 {
                    assert_eq!(
                        actual, expected,
                        "{} local C/R/S/J[{component}], observed {:?} {:?}",
                        bill.stop, report.cost, report.error
                    );
                }
            }
            assert_eq!(report.rebate, rebates.get(i).copied().unwrap_or(0));
            match &report.error {
                Some(e) => {
                    assert_eq!(i + 1, predictions.len(), "unexpected earlier rejection");
                    assert!(!e.is_fatal());
                    check_stop(&report, bill.stop, &e.msg);
                }
                None => assert_eq!(bill.stop, "-", "unexpected local success"),
            }
            let used = (report.used() - report.rebate).max(0);
            charged_total += used as u64;
            expected_p += bill.delta;
            if txs[i].tx().main() == self.p {
                expected_p -= used * PRICE as i64 + FEE as i64;
            }
            reports.push(report);
        }
        let accepted = predictions.last().unwrap().stop == "-";
        let mut issue = 0u64;
        let mut edits = 0u64;
        let mut deployments = 0u64;
        let mut bytes = 0u64;
        let mut first_changed = false;
        if accepted {
            for act in txs.iter().flat_map(|tx| tx.tx().actions()) {
                if let Act::AssetCreate(create) = act {
                    let price = create.protocol_cost.to_zhu_u64_exact().unwrap();
                    assert_eq!(price, 8 * HAC);
                    issue += price;
                }
                if let Act::ContractDeploy(deploy) = act {
                    let n = deploy.contract.size() as u64 + 64;
                    assert_eq!(deploy.protocol_cost, zhu(n * 5_000_000));
                    first_changed |= deploy.nonce.uint() == 1;
                    bytes += n;
                    deployments += 1;
                }
                if let Act::ContractUpdate(update) = act {
                    let n = update.edit.size() as u64;
                    assert_eq!(update.protocol_cost, zhu(n * 5_000_000));
                    first_changed |= update.address == self.v;
                    bytes += n;
                    edits += 1;
                }
            }
            expected_p -= bytes as i64 * 5_000_000 + issue as i64;
        }
        let head = match result {
            Ok(out) => {
                assert!(accepted, "unexpected block success");
                let receipts = out.step.receipts().expect("receipt collection enabled");
                let policy = mainnet::params::address_policy();
                for (count_index, ((receipt, bill), tx)) in receipts
                    .transactions
                    .iter()
                    .skip(1)
                    .zip(predictions)
                    .zip(txs)
                    .enumerate()
                {
                    let local = &reports[count_index];
                    let used = local.used();
                    let charged = (used - local.rebate).max(0);
                    let burn = PRICE * charged as u64;
                    let escrow = tx
                        .tx()
                        .gas_max_byte()
                        .filter(|m| *m > 0)
                        .map(reserve)
                        .unwrap_or_default();
                    assert_eq!(receipt.gas_used, used);
                    assert_eq!(receipt.gas_charged, charged);
                    let data = receipt
                        .events
                        .iter()
                        .map(|e| EventData::decode(e, policy.context()).unwrap())
                        .collect::<Vec<_>>();
                    if escrow > 0 {
                        assert!(data.contains(&EventData::GasFee {
                            payer: tx.tx().main(),
                            escrow: zhu(escrow),
                            refund: zhu(escrow - burn),
                            burned: zhu(burn)
                        }));
                    } else {
                        assert_eq!(burn, 0);
                    }
                    assert!(data.contains(&EventData::Fee {
                        payer: tx.tx().main(),
                        paid: zhu(FEE),
                        received: zhu(FEE)
                    }));
                    let selected = data
                        .iter()
                        .filter_map(|event| match event {
                            EventData::AstSelect { selected, .. } => Some(hex::encode(selected)),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("+");
                    if !bill.bitmap.is_empty() {
                        assert_eq!(
                            selected,
                            bill.bitmap.trim_matches('-'),
                            "retained select bitmaps"
                        );
                    }
                }
                out.snapshot
            }
            Err(msg) => {
                assert!(!accepted, "unexpected rejection: {msg}");
                check_stop(
                    reports.last().unwrap(),
                    predictions.last().unwrap().stop,
                    &msg,
                );
                parent.clone()
            }
        };
        let count = if accepted { txs.len() as u64 } else { 0 };
        let burned = if accepted { charged_total * PRICE } else { 0 };
        assert_eq!(head.bind().height, height - u64::from(!accepted));
        for tx in txs {
            assert_eq!(
                CoreStateRead::wrap(&reader(parent))
                    .tx_exist(&tx.id())
                    .unwrap(),
                None
            );
            assert_eq!(
                CoreStateRead::wrap(&reader(&head))
                    .tx_exist(&tx.id())
                    .unwrap()
                    .map(|h| h.uint()),
                accepted.then_some(height)
            );
        }
        let p = zbal(&head, self.p);
        let m = zbal(&head, self.chain.miner);
        note(format!(
            "head={} P={p} M={m} burn={burned}",
            head.bind().height
        ));
        assert_eq!(
            p,
            if accepted {
                u64::try_from(expected_p).unwrap()
            } else {
                zbal(parent, self.p)
            }
        );
        assert_eq!(
            m,
            zbal(parent, self.chain.miner) + count * FEE + if accepted { REWARD } else { 0 }
        );
        let totals = |snap: &Snap| CoreStateRead::wrap(&reader(snap)).get_base_total().unwrap();
        let (before, after) = (totals(parent), totals(&head));
        assert_eq!(
            after.tx_fee_pay_total_238.uint() - before.tx_fee_pay_total_238.uint(),
            u128::from(count) * 1_000_000
        );
        assert_eq!(
            after.tx_fee_got_total_238.uint() - before.tx_fee_got_total_238.uint(),
            u128::from(count) * 1_000_000
        );
        assert_eq!(after.tx_fee_burn90_238, before.tx_fee_burn90_238);
        assert_eq!(
            after.ast_vm_gas_burn_238.uint() - before.ast_vm_gas_burn_238.uint(),
            u128::from(burned) * 100
        );
        let loss = |snap: &Snap| {
            HacReconciliation::read(&reader(snap))
                .unwrap()
                .protocol_burn
                .to_238_u64()
                .unwrap()
        };
        assert_eq!(
            after.contracts.deploy_count.uint() - before.contracts.deploy_count.uint(),
            deployments
        );
        assert_eq!(
            after.contracts.update_count.uint() - before.contracts.update_count.uint(),
            edits
        );
        assert_eq!(
            after.contracts.charge_bytes_total.uint() - before.contracts.charge_bytes_total.uint(),
            bytes as u128
        );
        assert_eq!(
            after.contracts.protocol_cost_burn_238.uint()
                - before.contracts.protocol_cost_burn_238.uint(),
            bytes as u128 * 500_000_000
        );
        assert_eq!(
            loss(&head) - loss(parent),
            burned * 100 + bytes * 500_000_000 + issue * 100
        );
        for idx in [state::KEY_CONTRACT, state::KEY_CONTRACT_EDITION] {
            let key = state::state_key(idx, &self.contract);
            if !first_changed {
                assert_eq!(parent.get(&key).unwrap(), head.get(&key).unwrap());
            }
        }
        (head, reports)
    }

    fn check_primary(&self, head: &Snap, row: &Row) {
        assert_eq!(zbal(head, self.p), at(row[10], "P="));
        if row[10].contains("M=") {
            assert_eq!(zbal(head, self.chain.miner), at(row[10], "M="));
        }
    }

    // Independent signed next-height/sibling spends. Never feed a probe's
    // resulting snapshot into another candidate or add its costs to a case.
    fn probe(&self, head: &Snap, buyer: &Account) {
        let b = addr(buyer);
        let opening = zbal(head, b);
        let tx = signed(
            2,
            &[buyer],
            &[],
            zhu(FEE),
            0,
            NOW - 1,
            vec![pay(self.o, 3 * HAC - FEE)],
        );
        let out = self.chain.block(head, &[tx]);
        if opening >= 3 * HAC {
            let after = out.unwrap();
            assert_eq!(zbal(&after, b), opening - 3 * HAC);
            assert_eq!(zbal(&after, self.o), 3 * HAC - FEE);
            assert_eq!(
                after.get(&self.status_key()).unwrap(),
                head.get(&self.status_key()).unwrap()
            );
        } else {
            assert!(out.err().unwrap().contains("insufficient"));
        }
        assert_eq!(zbal(head, self.o), 0);
    }
}

#[derive(Clone, Copy)]
struct Bill {
    cost: [i64; 4],
    delta: i64,
    stop: &'static str,
    bitmap: &'static str,
}
impl Bill {
    // Partial prices in CBK/LCK etc. constrain entry subtotals and specific
    // buckets. A -1 component is quoted only after binding the raw program.
    // The independent receipt, burn ledger and payer must agree on the total.
    fn subtotal(stop: &'static str, delta: i64) -> Self {
        Self {
            cost: [-1; 4],
            stop,
            delta,
            bitmap: "",
        }
    }
    fn local(r: &Row, offset: usize) -> Self {
        let bill = Self {
            cost: vector(r, offset),
            delta: r[offset + 4].parse().unwrap(),
            stop: r[offset - 1],
            bitmap: "",
        };
        assert_eq!(bill.accept(), r[offset - 2] == "ACCEPT");
        bill
    }
    fn selected(mut self, bitmap: &'static str) -> Self {
        self.bitmap = bitmap;
        self
    }
    fn gross(self) -> u64 {
        self.cost.iter().sum::<i64>() as u64
    }
    fn accept(self) -> bool {
        self.stop == "-"
    }
}

fn check_stop(report: &Report, stop: &str, msg: &str) {
    let fragment = match stop {
        "D.status" | "D.true" | "DF.status" | "DG.status" | "DN.status" => {
            assert_eq!(
                report.exit.as_ref().unwrap().returned,
                Some(Value::Bool(true))
            );
            ".Deferred return error code 1"
        }
        "S11.short" | "outer.min" | "Select.min1" => {
            "action ast select must succeed at least 1 but only 0"
        }
        "D.0621.2" => "transaction message index 2 out of range",
        "Y2.0621.1" => "transaction message index 1 out of range",
        "D.0622" => "exactly one message",
        "T.debit" | "reserve" => "insufficient",
        "W.lookup" => "p2sh '",
        "N.missing" => "not found",
        "I.range" => "inscripts number overflow",
        "M.true" | "A.true" | "B.true" | "Main1.U8_1" | "Main2.U8_1" => "main call return error code 1",
        "PermitHAC.true" => ".PermitHAC return error code 1",
        "FUND" | "FEE" => "insufficient",
        "S" => "storage gas limit exceeded",
        "C" => "compute gas limit exceeded",
        "ONCE" => "MemoryKeyExists",
        "Payable.1" => "PayableHAC return error code 1",
        "ActDisabled" | "CallInPure" | "CallLocInView" | "CallInAbst" | "CallOtherInP2sh"
        | "CallOtherInMain" => stop,
        "code.1" => "return error code 1",
        "bytes.01" => "return error bytes 0x01",
        "Change.true" => ".Change return error code 1",
        "lock.true" => "return error code 1",
        "top.guard" => "can only combine with guard",
        "precheck" => "scope",
        "Ycap" => "not found",
        "IntentNotOwner" => "IntentNotOwner",
        "IntentUnbound" | "IntentEmptyStack" | "IntentBindDepth" | "IntentOverflow" | "IntentDuplicateKey"
        | "OutOfGlobal" | "MemoryKeyExists" | "MemoryError" | "InstDisabled"
        | "IntentPureDenied" | "OutOfLogSize" => stop,
        "Permit.1" => ".PermitHAC return error code 1",
        "PermitAsset.1" => ".PermitAsset return error code 1",
        "revision" => "contract revision mismatch",
        "tx.low" => "too low for vm entry",
        "self" => "self",
        "W.long" => "witness bytes too long",
        "CallNotExist" | "NotFindContract" | "StorageError" | "CastBeFnRetvFail" => stop,
        "PayableAsset.1" => ".PayableAsset return error code 1",
        "payer missing" => "sign",
        "W.cap" => "p2sh_set overflow",
        "W.duplicate" => "p2sh unlock already registered",
        "OutOfLoadContract"
        | "IntentCreationLimit"
        | "IntentMissingKey"
        | "IntentNotFound"
        | "IntentAlreadyOpen"
        | "StorageKeyExists"
        | "DeferredError" => stop,
        "R" => "resource gas limit exceeded",
        "TX" => "gas has run out",
        _ => panic!("unrecognized stop {stop}: {msg}"),
    };
    assert!(
        msg.contains(fragment),
        "expected {stop} ({fragment}), observed {msg}"
    );
}

fn sites(report: &Report, opcode: u8) -> impl Iterator<Item = (&meter::Frame, &meter::Site)> {
    let mut matches = report
        .frames
        .iter()
        .flat_map(move |f| {
            f.sites
                .iter()
                .filter(move |site| f.code[site.pc] == opcode)
                .map(move |site| (f, site))
        })
        .collect::<Vec<_>>();
    matches.sort_by_key(|(_, s)| s.ordinal);
    matches.into_iter()
}
fn reply(site: &meter::Site) -> Option<&Value> {
    site.resumed.as_ref().and_then(|stack| stack.last())
}
fn balances(report: &Report, p: Address) -> Vec<u64> {
    sites(report, 6)
        .filter(|(f, site)| f.code[site.pc + 1] == 3)
        .map(|(_, site)| {
            let mut body = p.encode();
            body.push(1);
            assert_eq!(site.operands.last(), Some(&Value::Bytes(body)));
            let Some(Value::U64(n)) = reply(site) else {
                panic!("invalid balance reply {site:?}")
            };
            *n
        })
        .collect()
}
fn puts(report: &Report) -> Vec<(u8, Value)> {
    sites(report, 0x96)
        .map(|(_, site)| {
            let [.., key, value] = site.operands.as_slice() else {
                panic!("missing SPUT operands")
            };
            let k = match key {
                Value::U8(k) => *k,
                Value::Bytes(b) if b.len() == 1 => b[0],
                _ => panic!("unexpected key {key:?}"),
            };
            (k, value.clone())
        })
        .collect()
}

use vmwire::rt::{
    ContractAddrListW1, ContractUserFunc, ContractUserFuncList, FuncArgvTypes, IntentId, ValueTy,
};
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
#[path = "semantic/receivers/fixtures.rs"]
mod fixtures;
use fixtures::*;
#[path = "semantic/receivers/bindings.rs"]
mod bindings;
#[path = "semantic/receivers/booking.rs"]
mod booking;
#[path = "semantic/receivers/booky.rs"]
mod booky;
#[path = "semantic/receivers/callbacks.rs"]
mod callbacks;
#[path = "semantic/receivers/chains.rs"]
mod chains;
#[path = "semantic/receivers/checkpoints.rs"]
mod checkpoints;
#[path = "semantic/receivers/consent.rs"]
mod consent;
#[path = "semantic/receivers/drain.rs"]
mod drain;
#[path = "semantic/receivers/floats.rs"]
mod floats;
#[path = "semantic/receivers/hooks.rs"]
mod hooks;
#[path = "semantic/receivers/intents.rs"]
mod intents;
#[path = "semantic/receivers/labels.rs"]
mod labels;
#[path = "semantic/receivers/mandate.rs"]
mod mandate;
#[path = "semantic/receivers/metered.rs"]
mod metered;
#[path = "semantic/receivers/order.rs"]
mod order;
#[path = "semantic/receivers/paths.rs"]
mod paths;
#[path = "semantic/receivers/pending.rs"]
mod pending;
#[path = "semantic/receivers/relay.rs"]
mod relay;
#[path = "semantic/receivers/renewal.rs"]
mod renewal;
#[path = "semantic/receivers/settlement.rs"]
mod settlement;
#[path = "semantic/receivers/stamps.rs"]
mod stamps;
#[path = "semantic/receivers/triple.rs"]
mod triple;

#[path = "semantic/receivers/controls.rs"]
mod controls;
#[path = "semantic/receivers/cash.rs"]
mod cash;

#[path = "semantic/shared.rs"]
mod shared;

#[path = "semantic/receivers/signed_origin_receivers.rs"]
mod signed_origin_receivers;
