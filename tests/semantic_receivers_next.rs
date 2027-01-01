//! Receiver postconditions on exact journal tips, plus separate deployments
//! with explicit view functions for images that have no public status reader.
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/observer.rs"]
mod observer;
#[path = "semantic/support.rs"]
mod s;

use base::types::TxProtocol;
use field::{Address, BytesW2, Encode, Fold64};
use s::*;
use serde_json::{Value as Json, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use sys::Account;
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAddress, ContractUserFunc, ContractUserFuncList,
    Value as Scalar, ValueTy,
};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }

#[path = "semantic/receivers/next_intents.rs"]
mod intents;
const H: u64 = 900_000;
const HAC: u64 = 100_000_000;
const FEE: u64 = 10_000;
const VIEW: u8 = 254;
const INT: &[u8] = &[1, 3, 5, 8, 11, 12, 15, 16, 17, 19, 22, 31, 32, 33, 37];
const CBK: &[u8] = &[
    2, 3, 4, 5, 8, 10, 11, 12, 13, 15, 18, 24, 25, 27, 28, 29, 30, 33, 34, 37, 39, 40, 42, 44, 46,
    47, 48, 49, 50, 54, 55, 56,
];
const HOOK: &[u8] = &[9, 12, 18, 26, 27, 30, 32, 41, 42, 45, 47, 49, 50, 52];

type Row = Vec<&'static str>;
type Map = BTreeMap<String, Json>;

