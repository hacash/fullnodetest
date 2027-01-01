use super::*;
pub(super) type Row = Vec<&'static str>;
pub(super) type Cost = [i64; 4];

pub(super) fn rows(tsv: &'static str) -> Vec<Row> {
    tsv.lines()
        .skip(1)
        .map(|l| l.split('\t').collect())
        .collect()
}
pub(super) fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().unwrap()
}
pub(super) fn number_after(line: &str, after: &str) -> u64 {
    let t = line.split_once(after).unwrap().1;
    num(t.split(|c: char| !c.is_ascii_digit()).next().unwrap())
}
pub(super) fn costs(row: &Row, column: usize) -> Cost {
    std::array::from_fn(|i| num(row[column + i]))
}
pub(super) fn budget(m: u8) -> u64 {
    match m {
        0 => 0,
        1 => 147,
        11 => 290,
        16 => 407,
        17 => 435,
        18 => 466,
        19 => 499,
        30 => 1050,
        40 => 2066,
        50 => 4065,
        56 => 6100,
        57 => 6527,
        58 => 6984,
        63 => 9796,
        64 => 10481,
        65 => 11215,
        72 => 18009,
        73 => 19270,
        99 => 111911,
        _ => panic!("unspecified budget {m}"),
    }
}
pub(super) fn main_raw(body: Vec<u8>) -> Action {
    maincall(body)
}
pub(super) fn s11(children: Vec<Action>) -> Action {
    select(1, 1, children)
}
pub(super) fn indexed(p: &Snap, tx: &Tx) -> Option<u64> {
    CoreStateRead::wrap(&reader(p))
        .tx_exist(&tx.id())
        .unwrap()
        .map(|h| h.uint())
}

pub(super) struct Fixture {
    pub chain: Chain,
    pub payer: Account,
    pub p: Address,
    pub other: Account,
    audit: Account,
    setup: Chain,
}

impl Fixture {
    pub fn new() -> Self {
        let payer = account("contract issuer P");
        Self {
            chain: Chain::new(addr(&account("contract miner M"))),
            p: addr(&payer),
            payer,
            other: account("contract issuer I"),
            audit: account("contract auditor Z"),
            setup: Chain::new(addr(&account("deployment miner"))),
        }
    }
    pub fn bystander(&self) -> Address {
        addr(&self.audit)
    }
    pub fn c(&self, nonce: u32) -> ContractAddress {
        ContractAddress::calculate(&self.p, &nonce.into(), &mainnet::params::address_policy())
            .unwrap()
    }
    pub fn tx(&self, serial: u64, m: u8, who: ContractAddress, acts: Vec<Action>) -> Tx {
        self.multi(serial, m, &[who], acts, false)
    }
    pub fn multi(
        &self,
        serial: u64,
        m: u8,
        who: &[ContractAddress],
        acts: Vec<Action>,
        co_sign: bool,
    ) -> Tx {
        let mut signers = vec![&self.payer];
        if co_sign {
            signers.push(&self.other);
        }
        let mut list = vec![self.p];
        list.extend(who.iter().map(|c| c.to_addr()));
        signed(
            3,
            &signers,
            &list,
            zhu(10_000),
            m,
            NOW - 1_000 + serial,
            acts,
        )
    }
    pub fn deployment(&self, n: u32, image: &ContractSto) -> Tx {
        let d = vmwire::contract::ContractDeploy {
            protocol_cost: zhu((image.size() as u64 + 64) * 5_000_000),
            nonce: n.into(),
            contract: image.clone(),
            marks: Default::default(),
            construct_argv: Default::default(),
        };
        signed(
            3,
            &[&self.payer],
            &[],
            zhu(10_000),
            99,
            NOW - 2_000 + n as u64,
            vec![Action::ContractDeploy(d)],
        )
    }
    pub fn setup(&self, images: &[ContractSto], extra: &[Tx]) -> Snap {
        let txs: Vec<_> = images
            .iter()
            .enumerate()
            .map(|(i, record)| self.deployment(i as u32 + 1, record))
            .chain(extra.iter().cloned())
            .collect();
        let start = fund(&self.setup.parent(899_999), self.p, 100_000_000_000);
        let snapshot = self
            .setup
            .block(&start, &txs)
            .expect("signed deployment and setup");
        for tx in &txs {
            assert_eq!(indexed(&snapshot, tx), Some(899_999));
        }
        assert_eq!(zbal(&snapshot, self.chain.miner), 0);
        snapshot
    }

