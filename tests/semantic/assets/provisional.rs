//! A passive recorder of actual engine overlay accesses. Checkpoints and
//! publications still use the production backend.
use crate::s::*;
use base::corestate::{CoreStateRead, asset_key, balance_key, diamond_key};
use engine::state::*;
use field::{Address, Balance, ChannelId, Decode, DiamondName, Encode, Fold64};
use protocol::mainnet::state::MintStateRead;
use std::sync::{Arc, Mutex};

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
        if matches!(key.first(), Some(0x0b | 0x0d | 0x11)) {
            self.1.lock().unwrap().push(Access {
                op,
                key: key.to_vec(),
                value,
            });
        }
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

fn decode(raw: &[u8]) -> Balance {
    let (b, n) = Balance::decode(raw, ()).unwrap();
    assert_eq!(n, raw.len());
    assert_eq!(b.encode(), raw);
    b
}

type Movement = (usize, Balance);
fn ledger(changes: &[Access], a: Address) -> Vec<Movement> {
    let k = balance_key(&a);
    changes
        .iter()
        .enumerate()
        .filter(|(_, e)| e.op == "set" && e.key == k)
        .map(|(i, e)| (i, decode(e.value.as_ref().unwrap())))
        .collect()
}
fn holdings(b: &Balance) -> Vec<(u64, u64)> {
    b.assets
        .as_list()
        .iter()
        .map(|x| (x.serial.uint(), x.amount.uint()))
        .collect()
}
fn transitions(w: &[Movement]) -> Vec<Vec<(u64, u64)>> {
    let mut v: Vec<_> = w.iter().map(|(_, b)| holdings(b)).collect();
    v.dedup();
    v
}
fn sat(w: &[Movement]) -> Vec<u64> {
    w.iter().map(|(_, b)| b.satoshi.uint()).collect()
}
fn amount(b: &Balance, serial: u64) -> u64 {
    b.asset(Fold64::from(serial).unwrap())
        .map_or(0, |x| x.amount.uint())
}
fn supply(p: &Snap, serial: u64) -> Option<u64> {
    CoreStateRead::wrap(&reader(p))
        .asset(&Fold64::from(serial).unwrap())
        .unwrap()
        .map(|v| v.supply.uint())
}
fn opening(p: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
fn channel(p: &Snap, after: &Snap, side: usize, changes: &[Access]) {
    let [a, b] = ["channel A", "channel B"].map(|n| addr(&account(n)));
    let [wa, wb] = [a, b].map(|k| ledger(changes, k));
    assert_eq!((wa.len(), wb.len()), (1, 1));
    assert!(wa[0].0 < wb[0].0);
    let z = |q: &Balance| q.hacash.to_unit_u128_exact(229).unwrap();
    let unit = 10u128.pow(19);
    let mut debits = vec![];
    for (k, w) in [(a, &wa), (b, &wb)] {
        let initial = z(&opening(p, k));
        assert_eq!(initial, 100 * unit);
        debits.push(initial - z(&w[0].1));
    }
    assert_eq!(debits, [(2 - side as u128) * unit, 1]);
    let total = debits.iter().sum::<u128>();
    assert_eq!(total > u64::MAX as u128, side == 0);
    let key = ChannelId::from([1; 16]);
    let contract = |s: &Snap| MintStateRead::wrap(&reader(s)).channel(&key).unwrap();
    let deposit = |s: &Snap| {
        MintStateRead::wrap(&reader(s))
            .get_mint_total()
            .unwrap()
            .channel_deposit_238
            .uint()
    };
    assert!(contract(p).is_none());
    assert_eq!(deposit(p), 0);
    if side == 1 {
        let c = contract(after).unwrap();
        assert_eq!((c.left_bill.address, c.right_bill.address), (a, b));
        assert_eq!(debits, [z(&c.left_bill.balance), z(&c.right_bill.balance)]);
        assert_eq!(deposit(after), 10_000_000_000);
    } else {
        assert!(contract(after).is_none());
        for k in [a, b] {
            assert_eq!(opening(p, k), opening(after, k))
        }
    }
    note(format!(
        "ordered_debits_229={debits:?} aligned={total} published_deposit_238={}",
        deposit(after)
    ));
}

fn movements(key: &str, side: usize, p: &Snap, after: &Snap, changes: &[Access]) {
    const X: u64 = 1025;
    const Y: u64 = 1026;
    if key == "CHN-009" {
        return channel(p, after, side, changes);
    }
    let [a, b, c, m] = ["MIX A", "MIX B", "MIX C", "MIX M"].map(|n| addr(&account(n)));
    let [wa, wb, wc, wm] = [a, b, c, m].map(|k| ledger(changes, k));
    match key {
        "MIX-004" => {
            assert_eq!(sat(&wa), [0, 0, 0, 3, 0]);
            assert_eq!(sat(&wm), [0, 3, 0]);
            assert_eq!(sat(&wb), [0, 0, 0, 3, 0]);
            assert!(wa[4].0 < wm[1].0 && wm[2].0 < wb[3].0 && wb[4].0 < wc[0].0);
            let z = |q: &Balance| q.hacash.to_zhu_u64_exact().unwrap();
            let spent = [a, b, c].map(|k| opening(p, k));
            let staged = [&wa[4].1, &wb[4].1, &wc[0].1];
            assert_eq!(staged.map(z), [0, 4 + side as u64, 2]);
            assert_eq!(staged.map(|q| q.diamond.uint()), [2, 1, 0]);
            assert_eq!(
                staged.map(|q| holdings(q)),
                [vec![(Y, 3)], vec![(X, 3)], vec![]]
            );
            assert!(
                changes
                    .iter()
                    .filter(|e| e.key[0] == 0x0d)
                    .all(|e| e.op == "get")
            );
            let diff = |f: fn(&Balance) -> u64| {
                spent.iter().map(f).sum::<u64>() as i64
                    - staged.into_iter().map(f).sum::<u64>() as i64
            };
            let residual = [diff(z), diff(|q| amount(q, X)), diff(|q| amount(q, Y))];
            assert_eq!(residual, [1 - side as i64, 1, 0]);
            for k in [a, b, c, m] {
                assert_eq!(opening(p, k), opening(after, k))
            }
            note(format!(
                "staged_M_sat={:?} derived_Z_X_Y_residual={residual:?} diamond_writes=0",
                sat(&wm)
            ));
        }
        "MIX-011" => {
            assert_eq!(holdings(&opening(p, a)), [(X, 3), (Y, 2)]);
            let q = supply(p, Y).unwrap();
            assert_eq!(q, 2);
            let mut wanted = vec![vec![(Y, 2)], vec![(Y, 2), (X, 3)]];
            if side == 0 {
                wanted.splice(0..0, [vec![(X, 3), (Y, 4)], vec![(Y, 4)]]);
            }
            assert_eq!(transitions(&wa), wanted);
            assert!(wb.is_empty());
            let peak = wa.iter().map(|(_, v)| amount(v, Y)).max().unwrap();
            assert_eq!(peak, [4, 2][side]);
            assert_eq!(supply(after, Y), Some(q));
            assert_eq!(holdings(&opening(after, a)), [(Y, 2), (X, 3)]);
            note(format!(
                "Y_peak={peak} supply={q} implied_Y_escrow={} ordered_lists={wanted:?}",
                q as i64 - peak as i64
            ));
        }
        "MIX-015" => {
            assert_eq!(holdings(&opening(p, a)), [(X, 1)]);
            assert_eq!(holdings(&opening(p, b)), [(Y, 1)]);
            for serial in [X, Y] {
                assert_eq!(supply(p, serial), Some(1));
                assert_eq!(supply(after, serial), Some(1));
            }
            let mut wanted = vec![vec![], vec![(Y, 1)]];
            if side == 0 {
                wanted.insert(0, vec![(X, 2)]);
                let first = &changes[wa[0].0 + 1];
                assert_eq!(first.op, "get");
                assert_eq!(first.key, balance_key(&a));
                assert_eq!(first.value.as_ref().unwrap(), &wa[0].1.encode());
            }
            assert_eq!(transitions(&wa), wanted);
            assert_eq!(transitions(&wb), [vec![(Y, 1), (X, 1)], vec![(X, 1)]]);
            assert!(wa.last().unwrap().0 < wb[0].0);
            let mut residual = wa
                .iter()
                .map(|(_, v)| 1 - amount(v, X) as i64)
                .collect::<Vec<_>>();
            residual.push(1 - amount(&wb[0].1, X) as i64);
            residual.dedup();
            assert_eq!(residual, [vec![-1, 1, 0], vec![1, 0]][side]);
            assert_eq!(holdings(&opening(after, a)), [(Y, 1)]);
            assert_eq!(holdings(&opening(after, b)), [(X, 1)]);
            note(format!("A_lists={wanted:?} implied_X_escrow={residual:?}"));
        }
        "MIX-027" => {
            let registry = asset_key(&Fold64::from(X).unwrap());
            let accesses = changes
                .iter()
                .enumerate()
                .filter(|(_, e)| e.key == registry)
                .collect::<Vec<_>>();
            assert_eq!(accesses[0].1.op, "get");
            assert!(accesses[0].1.value.is_none());
            assert!(supply(p, X).is_none());
            let burn = |s: &Snap| {
                MintStateRead::wrap(&reader(s))
                    .get_mint_total()
                    .unwrap()
                    .asset_issue_burn_238
                    .uint()
            };
            let delta = burn(after) - burn(p);
            if side == 0 {
                assert_eq!(accesses.len(), 1);
                assert!(wa.is_empty() && wb.is_empty());
                assert!(
                    changes
                        .iter()
                        .all(|e| e.key[0] != 0x0d && (e.key[0] != 0x11 || e.op == "get"))
                );
                assert!(supply(after, X).is_none());
                assert_eq!(delta, 0);
            } else {
                assert_eq!(accesses[1].1.op, "set");
                assert_eq!(accesses[2].1.op, "get");
                assert_eq!(accesses[1].1.value, accesses[2].1.value);
                assert!(
                    accesses[1].0 < wa[0].0 && wa[0].0 < accesses[2].0 && accesses[2].0 < wa[1].0
                );
                assert_eq!(supply(after, X), Some(6));
                assert_eq!(transitions(&wa), [vec![(X, 6)], vec![], vec![(Y, 1)]]);
                assert_eq!(transitions(&wb), [vec![(Y, 1), (X, 6)], vec![(X, 6)]]);
                let name = DiamondName::from(*b"UWWWWW");
                let owner = |s: &Snap| {
                    MintStateRead::wrap(&reader(s))
                        .diamond(&name)
                        .unwrap()
                        .unwrap()
                };
                let mut diamond = owner(p);
                assert_eq!(diamond.address, b);
                diamond.address = a;
                let deliveries = changes
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.key == diamond_key(&name) && e.op != "get")
                    .collect::<Vec<_>>();
                assert_eq!(deliveries.len(), 1);
                let (i, e) = deliveries[0];
                assert_eq!(e.value.as_ref().unwrap(), &diamond.encode());
                assert_eq!(owner(after), diamond);
                let (j, credited) = wa.last().unwrap();
                assert!(i < *j);
                assert_eq!(credited.diamond.uint(), 1);
                let last_read = &changes[*j + 1];
                assert_eq!(last_read.op, "get");
                assert_eq!(last_read.key, balance_key(&a));
                assert_eq!(last_read.value.as_ref().unwrap(), &credited.encode());
                assert_eq!(opening(after, a), *credited);
                assert_eq!(delta, 80_000_000_000);
            }
            note(format!(
                "X_first_lookup=absent registry_accesses={} A_lists={:?} issue_burn_238={delta}",
                accesses.len(),
                transitions(&wa)
            ));
        }
        _ => panic!("unbound provisional test"),
    }
}