fn role(profile: &str, label: &str) -> Account {
    account(&format!("receivers/{profile}/{label}"))
}
fn field(msg: &str, label: &str) -> u64 {
    msg.split_once(label)
        .unwrap()
        .1
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap()
}
fn record(event: &str, msg: Json) {
    note(format!("{event} {msg}"));
}
fn decode(chain: &Chain, b: &Json) -> mainnet::BlockRef {
    let original = chain
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
        .unwrap();
    assert_eq!(hex::encode(original.hash().as_ref()), b["hash"]);
    original
}
fn focal(packet: &Json) -> (usize, &Json) {
    packet["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .find(|(_, b)| b["height"] == H)
        .unwrap()
}

struct Source {
    chain: Chain,
    payer: Account,
    profile: &'static str,
    row: Row,
    tag: &'static str,
    n: u8,
    start: Snap,
    tip: Snap,
    txs: Vec<Tx>,
    original_error: Option<String>,
}
impl Source {
    fn new(row: Row, packet: &Json) -> Self {
        let (tag, no) = row[0].split_once('-').unwrap();
        let n = no.parse().unwrap();
        let profile = match tag {
            "SIG" => "consent",
            "RLY" => "relay",
            "HOOK" => "hooks",
            "INT" => "intent",
            "CBK" if n > 50 => "cbk-capacity",
            "CBK" => "cbk-epochs",
            _ => unreachable!(),
        };
        let payer = role(profile, "P");
        let (pos, b) = focal(packet);
        let wire = input::bytes(&b["wire"]);
        let chain = Chain::new(Address::from(<[u8; 21]>::try_from(&wire[90..111]).unwrap()));
        let original = decode(&chain, b);
        let (start, mut expected) =
            input::restore(&chain, b, original.block().header.prev_hash, None);
        let txs = original.block().txs[1..].to_vec();
        assert!(txs.iter().all(|tx| tx.tx().main() == addr(&payer)));
        assert_eq!(row[8], b["outcome"]);
        record(
            "FOCUS",
            json!({"id":row[0],"pos":pos,"hash":b["hash"],"next":row[13]}),
        );
        let actual = chain.run(&start, &original);
        let original_error = actual.as_ref().err().cloned();
        let tip = if row[8] == "ACCEPT" {
            input::project(b, &mut expected);
            actual.unwrap().snapshot
        } else {
            let why = actual.err().expect("same admission refusal");
            assert!(
                b["error"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("msg: {why:?},"))
            );
            start.clone()
        };
        assert_eq!(publication::materialize(&tip), expected);
        Self {
            chain,
            payer,
            profile,
            row,
            tag,
            n,
            start,
            tip,
            txs,
            original_error,
        }
    }
    fn p(&self) -> Address {
        addr(&self.payer)
    }
    fn role(&self, label: &str) -> Address {
        addr(&role(self.profile, label))
    }
    fn a(&self, n: u32) -> Address {
        ContractAddress::calculate(&self.p(), &n.into(), &mainnet::params::address_policy())
            .unwrap()
            .to_addr()
    }
    fn script(&self) -> Address {
        let addrs: Vec<_> = publication::materialize(&self.start)
            .into_keys()
            .filter(|k| k.starts_with(&[11, 5]))
            .map(|k| Address::from(<[u8; 21]>::try_from(&k[1..]).unwrap()))
            .collect();
        assert_eq!(addrs.len(), 1);
        addrs[0]
    }
    fn queries(&self) -> Vec<Query> {
        use Query::*;
        let a = |n| self.a(n);
        let q = |n, k, v| Status(a(n), k, v);
        let v = |n, k, x| q(n, k, Some(x));
        let coin = |n, x| Coin(a(n), HAC * x);
        let s = |x| Coin(self.script(), HAC * x);
        let f = |x| Coin(self.role("O"), x);
        let m = self.row[10];
        match self.tag {
            "SIG" => {
                let k = match self.row[13].split_once("B.k=").unwrap().1.as_bytes()[0] {
                    b'1' => Some(1),
                    b'2' => Some(2),
                    _ => None,
                };
                vec![
                    f(field(self.row[13], "F=")),
                    Coin(self.role("N"), 9 * HAC),
                    AbsentSigner(self.role("I")),
                    AbsentSigner(self.role("N")),
                    q(1, b'k', k),
                ]
            }
            "RLY" => {
                let yes = m.contains("A.k=1");
                vec![
                    s(field(m, "S=")),
                    coin(4, field(m, "A=")),
                    q(4, b'k', yes.then_some(1)),
                    q(4, b'z', yes.then_some(2)),
                ]
            }
            "HOOK" => match self.n {
                9 => vec![Asset(a(1), 9), q(1, b'k', None)],
                12 | 49 => vec![coin(1, 9)],
                18 => vec![s(9)],
                26 => vec![f(HAC), coin(1, 9), q(1, b'k', None)],
                27 => vec![Asset(a(1), 9), q(1, b'k', None), q(2, b'k', None)],
                30 => vec![f(0)],
                32 => vec![Coin(self.role("I"), 0), f(HAC)],
                41 => vec![s(6), v(1, b'k', 7)],
                42 => vec![s(9), q(1, b'k', None)],
                45 => vec![coin(2, 3), v(2, b'k', 1)],
                47 => vec![coin(3, 3), v(3, b'k', 7)],
                50 => vec![coin(1, 6), coin(2, 3), v(1, b'k', 1), v(2, b'k', 1)],
                52 => vec![coin(2, 0), f(0)],
                _ => unreachable!(),
            },
            "CBK" => match self.n {
                2 | 8 => vec![s(9), q(2, b'k', None)],
                3 => vec![s(6), v(2, b'k', 5)],
                4 => vec![s(8), v(2, b'k', 3)],
                5 => vec![s(4), ExistingK(a(2), 7)],
                10..=13 | 15 => {
                    let mut ask = vec![coin(4, field(m, "B+"))];
                    for (idx, name) in [(3, "A"), (4, "B")] {
                        for k in [b'v', b'd'] {
                            ask.push(v(idx, k, field(m, &format!("{name}.{}=", k as char)) as u8));
                        }
                    }
                    ask.extend([q(1, b'd', None), q(2, b'd', None)]);
                    ask
                }
                18 => vec![coin(2, 6)],
                24 => vec![coin(2, 3)],
                25 | 29 => vec![coin(2, 6), v(1, b'y', 6), v(2, b'z', 7), v(1, b'x', 9)],
                27 | 28 | 30 => vec![
                    f(0),
                    coin(1, 9),
                    coin(2, 0),
                    q(1, b'y', None),
                    q(2, b'z', None),
                    q(1, b'x', None),
                ],
                33 | 34 | 37 | 39 | 40 | 42 => vec![
                    coin(2, field(m, "B+")),
                    v(1, b'x', 4),
                    v(1, b'y', 9),
                    v(2, b'z', field(m, "B.z=") as u8),
                ],
                44 | 47 => vec![coin(2, 8), NoRent(a(2))],
                46 | 48 | 50 => vec![coin(2, 0), coin(1, 9), s(9), NoRent(a(2))],
                49 => vec![s(1), coin(2, 15), NoRent(a(2))],
                54 => vec![coin(1, 1), coin(2, 2), v(2, b'd', 1)],
                55 => vec![coin(1, 1), coin(2, 0), q(2, b'd', None)],
                56 => vec![
                    coin(1, 1),
                    coin(2, 3),
                    coin(19, 1),
                    coin(20, 2),
                    v(2, b'd', 1),
                ],
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    fn probe(&self, tip: &Snap, scope: &str, qs: &[Query], wrong: Option<usize>) {
        let (list, body, pc) = compile(self.p(), qs, wrong);
        let tx = signed(
            3,
            &[&self.payer],
            if list.len() == 1 { &[] } else { &list },
            zhu(FEE),
            99,
            NOW - 3,
            vec![maincall(body.clone())],
        );
        let (shadow, tape) = observer::observe(tip.clone());
        let txs = std::slice::from_ref(&tx);
        let result = self.chain.block(&shadow, txs);
        let diag = meter::trace(&self.chain, tip, txs, 0);
        let frame = diag.frames.first().unwrap();
        let messages: Vec<_> = tape
            .take()
            .into_iter()
            .filter(|event| {
                let Some(k) = event[1].as_str() else {
                    return false;
                };
                event[0] == "read"
                    && ["ce", "cd", "0b"]
                        .iter()
                        .any(|prefix| k.starts_with(prefix))
            })
            .collect();
        let replies: Vec<_> = frame
            .sites
            .iter()
            .map(|site| {
                site.resumed
                    .as_ref()
                    .and_then(|s| s.last())
                    .map(|v| format!("{v:?}"))
            })
            .collect();
        record(
            "GUARD",
            json!({"scope":scope,"queries":qs.iter().map(Query::describe).collect::<Vec<_>>(),
            "wrong":wrong,"pc":frame.stopped_pc,"body":hex::encode(&body),
            "txid":hex::encode(tx.id().as_ref()),"replies":replies,"cost":diag.cost,"reads":messages}),
        );
        assert_eq!(frame.code, body);
        if wrong.is_some() || scope == "missing-export" {
            let error = result.err().expect("false or absent view admitted");
            assert_eq!(error, diag.error.unwrap().msg);
            if scope == "missing-export" {
                assert!(
                    error.contains("CallNotExist(321)") || error.contains("0x000000fe not found"),
                    "{error}"
                );
            } else {
                assert!(error.contains("ThrowAbort(652)"), "{error}");
                assert_eq!(frame.stopped_pc, pc.unwrap());
            }
        } else {
            let child = result.unwrap();
            assert_eq!(frame.stopped_pc, body.len());
            assert!(diag.error.is_none());
            assert_eq!(replies.len(), qs.len());
            assert_ne!(child.id(), tip.id());
        }
    }

    // A clone receives a view through signed deployment. No image or status key
    // is written directly. All original business transaction bytes are reused.
    fn views(&self, setup: &Json, qs: &[Query]) -> Snap {
        let mut targets = BTreeMap::new();
        for query in qs {
            if let Some((target, opcode)) = query.reader() {
                targets.insert(target, opcode);
            }
        }
        let original = decode(&self.chain, setup);
        let deploy = Chain::new(setup_author(&original));
        let (parent, mut original_rows) =
            input::restore(&deploy, setup, original.block().header.prev_hash, None);
        input::project(setup, &mut original_rows);
        let mut txs = original.block().txs[1..].to_vec();
        let mut touched = vec![];
        for (offset, tx) in txs.iter_mut().enumerate() {
            let [Act::ContractDeploy(image)] = tx.tx().actions() else {
                continue;
            };
            let nonce = offset as u32 + 1;
            let Some(op) = targets.remove(&self.a(nonce)) else {
                continue;
            };
            let mut req = image.clone();
            let mut functions = req.contract.userfuncs.as_list().to_vec();
            functions.push(ContractUserFunc {
                sign: [0, 0, 0, VIEW].into(),
                fncnf: [0x80].into(),
                code_stuff: CodeStuff {
                    conf: Default::default(),
                    data: BytesW2::from(bc![op, RET]).unwrap(),
                },
                ..Default::default()
            });
            req.contract.userfuncs = ContractUserFuncList::from(functions).unwrap();
            touched.push(json!([nonce, op]));
            *tx = signed(
                3,
                &[&self.payer],
                &[],
                zhu(FEE),
                99,
                NOW - 1_000 + nonce as u64,
                vec![Act::ContractDeploy(req)],
            );
        }
        assert!(targets.is_empty() && !touched.is_empty());
        let out = deploy.execute(&parent, &txs).unwrap();
        // The original setup transfer can cold-load the augmented image.
        // The originating setup signer, N, pays that resource difference.
        let mut setup_gas_delta = 0i64;
        for (i, tx) in txs.iter().enumerate() {
            if tx.tx().main() == self.role("N") {
                let receipt = &out.step.receipts().unwrap().transactions[i + 1];
                setup_gas_delta +=
                    receipt.gas_charged as i64 - setup["gas"][i + 1][1].as_i64().unwrap();
            }
        }
        let mut augmented = out.snapshot;
        let setup_n = self.role("N");
        let before_n = zbal(&self.start, setup_n);
        if setup_gas_delta != 0 {
            assert_eq!(
                before_n as i64 - zbal(&augmented, setup_n) as i64,
                500 * setup_gas_delta
            );
        }
        let mut bridge = vec![];
        let opening = publication::materialize(&self.start);
        assert!(original_rows.keys().all(|key| opening.contains_key(key)));
        for (key, v) in &opening {
            if original_rows.get(key) != Some(v) {
                // Only the same balance fixture that joined setup and H is allowed.
                assert_eq!(key[0], 11);
                let owner = Address::from(<[u8; 21]>::try_from(&key[1..]).unwrap());
                let coins = zbal(&self.start, owner);
                augmented = fund(&augmented, owner, coins);
                assert_eq!(augmented.get(key).unwrap().as_ref(), Some(v));
                bridge.push(json!([hex::encode(key), coins]));
            }
        }
        record(
            "VIEWS",
            json!({"setup":setup["hash"],"methods":touched,"funding":bridge,"setup_gas_delta":setup_gas_delta}),
        );
        let trial = self.chain.block(&augmented, &self.txs);
        let child = if self.row[8] == "ACCEPT" {
            trial.unwrap()
        } else {
            let stop = trial.err().expect("changed focal refusal");
            assert_eq!(Some(stop), self.original_error);
            augmented
        };
        assert_eq!(
            zbal(&self.tip, setup_n) as i64 - zbal(&child, setup_n) as i64,
            500 * setup_gas_delta
        );
        let business = |snap: &Snap| {
            let mut m = publication::materialize(snap);
            m.retain(|k, _| {
                matches!(k[0], 11 | 17 | 205 | 206)
                    && *k != base::corestate::balance_key(&self.p())
                    && (setup_gas_delta == 0 || *k != base::corestate::balance_key(&setup_n))
            });
            m
        };
        assert_eq!(business(&self.tip), business(&child));
        child
    }
}

fn setup_author(original: &mainnet::BlockRef) -> Address {
    Address::from(<[u8; 21]>::try_from(&original.bytes()[90..111]).unwrap())
}

#[derive(Clone, Copy)]
enum Query {
    Coin(Address, u64),
    Asset(Address, u64),
    AbsentSigner(Address),
    Status(Address, u8, Option<u8>),
    ExistingK(Address, u8),
    NoRent(Address),
}
impl Query {
    fn reader(&self) -> Option<(Address, u8)> {
        match *self {
            Self::Status(a, ..) => Some((a, SGET as u8)),
            Self::NoRent(a) => Some((a, SLOAD as u8)),
            _ => None,
        }
    }
    fn describe(&self) -> Json {
        let h = |a: Address| hex::encode(a.as_ref());
        match *self {
            Self::Coin(a, n) => json!(["coin", h(a), n]),
            Self::Asset(a, n) => json!(["asset", h(a), n]),
            Self::AbsentSigner(a) => json!(["unsigned", h(a)]),
            Self::Status(a, k, v) => json!(["status", h(a), k, v]),
            Self::ExistingK(a, v) => json!(["existing", h(a), 107, v]),
            Self::NoRent(a) => json!(["storage", h(a), 114, null]),
        }
    }
}

fn compile(
    p: Address,
    queries: &[Query],
    wrong: Option<usize>,
) -> (Vec<Address>, Vec<u8>, Option<usize>) {
    let mut code = vec![];
    let mut list = vec![p];
    let mut failed = None;
    for (idx, query) in queries.iter().enumerate() {
        use Query::*;
        let flip = wrong == Some(idx);
        match *query {
            Coin(a, n) | Asset(a, n) => {
                let mut key = a.encode();
                key.extend(
                    Fold64::from(if matches!(query, Coin(..)) { 1 } else { 1025 })
                        .unwrap()
                        .encode(),
                );
                code.extend(bc![PBUF, key.len()]);
                code.extend(key);
                code.extend(bc![ACTVIEW, 3, DUP, TIS, ValueTy::U64, AST, PBUF, 8]);
                code.extend((n ^ u64::from(flip)).to_be_bytes());
                code.extend(bc![CU64, EQ]);
            }
            AbsentSigner(a) => {
                code.extend(bc![PBUF, 21]);
                code.extend(a.encode());
                code.extend(bc![ACTVIEW, 9]);
                if !flip {
                    code.push(NOT as u8);
                }
            }
            Status(a, ..) | ExistingK(a, ..) | NoRent(a) => {
                if !list.contains(&a) {
                    list.push(a);
                }
                let i = list.iter().position(|v| *v == a).unwrap();
                let (selector, want) = match *query {
                    ExistingK(_, v) => {
                        code.push(PNIL as u8);
                        (1, Some(v))
                    }
                    Status(_, key, want) => {
                        code.extend(bc![PU8, key]);
                        (VIEW, want)
                    }
                    NoRent(_) => {
                        code.extend(bc![PU8, b'r']);
                        (VIEW, None)
                    }
                    _ => unreachable!(),
                };
                code.extend(bc![CALLEXTVIEW, i, 0, 0, 0, selector]);
                if let Some(n) = want {
                    code.extend(bc![DUP, TIS, ValueTy::U8, AST, PU8, n ^ u8::from(flip), EQ]);
                } else {
                    code.push(TNIL as u8);
                    if flip {
                        code.push(NOT as u8);
                    }
                }
            }
        }
        code.push(AST as u8);
        if flip {
            failed = Some(code.len());
        }
    }
    code.push(END as u8);
    (list, code, failed)
}

fn main_session(source: &Source, packet: &Json, setups: &Map, packets: &Map) {
    if source.tag == "INT" {
        intents::execute(source);
        return;
    }
    let qs = source.queries();
    let public: Vec<_> = qs
        .iter()
        .copied()
        .filter(|q| q.reader().is_none())
        .collect();
    assert!(!public.is_empty());
    source.probe(&source.tip, "exact", &public, None);
    for i in 0..public.len() {
        source.probe(&source.tip, "exact", &public, Some(i));
    }
    let changed: Vec<_> = qs
        .iter()
        .copied()
        .filter(|q| q.reader().is_some())
        .collect();
    if !changed.is_empty() {
        source.probe(&source.tip, "missing-export", &changed[..1], None);
        let setup = &setups[&focal(packet).1["wire"].as_str().unwrap()[22..86]];
        let observed = source.views(setup, &qs);
        source.probe(&observed, "with-view", &qs, None);
        for i in public.len()..qs.len() {
            source.probe(&observed, "with-view", &qs, Some(i));
        }
    }
    if source.tag == "CBK" {
        intents::cbk(source, packets);
    }
}

#[test]
fn receiver_continuations() {
    let Some(path) = std::env::var_os("SEMANTIC_JOURNALS") else {
        verify("SAMPLE.RECEIVERS_NEXT", "BLOCK", || {
            let who = account("receivers/sample");
            let chain = Chain::new(addr(&account("receivers/sample/miner")));
            let p = fund(&chain.parent(H), addr(&who), HAC);
            let target = addr(&account("receivers/sample/recipient"));
            let tx = signed(
                3,
                &[&who],
                &[],
                zhu(FEE),
                99,
                NOW - 12,
                vec![Act::TransferHacTo(protocol::transfer::TransferHacTo::new(
                    target.into(),
                    zhu(7),
                ))],
            );
            let next = chain.block(&p, &[tx]).unwrap();
            for bad in [None, Some(0)] {
                let (_, body, _) = compile(addr(&who), &[Query::Coin(target, 7)], bad);
                let tx = signed(
                    3,
                    &[&who],
                    &[],
                    zhu(FEE),
                    99,
                    NOW - 10,
                    vec![maincall(body)],
                );
                let result = chain.block(&next, &[tx]);
                if bad.is_some() {
                    assert!(result.err().unwrap().contains("ThrowAbort"));
                } else {
                    assert_eq!(zbal(&result.unwrap(), target), 7);
                }
            }
        });
        finish();
        return;
    };
    let rows: Vec<_> = ["SIG", "RLY", "CBK", "HOOK", "INT"]
        .into_iter()
        .flat_map(cases)
        .filter(|r| {
            let (tag, n) = r[0].split_once('-').unwrap();
            let n = n.parse::<u8>().unwrap();
            match tag {
                "CBK" => CBK.contains(&n),
                "HOOK" => HOOK.contains(&n),
                "INT" => INT.contains(&n),
                _ => true,
            }
        })
        .collect();
    assert_eq!(rows.len(), 195);
    let ids: BTreeSet<_> = rows
        .iter()
        .map(|r| r[0])
        .chain(["CBK-001", "CBK-026"])
        .collect();
    let mut packets = Map::new();
    let mut setups = Map::new();
    input::read(Path::new(&path), |packet| {
        let id = packet["id"].as_str().unwrap();
        if ids.contains(id) {
            for b in packet["blocks"].as_array().unwrap() {
                if b["height"] == H - 1 {
                    setups.insert(b["hash"].as_str().unwrap().to_owned(), b.clone());
                }
            }
            assert!(packets.insert(id.to_owned(), packet).is_none());
        }
    });
    assert_eq!(packets.len(), ids.len());
    for row in rows {
        let k = row[0];
        verify(&format!("RNEXT.{k}"), "BLOCK", || {
            let file = &packets[k];
            let source = Source::new(row, file);
            main_session(&source, file, &setups, &packets);
        });
    }
    finish();
}