    // A peek never participates in the original block or pays for it. The
    // exact POP END caller and the callee's typed result are both checked.
    pub fn probe(&self, snap: &Snap, who: ContractAddress, selector: u8, expected: u8, cost: Cost) {
        let z = addr(&self.audit);
        let parent = fund(snap, z, 10_000_000_000);
        let tx = signed(
            3,
            &[&self.audit],
            &[z, who.to_addr()],
            zhu(10_000),
            57,
            NOW - 1,
            vec![main_raw(bc![P1, CALLEXT, 1, 0, 0, 0, selector, POP, END])],
        );
        let report = meter::trace(&self.chain, &parent, std::slice::from_ref(&tx), 0);
        assert_eq!(report.frames[1].returned, Some(Value::U8(expected)));
        assert_eq!(report.cost, cost);
        let after = self
            .chain
            .block(&parent, std::slice::from_ref(&tx))
            .unwrap();
        assert_eq!(indexed(&after, &tx), Some(snap.bind().height + 1));
        assert_eq!(
            zbal(&after, z),
            10_000_000_000 - 10_000 - 500 * report.used() as u64
        );
        assert_eq!(indexed(snap, &tx), None);
    }
}

pub(super) fn statuses(pairs: &[(u8, Value)]) -> StatusSto {
    let mut map = StatusMap::default();
    for (k, v) in pairs {
        map.set_or_remove(vec![*k], v.clone()).unwrap();
    }
    StatusSto::from_status_map(&map).unwrap()
}
pub(super) fn slots(values: &[u8]) -> Vec<(u8, Value)> {
    values
        .iter()
        .enumerate()
        .map(|(i, n)| (i as u8 + 1, Value::U8(*n)))
        .collect()
}
pub(super) fn check_record(
    p: &Snap,
    c: ContractAddress,
    image: &ContractSto,
    kv: &[(u8, Value)],
    cash: u64,
) {
    let view = reader(p);
    let state = VMStateRead::wrap(&view);
    assert_eq!(state.contract(&c).unwrap().as_ref(), Some(image));
    let ed = state.contract_edition(&c).unwrap().unwrap();
    assert_eq!(ed.revision, image.metas.revision);
    assert_eq!(ed.raw_size.uint() as usize, image.size());
    assert_eq!(
        ed.hash,
        field::Hash::from(sys::calculate_hash(image.encode()))
    );
    assert_eq!(
        state.ctrtstatus(&c).unwrap(),
        (!kv.is_empty()).then(|| statuses(kv)),
        "status map for {c:?}"
    );
    assert_eq!(zbal(p, c.to_addr()), cash);
}
pub(super) fn seed_status(p: &Snap, c: ContractAddress, kv: &[(u8, Value)]) -> Snap {
    set(
        p,
        &state_key(KEY_CONTRACT_STATUS, &c),
        statuses(kv).encode(),
    )
}
pub(super) fn seed_image(p: &Snap, c: ContractAddress, image: &ContractSto) -> Snap {
    let p = set(p, &state_key(KEY_CONTRACT, &c), image.encode());
    set(
        &p,
        &state_key(KEY_CONTRACT_EDITION, &c),
        image.calc_edition().encode(),
    )
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Prediction<'a> {
    pub cost: Cost,
    pub stop: &'a str,
    pub price_bytes: u64,
    pub credit: i64,
    pub deployed: u64,
    pub rebate: i64,
    pub secondary: bool,
}
impl<'a> Prediction<'a> {
    pub fn new(cost: Cost, stop: &'a str) -> Self {
        Self {
            cost,
            stop,
            price_bytes: 0,
            credit: 0,
            deployed: 0,
            rebate: 0,
            secondary: false,
        }
    }
    pub fn priced(mut self, bytes: u64) -> Self {
        self.price_bytes = bytes;
        self
    }
    pub fn deployment(mut self, image: &ContractSto) -> Self {
        self.price_bytes += image.size() as u64 + 64;
        self.deployed += 1;
        self
    }
    pub fn movement(mut self, credit: i64) -> Self {
        self.credit = credit;
        self
    }
    pub fn gas(self) -> u64 {
        (self.cost.iter().sum::<i64>() - self.rebate).max(0) as u64
    }
    pub fn success(self) -> bool {
        self.stop == "-"
    }
}