fn run(key: &str, side: usize, rows: &[(&str, &str)], wire: &str) {
    let chn = key == "CHN-009";
    let miner = account(if chn { "channel M" } else { "MIX miner" });
    let chain = Chain::new(addr(&miner));
    let mut builder = chain.parent(1_000_000).fork();
    for &(k, v) in rows {
        builder.set(&hex::decode(k).unwrap(), hex::decode(v).unwrap());
    }
    let parent = builder.freeze().unwrap().0;
    let log = Log::default();
    let local: Snap = Arc::new(Parent(parent.clone(), log.clone()));
    let raw = hex::decode(wire).unwrap();
    let block = chain
        .engine
        .decode_block(sys::Bytes::from_slice(&raw))
        .unwrap();
    assert_eq!(block.bytes().as_ref(), raw.as_slice());
    let result = chain.run(&local, &block);
    let changes = log.lock().unwrap().clone();
    note(format!("source={key} block={side}"));
    for w in &changes {
        note(format!(
            "{} {} {}",
            w.op,
            hex::encode(&w.key),
            w.value.as_ref().map(hex::encode).unwrap_or_default()
        ));
        if w.op == "set" && w.key[0] == 0x0b {
            decode(w.value.as_ref().unwrap());
        }
    }
    let why = match (key, side) {
        ("CHN-009", 0) => Some("overflow"),
        ("MIX-004", 0) => Some("coin settlement"),
        ("MIX-004", 1) => Some("asset <1025> settlement"),
        ("MIX-027", 0) => Some("asset <1025> does not exist"),
        _ => None,
    };
    let finalized = result.as_ref().map(|ok| &ok.snapshot).unwrap_or(&parent);
    movements(key, side, &parent, finalized, &changes);
    if let Some(reason) = why {
        let error = result.err().expect("unexpected publication");
        assert!(error.to_lowercase().contains(reason), "{error}");
        assert_eq!(local.id(), parent.id());
    } else {
        let out = result.unwrap();
        let rec = &out.step.receipts().unwrap().transactions[1];
        let expected = match key {
            "CHN-009" => 0,
            "MIX-011" => [2376, 2304][side],
            "MIX-015" => [2394, 2322][side],
            "MIX-027" => 2430,
            _ => unreachable!(),
        };
        assert_eq!((rec.gas_used, rec.gas_charged), (expected, expected));
    }
    for &(k, v) in rows {
        assert_eq!(
            hex::encode(parent.get(&hex::decode(k).unwrap()).unwrap().unwrap()),
            v
        )
    }
    assert!(!changes.is_empty());
    let ids = if chn {
        ["channel A", "channel B", "channel P", "channel M"]
    } else {
        ["MIX A", "MIX B", "MIX C", "MIX M"]
    };
    for label in ids {
        let key = balance_key(&addr(&account(label)));
        note(format!("{label}={}", hex::encode(key)));
    }
}

#[test]
fn signed_provisional_movements() {
    for &(anchor, rows, wires) in INPUTS {
        for (side, wire) in wires.iter().enumerate() {
            verify(
                &format!("PROVISIONAL.{anchor}.{}", ["left", "right"][side]),
                "BLOCK",
                || run(anchor, side, rows, wire),
            );
        }
    }
    finish();
}

// Primary candidate 0 and its paired sibling 1, as signed by semantic_assets.
// No receipt, staged result, state difference or decision is a fixture input.
type Inputs = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);
#[rustfmt::skip]
const INPUTS:&[Inputs]=&[
    ("CHN-009", &[
        ("0b000fe4838a4357f41f5e3a93f3dc70f43124aa11c3", "fa0101000000"),
        ("0b0015207c793f4637e4506af291eb529c1aa741691a", "f4010c000000"),
        ("0b0034995d11564ab53c33cec59042c5290551dc2498", "fa0101000000"),
        ("0b003ca2081fb800b9c313fe6b04d934c01083d76f63", "fa0101000000"),
        ("0b005234ec86f970d45c9fd9a523b9575cc12aa3dbdf", "fa0101000000"),
        ("0b009e766e4b7160d5cfe25a59531c06f958c8d020b9", "f402020f000000"),
        ("0b00b4deaf6e584d4e1adce469e48e6a2a79ccd20224", "f4020225000000"),
        ("0b00d9f2ac4792cc9a5378cd0d59ab094e19ddcbf360", "f40101000000"),
        ("0b00eb96b3172c1f49afed2df3d04ec859fe84ef6588", "f40101000000"),
        ("5f636f6e73656e7375732e6469616d6f6e645f666f726d", "01"),
    ], &[
        "0100000f4240006553f10073656d616e7469630000000000000000000000000000000000000000000f423f2d3c19ce039568d40f2356feee13c294b0ba10f83b134ed98257274646d5d279000000020000000000000000000000003ca2081fb800b9c313fe6b04d934c01083d76f63f80108000000000000000000000000000000000002006553f09c0034995d11564ab53c33cec59042c5290551dc2498f601010001000201010101010101010101010101010101000fe4838a4357f41f5e3a93f3dc70f43124aa11c3f80102005234ec86f970d45c9fd9a523b9575cc12aa3dbdfe50101000302634a5f9c7670e8ca4925d363460ff95900e92ce343d688a7180f0a34d7473ff365e52f0ab9a8cc60f7d12fc5c3bc0fd64b9c225549c4cf204fb9db74fe4b511261b44e07b6086873ccd9d1396e67286c645a4ef2d21e2625d3b6cd19c2aa555802b2ec04cef74af19af1c07343a8703bdacc14e6716f8ab3bfa18f3df9d626cd3d95fdaaae53ac485fa9d800d96c274f9405a0ed297e281cdecb154181c5735f9323257142c556c24f44c7eafbf2d26cfc702b3d9f00297056a3d8138bbf18101c0348723e5c3e2fb62d9abcaaeb563a480b9e3724452557d59c96e0b4ac2bb707dde37a879ba408bb8c386f42b6bb638072a98f13df53a77f13d590349cc1a1baf47e451f3bab39660703f319e474b1e44fb8705e4d2ccd8044c63b0f278b1ea7cd0000",
        "0100000f4240006553f10073656d616e7469630000000000000000000000000000000000000000000f423f310267fbe1f723df1608367a3b46cd134315b0c32c4d4f432bc59239f112845f000000020000000000000000000000003ca2081fb800b9c313fe6b04d934c01083d76f63f80108000000000000000000000000000000000002006553f0ec0034995d11564ab53c33cec59042c5290551dc2498f601010001000201010101010101010101010101010101000fe4838a4357f41f5e3a93f3dc70f43124aa11c3f80101005234ec86f970d45c9fd9a523b9575cc12aa3dbdfe50101000302634a5f9c7670e8ca4925d363460ff95900e92ce343d688a7180f0a34d7473ff3b2c1846d2f23d236637edc2d7f91024301db6645025622fc377292527f5946a719e404246eacc63984439777ffe1e2764dc2c95ccdd4ec8a350876c169ba4ba002b2ec04cef74af19af1c07343a8703bdacc14e6716f8ab3bfa18f3df9d626cd3ddfda7e5a7f21442281debdf665d2ea3122e2a3af189afa7dff9c36d065a4131668618f23040a77ff6012d798f20c39758d1857d3748667e56da235e59b69f67b0348723e5c3e2fb62d9abcaaeb563a480b9e3724452557d59c96e0b4ac2bb707ddacb672ce70fb7e13d9c8837ffba9a53240c6df448f6fa7306c1e4f6753b1322e72542244e18d0464994e2d7b6e948ca257481af781bce7d43a99ea3e1916cce10000",
    ]),
    ("MIX-004", &[
        ("02", "49575757575700000400000000142a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a0000000000000000000000000000000000000000000000000000000000000000009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("0b0015207c793f4637e4506af291eb529c1aa741691a", "f4010c000000"),
        ("0b00295da2192d4dfae91e4ef0099c5baf85eccd283b", "fa0101000000"),
        ("0b004aea537868c8d2f4f37cd5c91f53bc17ffae4f80", "0000000000"),
        ("0b009a6ad33bf27528b3748fa38f3ff7b0cf850cec01", "0000000101240203"),
        ("0b009e766e4b7160d5cfe25a59531c06f958c8d020b9", "f402020f000000"),
        ("0b00a5fba047df75b15653172994c1650092a09dd39d", "f00107000201240104"),
        ("0b00b4deaf6e584d4e1adce469e48e6a2a79ccd20224", "f4020225000000"),
        ("0b00b682fedc410ebca7099d4171e4e879a897809132", "fa0101000000"),
        ("0b00d9f2ac4792cc9a5378cd0d59ab094e19ddcbf360", "f40101000000"),
        ("0b00eb96b3172c1f49afed2df3d04ec859fe84ef6588", "f40101000000"),
        ("0d495757575757", "01009a6ad33bf27528b3748fa38f3ff7b0cf850cec01000000000000"),
        ("0d545757575757", "0100a5fba047df75b15653172994c1650092a09dd39d000000000000"),
        ("0d595757575757", "0100a5fba047df75b15653172994c1650092a09dd39d000000000000"),
        ("0e000001", "545757575757"),
        ("0e000002", "595757575757"),
        ("0e000004", "495757575757"),
        ("0f495757575757", "49575757575700000400000000142a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a0000000000000000000000000000000000000000000000000000000000000000009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("0f545757575757", "54575757575700000100000000052a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a000000000000000000000000000000000000000000000000000000000000000000a5fba047df75b15653172994c1650092a09dd39df901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("0f595757575757", "595757575757000002000000000a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a000000000000000000000000000000000000000000000000000000000000000000a5fba047df75b15653172994c1650092a09dd39df901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("10009a6ad33bf27528b3748fa38f3ff7b0cf850cec01", "00000006495757575757"),
        ("1000a5fba047df75b15653172994c1650092a09dd39d", "0000000c545757575757595757575757"),
        ("112401", "2401040200a5fba047df75b15653172994c1650092a09dd39d015806546f6b656e58"),
        ("112402", "24020302009a6ad33bf27528b3748fa38f3ff7b0cf850cec01015906546f6b656e59"),
        ("5f636f6e73656e7375732e6469616d6f6e645f666f726d", "01"),
        ("5f6d696e742e746f74616c", "0000040000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000002000000000000002540be4000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ], &[
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f6f86987210616c436b846efbafeb040e78c82911b0fd212fbcba93c1fdc47c6400000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010004001600a5fba047df75b15653172994c1650092a09dd39d070824020307240104010705025457575757575957575757571c0004031f140302d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe007adb4694d5e07dc76ef197445d37ea41273c7e5f0ab2a080f8f849f98ebce54fd011511eacb972871e5ef1c562203343a71e453f6d1a86671f9b843dd6223b8ed0016009a6ad33bf27528b3748fa38f3ff7b0cf850cec0108082401030724020302040600000113011c022014030303020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf341b03e97a048b6e040de4ece8ff5c96ece45c72b28c970a8a34ab6e0a2d131d95d65d91b5be8856190d07a3cb2848e6e8dfe03360151cfe8e55fa2414553d387cb0016004aea537868c8d2f4f37cd5c91f53bc17ffae4f800402020600000113001c0102b29087d50590eded467c10d70c90becf8ed6b127b9969a7eb225344ea8874627a796a0272e48b43cccf2755f2dab3ef393cfa39692bb347cddcdf17c0b80ecca1150615cf857094c7dcf3bee1c89347548cf16e3ba307a6185b871e3b05cb8550413009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f0010500000000000000000000020124010400010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf734286254707f5b83d8dd231ecbc99ce892a48413219bd7b7ad8a847cc8f7ad129a4a6e1b2300a039dec74e5756f75cbff54684fecb2a03b919518ce42903c2551d75863800",
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423faad765020bc065f1433e94a95cac25fc9eb6379f1775b2b02a373ac5b8e42dd900000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010004001600a5fba047df75b15653172994c1650092a09dd39d070824020307240104010705025457575757575957575757571c0004031f140302d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe007adb4694d5e07dc76ef197445d37ea41273c7e5f0ab2a080f8f849f98ebce54fd011511eacb972871e5ef1c562203343a71e453f6d1a86671f9b843dd6223b8ed0016009a6ad33bf27528b3748fa38f3ff7b0cf850cec0108082401030724020302050600000113011c022014030303020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf34169e8e446c351d940704bfbbea42de6b7b434df9894daf292f7f12ac7fdd35728080a5be0a4ef99cca7012078e14cf93657eccdb22dfa33051be23bea248bbe7a0016004aea537868c8d2f4f37cd5c91f53bc17ffae4f800402020600000113001c0102b29087d50590eded467c10d70c90becf8ed6b127b9969a7eb225344ea8874627a796a0272e48b43cccf2755f2dab3ef393cfa39692bb347cddcdf17c0b80ecca1150615cf857094c7dcf3bee1c89347548cf16e3ba307a6185b871e3b05cb8550413009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f0010500000000000000000000020124010400010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf73428627a39f077d28c5b8db44ee7eb4086561b81b315cdc9af63ef6d88d3e7dc8b2038695dca4ca2068e44a7539cad8fa948c2f8c311f0655b81609a4f96d1863cd3523800",
    ]),
    ("MIX-011", &[
        ("0b0015207c793f4637e4506af291eb529c1aa741691a", "f4010c000000"),
        ("0b00295da2192d4dfae91e4ef0099c5baf85eccd283b", "f4020131000000"),
        ("0b004aea537868c8d2f4f37cd5c91f53bc17ffae4f80", "fa0101000000"),
        ("0b009e766e4b7160d5cfe25a59531c06f958c8d020b9", "f402020f000000"),
        ("0b00a5fba047df75b15653172994c1650092a09dd39d", "f00105000002240103240202"),
        ("0b00b4deaf6e584d4e1adce469e48e6a2a79ccd20224", "f4020225000000"),
        ("0b00b682fedc410ebca7099d4171e4e879a897809132", "fa0101000000"),
        ("0b00d9f2ac4792cc9a5378cd0d59ab094e19ddcbf360", "f40101000000"),
        ("0b00eb96b3172c1f49afed2df3d04ec859fe84ef6588", "f40101000000"),
        ("112401", "2401030200a5fba047df75b15653172994c1650092a09dd39d015806546f6b656e58"),
        ("112402", "2402020200a5fba047df75b15653172994c1650092a09dd39d015906546f6b656e59"),
        ("5f636f6e73656e7375732e6469616d6f6e645f666f726d", "01"),
        ("5f6d696e742e746f74616c", "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000002000000000000002540be4000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ], &[
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f5c3ab060c70c1ce2f0267cb5771e75142c90243f25018909ba64fa6495bfc8dd00000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010002001600a5fba047df75b15653172994c1650092a09dd39d0308240202072401031d140502d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe0072f6163c90c545f3751b0282ed3afefbe22645c7b3bec0a7d70157e9bbde111af5e8a518f2b575c59237bf93d2f883ac28f8d996a42deef1f85c050f6039b5d52001600a5fba047df75b15653172994c1650092a09dd39d0307240202082401031e140502d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe0079b691fc95c3d252f076e7708c750b4eea365f98d41767f7982fc3aaf79556fa25105952d30e9b918145367b926519e4e7d8e4ea776aa884bb16bb1ea3547b99d00010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf7342862abbbb18a61fd349173f12fcefd91689c100e1f3262c65f8c4c089b1845be82f3168a159122524d3a5ca41c7836a2f196a3d4c2805d4dae92d5c4e20d309985193800",
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f76dc276ce81fbd0eb6004f4fe46a00df77ed826562c734a8ef8ebb59a8ed1e7e00000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010002001600a5fba047df75b15653172994c1650092a09dd39d02072401031d140502d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe007b1525b35e1fdd82f1cb65e32fb793e32e0249bd47f2a112e3fd8b852a70e1cba6a0a8c828fea5ba1305f7dbb5d3aa0b95e2807a7898b39f7ff6b7285212103f4001600a5fba047df75b15653172994c1650092a09dd39d02082401031e140502d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe007a88657ee7ad24f2302c294c6a53d6521517b58c1c7d5ad11cb00b6a31651fdcd7caecbb3f971e198dc047f6a76bc767248504b52592deb622636728036ea090100010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf7342862537bd29a5022af4ec06a0aab196bd1cb24e54bdbc435024d3135cd5730a155a02fd739f2726a0f92a7d82ef10b7eaa58de43e069ac4bd2109ca9ae86e27e67f13800",
    ]),
    ("MIX-015", &[
        ("0b0015207c793f4637e4506af291eb529c1aa741691a", "f4010c000000"),
        ("0b00295da2192d4dfae91e4ef0099c5baf85eccd283b", "fa0101000000"),
        ("0b004aea537868c8d2f4f37cd5c91f53bc17ffae4f80", "fa0101000000"),
        ("0b009a6ad33bf27528b3748fa38f3ff7b0cf850cec01", "fa0101000001240201"),
        ("0b009e766e4b7160d5cfe25a59531c06f958c8d020b9", "f402020f000000"),
        ("0b00a5fba047df75b15653172994c1650092a09dd39d", "fa0101000001240101"),
        ("0b00b4deaf6e584d4e1adce469e48e6a2a79ccd20224", "f4020225000000"),
        ("0b00b682fedc410ebca7099d4171e4e879a897809132", "fa0101000000"),
        ("0b00d9f2ac4792cc9a5378cd0d59ab094e19ddcbf360", "f40101000000"),
        ("0b00eb96b3172c1f49afed2df3d04ec859fe84ef6588", "f40101000000"),
        ("112401", "2401010200a5fba047df75b15653172994c1650092a09dd39d015806546f6b656e58"),
        ("112402", "24020102009a6ad33bf27528b3748fa38f3ff7b0cf850cec01015906546f6b656e59"),
        ("5f636f6e73656e7375732e6469616d6f6e645f666f726d", "01"),
        ("5f6d696e742e746f74616c", "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000002000000000000002540be4000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ], &[
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f107a84e8e7f70ea1abf14e6dc20074c29d580e2c751c54f2ade6e438776e9a7000000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010002001600a5fba047df75b15653172994c1650092a09dd39d040824010116240102072401020824020102d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe0073f1744e20e7e9ad6f64ec2bb5d60dbe06d961f58b8749c58120d5c8faaafb25b55e950e80421053b30a7edc61564b8f0c8abb91045059bafc6b4ebdd9e7de1700016009a6ad33bf27528b3748fa38f3ff7b0cf850cec01020824010107240201020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf3410e392f0a572550ed6db8c2df9d639db71383f5b43fd4df5e4a14366d347e462121e9070fd3d4b14824a0be6e785dfee49647761dcafc81958aedd3ba50a04c3400010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf73428622d324a5948327404ea41c36566caf71e04359ced466676cffe871e5106eaa32a54c7fdf3ca24c61b27567ac39aa2a4b8bdf118ccabc009d0b2c13d3acaccbe263800",
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423fc76ed80ed7bdab0f3b8e8bb6baa56faeeac2e3e44c20487ead36fa6a8bf58bbe00000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010002001600a5fba047df75b15653172994c1650092a09dd39d02072401010824020102d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe00720463eff0d8bbfad62937cb284bc36488fe8b27feda384981ee4491165dc948a7ca3f2015890d57da97bb9b09a6a1e0316e2b559e13856f6bfa90957c6a4d2370016009a6ad33bf27528b3748fa38f3ff7b0cf850cec01020824010107240201020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf3410e392f0a572550ed6db8c2df9d639db71383f5b43fd4df5e4a14366d347e462121e9070fd3d4b14824a0be6e785dfee49647761dcafc81958aedd3ba50a04c3400010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf7342862f121c8ed6c9067d84b7dfb79d168f63773833a5a4ac8c1224bcae647f7602cfe7f24f3f2aa1c3b70f4d1d48f670ea6d88f027f940cb8b368b33bbd8fb2c6cb413800",
    ]),
    ("MIX-027", &[
        ("02", "555757575757000003000000000f2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a0000000000000000000000000000000000000000000000000000000000000000009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("0b0015207c793f4637e4506af291eb529c1aa741691a", "f4010c000000"),
        ("0b00295da2192d4dfae91e4ef0099c5baf85eccd283b", "fa0101000000"),
        ("0b004aea537868c8d2f4f37cd5c91f53bc17ffae4f80", "fa0101000000"),
        ("0b009a6ad33bf27528b3748fa38f3ff7b0cf850cec01", "fa0101000101240201"),
        ("0b009e766e4b7160d5cfe25a59531c06f958c8d020b9", "f402020f000000"),
        ("0b00a5fba047df75b15653172994c1650092a09dd39d", "fa0101000000"),
        ("0b00b4deaf6e584d4e1adce469e48e6a2a79ccd20224", "f4020225000000"),
        ("0b00b682fedc410ebca7099d4171e4e879a897809132", "fa0101000000"),
        ("0b00d9f2ac4792cc9a5378cd0d59ab094e19ddcbf360", "f40101000000"),
        ("0b00eb96b3172c1f49afed2df3d04ec859fe84ef6588", "f40101000000"),
        ("0d555757575757", "01009a6ad33bf27528b3748fa38f3ff7b0cf850cec01000000000000"),
        ("0e000003", "555757575757"),
        ("0f555757575757", "555757575757000003000000000f2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a0000000000000000000000000000000000000000000000000000000000000000009a6ad33bf27528b3748fa38f3ff7b0cf850cec01f901010000000000000000000a1313131313131313131313131313131313131313131313131313131313131313"),
        ("10009a6ad33bf27528b3748fa38f3ff7b0cf850cec01", "00000006555757575757"),
        ("112402", "24020102009a6ad33bf27528b3748fa38f3ff7b0cf850cec01015906546f6b656e59"),
        ("5f636f6e73656e7375732e6469616d6f6e645f666f726d", "01"),
        ("5f6d696e742e746f74616c", "00000300000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000010000000000000012a05f2000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ], &[
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f44cda18f7c256cb3fc84b2f925cb4b5c9b1f062266cc7487b0dc11c27a69315100000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf401010004001600a5fba047df75b15653172994c1650092a09dd39d0307240106082402010600000102d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe0074e46a1ccb4b77f212aebdbb06a0c6914134f35bf188f4d01a70698f5dacedd440918d0d9a410ea50b5be5fb7dbf31f669e40af06e4103d018e533b4118a553be0016009a6ad33bf27528b3748fa38f3ff7b0cf850cec010308240106072402010501555757575757020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf341736a5a81a36c369a906ecec5ad097d5a19740286d5730e0218201cf8f612b40c7f3f12cef9e0a5916abb68276afc9e3f51397076e2db18444785bd57c52596ff00102401060200a5fba047df75b15653172994c1650092a09dd39d015806546f6b656e58f80108041300a5fba047df75b15653172994c1650092a09dd39d000000000000000000000000010124020100010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf73428622808736f17f04b796f9a22d656edd29ac35512ac1b65876c0c95c1b30dc636ce17510a23554c28d9c98eb337fce23f803dc49f15336c1869772a4d819c80e2b83800",
        "0100000f424000713fb2fe73656d616e7469630000000000000000000000000000000000000000000f423f2b5933624ebf3d88578cccffd995255d93f360e5b12de01b21ab770538a2455c00000002000000000000000000000000b682fedc410ebca7099d4171e4e879a897809132f8010800000000000000000000000000000000000300713faf1800295da2192d4dfae91e4ef0099c5baf85eccd283bf40101000400102401060200a5fba047df75b15653172994c1650092a09dd39d015806546f6b656e58f80108001600a5fba047df75b15653172994c1650092a09dd39d0307240106082402010600000102d4fea97fdd1d2c0996b9d4e1dd093ae4d8e8a74c3c1ed25f482eadb85b6fe0074e46a1ccb4b77f212aebdbb06a0c6914134f35bf188f4d01a70698f5dacedd440918d0d9a410ea50b5be5fb7dbf31f669e40af06e4103d018e533b4118a553be0016009a6ad33bf27528b3748fa38f3ff7b0cf850cec010308240106072402010501555757575757020f695d05b5c5dad1dec1caad47240723aef328a54356c956e7429f7836adf341736a5a81a36c369a906ecec5ad097d5a19740286d5730e0218201cf8f612b40c7f3f12cef9e0a5916abb68276afc9e3f51397076e2db18444785bd57c52596ff041300a5fba047df75b15653172994c1650092a09dd39d000000000000000000000000010124020100010271cb5b49e234603042c3ac3a8cb3de5c1c164d2ce2e3b007a8f30ccbf73428622d9b4d24582e32522b6ea2f49155524b5e27bcbd7cf3a126ae7f7a13234cfd3443e4e2ac9bbc032c7a3d353eaea677feea78434dd0969fbb8e92bea1d95f28f53800",
    ]),
];