pub(super) struct ResultState {
    pub snap: Snap,
    pub reports: Vec<meter::Report>,
    pub kept: usize,
    pub gas: u64,
    pub blocks: u64,
}

fn check_reason(stop: &str, diagnostic: &str) {
    let needle = match stop {
        "Main3.floor" | "Main3.proof" | "Main.mismatch" | "Main.empty" | "C.empty"
        | "C.mismatch" | "Main1.U8_1" | "Main2.U8_1" | "Main" => "main call return error code 1",
        "Change.short" | "Change.open" | "B.veto" | "Change" => ".Change return error code 1",
        "A.deferred" | "Deferred" => ".Deferred return error code 1",
        "Select.min1" | "C.select" => "action ast select must succeed at least 1",
        "RESERVE" | "Edit.funds" => "insufficient",
        "A.signature" => "sign",
        "A.proof" => "p2sh",
        "TX" => "gas has run out",
        "R" => "resource gas limit exceeded",
        "C" => "compute gas limit exceeded",
        "revision" => "contract revision mismatch",
        "Payable" => ".PayableHAC return error code 1",
        "miss" => "CallNotExist",
        "CallInAbst" => "CallInAbst",
        "disabled" => "InstDisabled",
        "auth" => "DeferredError",
        "status" => "status payload too large",
        "pop" => "intent stack is empty",
        "unbound" => "defer_current requires bound intent",
        "IR" => "IR",
        "Lock" => "p2sh",
        "Permit" => ".PermitHAC return error code 1",
        s if s.starts_with("error:") => &s[6..],
        _ => panic!("unbound rejection {stop}"),
    };
    assert!(
        diagnostic.contains(needle),
        "expected {stop} ({needle}), got {diagnostic}"
    );
}

fn check_ledger(f: &Fixture, start: &Snap, end: &Snap, expected: &[Prediction], blocks: u64) {
    let edits = expected
        .iter()
        .filter(|step| step.price_bytes > 0 && step.deployed == 0)
        .count() as u64;
    let bytes = expected.iter().map(|step| step.price_bytes).sum::<u64>();
    let gas = expected.iter().map(|step| step.gas()).sum::<u64>();
    let burn = bytes * 5_000_000 + gas * 500;
    let movement = expected.iter().map(|step| step.credit).sum::<i64>();
    let fees = expected.len() as u64 * 10_000;
    assert_eq!(end.bind().height, start.bind().height + blocks);
    let other_debit = expected
        .iter()
        .filter(|step| step.secondary)
        .map(|step| 10_000 + 500 * step.gas() + 5_000_000 * step.price_bytes)
        .sum::<u64>();
    assert_eq!(
        zbal(end, f.p),
        zbal(start, f.p).checked_add_signed(movement).unwrap() + other_debit - burn - fees
    );
    if other_debit > 0 {
        let other = addr(&f.other);
        assert_eq!(zbal(end, other), zbal(start, other) - other_debit);
    }
    assert_eq!(
        zbal(end, f.chain.miner),
        zbal(start, f.chain.miner) + blocks * 800_000_000 + fees
    );
    let before = reader(start);
    let after = reader(end);
    let mut total = CoreStateRead::wrap(&before).get_base_total().unwrap();
    macro_rules! add {
        ($value:expr, $amount:expr) => {
            $value = ($value.uint() + $amount).into();
        };
    }
    add!(total.contracts.update_count, edits);
    add!(
        total.contracts.deploy_count,
        expected.iter().map(|p| p.deployed).sum::<u64>()
    );
    add!(total.contracts.charge_bytes_total, bytes as u128);
    add!(
        total.contracts.protocol_cost_burn_238,
        bytes as u128 * 500_000_000
    );
    add!(total.ast_vm_gas_burn_238, gas as u128 * 50_000);
    add!(total.tx_fee_pay_total_238, fees as u128 * 100);
    add!(total.tx_fee_got_total_238, fees as u128 * 100);
    assert_eq!(CoreStateRead::wrap(&after).get_base_total().unwrap(), total);
    let mut rec = HacReconciliation::read(&before).unwrap();
    rec.protocol_burn = rec.protocol_burn.add_exact(&zhu(burn)).unwrap();
    assert_eq!(HacReconciliation::read(&after).unwrap(), rec);
    let mut budget = start.get(&[0x12]).unwrap();
    if budget.is_none() && blocks > 0 {
        budget = Some(
            [
                &[1][..],
                &1_000_000_u128.to_be_bytes()[4..],
                &1_000_000_u128.to_be_bytes()[4..],
            ]
            .concat(),
        );
    }
    assert_eq!(
        budget,
        end.get(&[0x12]).unwrap(),
        "unchanged full discount budget"
    );
}

// Retain a joined suffix only when its full block succeeds. The separately
// opened diagnostic drafts are never used to manufacture a successful parent.
pub(super) fn run(
    f: &Fixture,
    start: &Snap,
    txs: &[Tx],
    cuts: &str,
    pred: &[Prediction],
    log: bool,
) -> ResultState {
    assert!(!pred.is_empty() && pred.len() <= txs.len());
    assert!(pred[..pred.len() - 1].iter().all(|p| p.success()));
    let mut out = ResultState {
        snap: start.clone(),
        reports: vec![],
        kept: 0,
        gas: 0,
        blocks: 0,
    };
    for tx in txs {
        assert_eq!(indexed(start, tx), None);
    }
    let mut lo = 0;
    while lo < pred.len() {
        let mut hi = lo + 1;
        while hi < txs.len() && matches!(cuts.as_bytes()[hi - 1], b'J' | b'0') {
            hi += 1;
        }
        let end = hi.min(pred.len());
        let block = &txs[lo..hi];
        let observed = f.chain.execute(&out.snap, block);
        let stop = pred[end - 1].stop;
        let mut reports = Vec::new();
        for j in lo..end {
            let r = meter::trace(&f.chain, &out.snap, block, j - lo);
            if log {
                note(format!(
                    "h{} tx{} {} gas={:?} error={:?}",
                    out.snap.bind().height + 1,
                    j - lo + 1,
                    hex::encode(txs[j].id().as_ref()),
                    r.cost,
                    r.error.as_ref().map(|e| &e.msg)
                ));
            }
            if log {
                for (id, frame) in r.frames.iter().enumerate() {
                    let small = |v: &Value| match v {
                        Value::Bytes(b) if b.len() > 32 => format!("Bytes[{}]", b.len()),
                        _ => format!("{v:?}").chars().take(110).collect(),
                    };
                    let args = frame
                        .initial
                        .iter()
                        .map(small)
                        .collect::<Vec<_>>()
                        .join(",");
                    let result = frame
                        .returned
                        .as_ref()
                        .map_or_else(|| "-".to_string(), small);
                    let mut sites = Vec::new();
                    for s in &frame.sites {
                        let op = frame.code[s.pc];
                        let detail = match op {
                            b if b == SPUT as u8 => s
                                .operands
                                .iter()
                                .rev()
                                .take(2)
                                .map(small)
                                .collect::<Vec<_>>()
                                .join("/"),
                            b if b == SGET as u8 => s
                                .resumed
                                .as_ref()
                                .and_then(|v| v.last())
                                .map_or_else(|| "-".to_string(), small),
                            _ => String::new(),
                        };
                        sites.push(format!(
                            "{}@{}:{:02x}{}{}",
                            s.ordinal,
                            s.pc,
                            op,
                            if s.resumed.is_some() { "+" } else { "-" },
                            detail
                        ));
                    }
                    note(format!(
                        "frame {id} len={} pc={} ({args}) -> {result} [{}]",
                        frame.code.len(),
                        frame.stopped_pc,
                        sites.join(" ")
                    ));
                }
            }
            let rejected = r.error.is_some();
            reports.push(r);
            if rejected {
                break;
            }
        }
        match (&observed, stop) {
            (Ok(_), "-") => (),
            (Ok(_), site) => panic!(
                "block {} accepted despite predicted {site}",
                out.snap.bind().height + 1
            ),
            (Err(error), "-") => panic!("unexpected rejection of {}..{}: {error}", lo + 1, hi),
            (Err(error), site) => check_reason(site, error),
        }
        assert_eq!(reports.len(), end - lo, "first failing transaction");
        for (j, r) in reports.iter().enumerate() {
            let p = pred[lo + j];
            if let Some(err) = &r.error {
                check_reason(p.stop, &err.msg);
            } else {
                assert!(p.success(), "missing stop {}", p.stop);
            }
            assert_eq!(
                r.cost,
                p.cost,
                "gas [C,R,S,J] for step {}, stop {}",
                lo + j + 1,
                p.stop
            );
            assert_eq!(r.rebate, p.rebate);
        }
        out.reports.extend(reports);
        match observed {
            Ok(next) => {
                assert_eq!(hi, end);
                let receipts = next.step.receipts().unwrap();
                for ((receipt, want), tx) in receipts.transactions[1..]
                    .iter()
                    .zip(&pred[lo..end])
                    .zip(block)
                {
                    use base::types::TxProtocol;
                    use protocol::receipt::{BURN_GAS_FEE_KIND, EventData};
                    let reserve = budget(tx.tx().gas_max_byte().unwrap()) * 500;
                    let charged = want.gas() * 500;
                    let owner = if want.secondary { addr(&f.other) } else { f.p };
                    let mut seen = [0u64; 4];
                    let mut burns = 0;
                    for event in receipt.events.iter() {
                        match EventData::decode(event, mainnet::params::address_policy().context())
                            .unwrap()
                        {
                            EventData::Fee {
                                payer,
                                paid,
                                received,
                            } => {
                                assert_eq!(
                                    (payer, paid, received),
                                    (owner, zhu(10_000), zhu(10_000))
                                );
                                seen[0] += 1;
                            }
                            EventData::GasFee {
                                payer,
                                escrow,
                                refund,
                                burned,
                            } => {
                                assert_eq!(
                                    (payer, escrow, refund, burned),
                                    (owner, zhu(reserve), zhu(reserve - charged), zhu(charged))
                                );
                                seen[1] += 1;
                            }
                            EventData::Burn {
                                owner: who,
                                asset: base::TransferAsset::Hac(value),
                                kind: BURN_GAS_FEE_KIND,
                            } => {
                                assert_eq!((who, value), (owner, zhu(charged)));
                                seen[2] += 1;
                            }
                            EventData::Burn {
                                owner: who,
                                asset: base::TransferAsset::Hac(value),
                                kind: kind @ (40 | 41),
                            } => {
                                assert_eq!(who, owner);
                                assert_eq!(kind, if want.deployed == 0 { 41 } else { 40 });
                                burns += value.to_zhu_u64_exact().unwrap();
                                seen[3] += 1;
                            }
                            _ => (),
                        }
                    }
                    assert_eq!(
                        seen,
                        [
                            1,
                            u64::from(reserve > 0),
                            u64::from(charged > 0),
                            want.deployed.max(u64::from(want.price_bytes > 0))
                        ]
                    );
                    assert_eq!(burns, want.price_bytes * 5_000_000);
                    assert_eq!(receipt.gas_used, want.cost.iter().sum::<i64>());
                    assert_eq!(receipt.gas_charged, want.gas() as i64);
                }
                out.snap = next.snapshot;
                out.blocks += 1;
                out.kept = hi;
                for tx in block {
                    assert_eq!(indexed(&out.snap, tx), Some(out.snap.bind().height));
                }
            }
            Err(_) => {
                for tx in &txs[lo..] {
                    assert_eq!(indexed(&out.snap, tx), None);
                }
            }
        }
        check_ledger(f, start, &out.snap, &pred[..out.kept], out.blocks);
        lo = hi;
    }
    out.gas = pred[..out.kept].iter().map(|p| p.gas()).sum();
    out
}

pub(super) fn check_primary(f: &Fixture, row: &Row, out: &ResultState) {
    assert_eq!(
        row[8] == "ACCEPT",
        out.reports.last().unwrap().error.is_none()
    );
    assert_eq!(number_after(row[10], "Head "), out.snap.bind().height);
    assert_eq!(number_after(row[10], "P="), zbal(&out.snap, f.p));
    assert_eq!(number_after(row[10], "M="), zbal(&out.snap, f.chain.miner));
}

// TALLY and HANDY share a local row prefix. Pick the band from the evolving
// cash and status token before comparing with the cited witness IDs.
pub(super) fn live_plan(
    table: &[Row],
    row: &Row,
    meters: [u8; 3],
) -> (Vec<Prediction<'static>>, Vec<Row>) {
    let profile = row[5].split('|').next().unwrap();
    let mut balance = number_after(row[6], "P=") as i64;
    let mut token = "ROOT";
    let mut pred = Vec::new();
    let mut path = Vec::new();
    let mut margins = Vec::new();
    let mut ids = Vec::new();
    for (i, m) in meters.into_iter().enumerate() {
        let y = balance - 500 * budget(m) as i64;
        margins.push(y.to_string());
        if y < 0 {
            ids.push("RESERVE");
            pred.push(Prediction::new([0; 4], "RESERVE"));
            break;
        }
        let eligible = table
            .iter()
            .filter(|r| {
                r[1] == profile
                    && num::<usize>(r[2]) == i + 1
                    && r[3] == token
                    && (num::<i64>(r[4])..=num::<i64>(r[5])).contains(&y)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            eligible.len(),
            1,
            "{profile} step {} token {token} after reserve {y}",
            i + 1
        );
        let r = eligible[0];
        ids.push(r[0]);
        token = r[14];
        let price_bytes = if r[0].starts_with("HANDY-") && i == 1 {
            110
        } else {
            0
        };
        let step = Prediction::new(costs(r, 8), r[7]).priced(price_bytes);
        pred.push(step);
        path.push(r.clone());
        if !step.success() {
            break;
        }
        balance -= 10_000 + 500 * step.gas() as i64 + 5_000_000 * price_bytes as i64;
    }
    assert_eq!(ids.join(">"), row[15].split(',').next().unwrap());
    assert_eq!(
        margins.join("/"),
        row[15]
            .split_once("y=")
            .unwrap()
            .1
            .split(',')
            .next()
            .unwrap()
    );
    (pred, path)
}
pub(super) fn digits(line: &str, keys: &str) -> Vec<u8> {
    keys.chars()
        .map(|k| number_after(line, &k.to_string()).try_into().unwrap())
        .collect()
}

// Reconstruct the chronological host trace across suspended activations.
pub(super) fn sites(report: &meter::Report, op: vmwire::rt::Bytecode) -> Vec<&meter::Site> {
    let mut v = Vec::new();
    for frame in &report.frames {
        for site in &frame.sites {
            if frame.code[site.pc] == op as u8 {
                v.push(site);
            }
        }
    }
    v.sort_by_key(|s| s.ordinal);
    v
}
pub(super) fn writes(report: &meter::Report) -> Vec<(u8, Value)> {
    sites(report, SPUT)
        .into_iter()
        .map(|s| {
            let [.., Value::U8(key), v] = s.operands.as_slice() else {
                panic!("invalid SPUT arguments {:?}", s.operands)
            };
            (*key, v.clone())
        })
        .collect()
}

pub(super) fn load(image: &ContractSto) -> i64 {
    32 + image.size().div_ceil(64) as i64
}
pub(super) fn ascii_status(keys: &[u8], cells: &[&str]) -> Vec<(u8, Value)> {
    assert_eq!(keys.len(), cells.len());
    keys.iter()
        .zip(cells)
        .filter_map(|(&k, &v)| (!matches!(v, "-" | "∅")).then(|| (k, Value::U8(num(v)))))
        .collect()
}
pub(super) fn index(id: &str) -> usize {
    num::<usize>(id.split_once('-').unwrap().1) - 1
}

// Straight-line fragment accounting. Only operands named by the binding use
// these defaults: U8 scalar copies, pairs, one-byte keys and empty defer.
// Callers supply the branch path, cold loads and larger payload corrections.
#[derive(Default, Clone, Copy)]
pub(super) struct Bill(pub i64, pub i64);
impl Bill {
    pub fn add(&mut self, code: &[u8]) {
        for op in vmwire::rt::bytecode::instructions(code) {
            let i = op.unwrap();
            self.0 += match i.opcode {
                BRL | BRS | BRSL | BRSLN | AND | OR | EQ | NEQ | LT | GT | LE | GE | NOT | ADD
                | SUB | MAX | MIN | INC | DEC => 2,
                BSHL | BSHR | BOR => 3,
                FIN2 | POW | ADDMOD => 6,
                MULSUB => 8,
                MULMOD => 10,
                FIN4 => 18,
                FINPOW3 => 32,
                MUL | DIV | MOD | ITEMSET | APPEND | INSERT | REMOVE => 4,
                MGET | GGET | NEWLIST | NEWMAP => 5,
                CLONE | MERGE | PACKLIST | PACKMAP | PACKTUPLE => 8,
                FIN3 | FINP3 | FINP4 | MPUT | GPUT | CALLSELF | CALLSELFVIEW | CALLSELFPURE => 10,
                CALLUSEVIEW | CALLUSEPURE => 12,
                NTCTL | NTENV | NTFUNC | CALLTHIS | CALLSUPER | CODE_CALL => 16,
                LOG1 | CALLEXTVIEW => 20,
                CALL | CALLEXT => 24,
                ACTENV => 28,
                ACTVIEW => 32,
                ACTION => 48,
                SGET => 64,
                SPUT => 128,
                P0 | P1 | P2 | P3 | PNIL | PTRUE | PFALSE | PU8 | PU16 | PBUF | PBUFL | DUP
                | POP | SWAP | TNIL | TIS | HGROW | HWRITEX | HREADU | GET | GET0 | GET1 | GET2
                | GET3 | ALLOC | PUT | ITEMGET | END | RET | NOP | AST | CU8 | CU16 | CU32
                | CU64 | CU128 | CHOOSE | BYTE | JOIN | CAT | SIZE | LENGTH | JMPSL | JMPS
                | JMPL | ABT | ERR => 1,
                x => panic!("price unbound {x:?}"),
            };
            self.1 += match i.opcode {
                PBUF | PBUFL => i.payload.len().div_ceil(32) as i64,
                EQ | NEQ | DUP | GET | GET0 | GET1 | GET2 | GET3 | PUT => 1,
                HGROW => 2,
                HREADU | HWRITEX => 1,
                GPUT => 34,
                ACTVIEW => {
                    if i.operands[0] == 0x22 {
                        1
                    } else {
                        3
                    }
                }
                NTENV => 8,
                CAT => 2,
                PACKTUPLE | PACKLIST | JOIN | BYTE => 1,
                SWAP | ITEMGET | ACTENV | CHOOSE | CLONE | APPEND => 2,
                ALLOC => 5 * i.operands[0] as i64,
                ACTION => match i.operands[0] {
                    1 => 2,
                    10 | 11 => 3,
                    12 => 5,
                    14 | 19 => 4,
                    _ => panic!("unknown ACTION body"),
                },
                NTCTL => match i.operands[0] {
                    21 => 25,
                    26 | 28 | 29 => 7,
                    81 => 31,
                    _ => 8,
                },
                _ => 0,
            };
        }
    }
    pub fn price(self, s: i64, j: i64) -> Cost {
        [self.0, self.1, s, j]
    }
}
pub(super) fn payment_body(from: Option<Address>, dest: Address, amount: u8) -> Vec<u8> {
    let mut request = Vec::new();
    if let Some(src) = from {
        request.extend(src.as_bytes());
    }
    request.extend(dest.as_bytes());
    request.extend([0xf8, 1, amount]);
    let mut body = Vec::new();
    put_literal(&mut body, &request);
    body.extend(bc![ACTION, if from.is_some() { 14 } else { 1 }, END]);
    body
}
pub(super) fn assert_item(body: &mut Vec<u8>, slot: vmwire::rt::Bytecode, data: &[u8]) {
    body.extend(bc![DUP, slot, ITEMGET]);
    put_literal(body, data);
    body.extend(bc![EQ, AST]);
}
pub(super) fn guard_payer(p: Address) -> Vec<u8> {
    let mut body = bc![ACTENV, 2];
    put_literal(&mut body, p.as_bytes());
    body.extend(bc![EQ, AST]);
    body
}

// Both arms terminate independently. Relative displacements are measured
// after the two-byte BRSL operand.
pub(super) fn branch(mut test: Vec<u8>, yes: Vec<u8>, no: Vec<u8>) -> Vec<u8> {
    test.push(BRSL as u8);
    test.extend(i16::try_from(no.len()).unwrap().to_be_bytes());
    test.extend(no);
    test.extend(yes);
    test
}
impl Bill {
    pub fn path(&mut self, body: &[u8], choices: &[bool]) {
        let mut flags = choices.iter();
        let mut pc = 0;
        while pc < body.len() {
            let ins = vmwire::rt::bytecode::decode_instruction(body, pc).unwrap();
            self.add(&body[pc..ins.end()]);
            pc = ins.end();
            match ins.opcode {
                BRSL => {
                    if *flags.next().expect("predicted branch") {
                        pc += u16::from_be_bytes(ins.operands.try_into().unwrap()) as usize;
                    }
                }
                RET | END | ABT | ERR => break,
                _ => (),
            }
        }
        assert_eq!(flags.len(), 0);
    }
}
pub(super) fn key_trace(rep: &meter::Report) -> Vec<String> {
    let mut events = Vec::new();
    for s in sites(rep, SGET) {
        let key = match s.operands.last().unwrap() {
            Value::U8(k) => *k as char,
            Value::Bytes(bytes) => bytes[0] as char,
            _ => unreachable!(),
        };
        let value = match s.resumed.as_ref().and_then(|v| v.last()) {
            Some(Value::U8(n)) => n.to_string(),
            Some(Value::Nil) => "-".into(),
            _ => continue,
        };
        events.push((s.ordinal, format!("{key}?{value}")));
    }
    for s in sites(rep, SPUT) {
        let [.., k, Value::U8(n)] = s.operands.as_slice() else {
            continue;
        };
        let key = match k {
            Value::U8(k) => *k as char,
            Value::Bytes(bytes) => bytes[0] as char,
            _ => unreachable!(),
        };
        events.push((s.ordinal, format!("{key}={n}")));
    }
    events.sort_by_key(|p| p.0);
    events.into_iter().map(|p| p.1).collect()
}
// A caller stopped at a faulting site has paid the instruction and never
// executes the following continuation.
pub(super) fn through(code: &[u8], op: vmwire::rt::Bytecode) -> &[u8] {
    let last = vmwire::rt::bytecode::instructions(code)
        .map(Result::unwrap)
        .find(|i| i.opcode == op)
        .unwrap()
        .end();
    &code[..last]
}
// When a catalog row selects an auxiliary history, retain independent
// executions under both identifiers. The mapping is explicit in the log.
pub(super) fn projection(primary: Option<&Row>, id: &str, exec: impl Fn()) {
    verify(id, "BLOCK", || {
        if let Some(row) = primary {
            note(format!("selected by {}", row[0]));
        }
        exec();
    });
    if let Some(row) = primary {
        verify(row[0], "BLOCK", || {
            note(format!("history {id}"));
            exec();
        });
    }
}
