//! Helpers for authenticated setup, independent image assembly and binding.
use super::*;
use vmwire::rt::Bytecode::*;

pub(super) fn image(hooks: Vec<(u8, Vec<u8>)>) -> ContractSto {
    ContractSto {
        abstcalls: ContractAbstCallList::from(
            hooks
                .into_iter()
                .map(|(sel, data)| ContractAbstCall {
                    sign: [sel].into(),
                    code_stuff: CodeStuff {
                        conf: Default::default(),
                        data: BytesW2::from(data).unwrap(),
                    },
                    ..Default::default()
                })
                .collect(),
        )
        .unwrap(),
        ..Default::default()
    }
}
pub(super) fn load(image: &ContractSto) -> u64 {
    32 + (image.size() as u64).div_ceil(64)
}
pub(super) fn literal(b: &[u8]) -> Vec<u8> {
    [bc![PBUF, u8::try_from(b.len()).unwrap()], b.to_vec()].concat()
}
pub(super) fn send(from: Address, to: Address, amount: u64) -> Vec<u8> {
    let body = [from.encode(), to.encode(), zhu(amount).encode()].concat();
    [literal(&body), bc![ACTION, 14]].concat()
}
pub(super) fn intent_id(v: &Value) -> usize {
    let Value::Handle(h) = v else {
        panic!("expected intent handle {v:?}")
    };
    h.downcast_ref::<IntentId>().unwrap().0
}
pub(super) fn ctl(r: &Report, kind: u8) -> impl Iterator<Item = &meter::Site> {
    sites(r, NTCTL as u8).filter_map(move |(f, s)| (f.code[s.pc + 1] == kind).then_some(s))
}

impl World {
    pub(super) fn c(&self, n: u32) -> ContractAddress {
        ContractAddress::calculate(&self.p, &n.into(), &mainnet::params::address_policy()).unwrap()
    }
    pub(super) fn a(&self, n: u32) -> Address {
        self.c(n).to_addr()
    }
    pub(super) fn setup_tx(&self, index: u64, actions: Vec<Act>) -> Tx {
        signed(3, &[&self.n], &[], zhu(FEE), 99, NOW - 400 + index, actions)
    }
    pub(super) fn setup(&self, images: &[ContractSto], extra: &[Tx]) -> Snap {
        self.setup_at(images, extra, H - 1)
    }
    pub(super) fn setup_at(&self, images: &[ContractSto], extra: &[Tx], height: u64) -> Snap {
        let issuer = Chain::new(addr(&account("receivers/setup miner")));
        let start = fund(
            &fund(&issuer.parent(height), self.p, 1_000_000 * HAC),
            addr(&self.n),
            1_000_000 * HAC,
        );
        let txs: Vec<_> = images
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let n = i as u32 + 1;
                let deploy = vmwire::contract::ContractDeploy {
                    protocol_cost: zhu((record.size() as u64 + 64) * 5_000_000),
                    nonce: n.into(),
                    contract: record.clone(),
                    marks: Default::default(),
                    construct_argv: Default::default(),
                };
                signed(
                    3,
                    &[&self.sponsor],
                    &[],
                    zhu(FEE),
                    99,
                    NOW - 1_000 + n as u64,
                    vec![Act::ContractDeploy(deploy)],
                )
            })
            .chain(extra.iter().cloned())
            .collect();
        let head = issuer
            .block(&start, &txs)
            .expect("signed deployment and setup");
        for tx in &txs {
            assert_eq!(
                CoreStateRead::wrap(&reader(&head))
                    .tx_exist(&tx.id())
                    .unwrap()
                    .unwrap()
                    .uint(),
                height
            );
        }
        assert_eq!(zbal(&head, self.chain.miner), 0);
        head
    }
}

pub(super) fn user(
    selector: u8,
    params: Vec<ValueTy>,
    result: Option<ValueTy>,
    data: Vec<u8>,
) -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, selector].into(),
        fncnf: [0x80].into(),
        pmdf: FuncArgvTypes::from_types(result, params).unwrap(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(data).unwrap(),
        },
        ..Default::default()
    }
}
pub(super) fn functions(mut img: ContractSto, methods: Vec<ContractUserFunc>) -> ContractSto {
    img.userfuncs = ContractUserFuncList::from(methods).unwrap();
    img
}
pub(super) fn proof_with(lock: &[u8], libs: &[ContractAddress], witness: u8) -> (Address, Act) {
    let w = P2SHScriptProve {
        argvkey: BytesW2::from(vec![witness]).unwrap(),
        adrlibs: ContractAddrListW1::from(libs.to_vec()).unwrap(),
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
pub(super) fn state_is(head: &Snap, c: ContractAddress, entries: &[(u8, Value)]) {
    let mut map = StatusMap::default();
    for (key, value) in entries {
        map.set_or_remove(vec![*key], value.clone()).unwrap();
    }
    let raw = (!map.is_empty()).then(|| StatusSto::from_status_map(&map).unwrap().encode());
    assert_eq!(
        head.get(&state::state_key(state::KEY_CONTRACT_STATUS, &c))
            .unwrap(),
        raw
    );
}
pub(super) fn address_literal(a: Address) -> Vec<u8> {
    [literal(&a.encode()), bc![CTO, ValueTy::Address]].concat()
}
pub(super) fn item(n: u8) -> Vec<u8> {
    bc![DUP, PU8, n, ITEMGET]
}
/// Extract the single digit in canonical 1..9 HAC encodings.
pub(super) fn digit(index: u8) -> Vec<u8> {
    [item(index), bc![P2, BYTE]].concat()
}
pub(super) fn zero_if_absent() -> Vec<u8> {
    bc![DUP, TNIL, NOT, BRS, 2, POP, P0]
}
pub(super) fn unless_skip(mut test: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    test.extend(bc![NOT, BRS, u8::try_from(body.len()).unwrap()]);
    test.extend(body);
    test
}

pub(super) fn branch(c: Act, y: Act, n: Act) -> Act {
    fn group(a: Act) -> mainnet::AstSelect {
        match a {
            Act::AstSelect(s) => s,
            x => mainnet::AstSelect {
                exe_min: 1,
                exe_max: 1,
                actions: vec![x],
            },
        }
    }
    Act::AstIf(mainnet::AstIf::new(group(c), group(y), group(n)))
}
pub(super) fn packed_put(key: u8, value: u8, op: u8) -> Vec<u8> {
    bc![PU8, key, PU8, value, P2, PACKTUPLE, NTCTL, op, POP]
}
pub(super) fn open_kind(kind: u8, key: u8, value: u8, defer: bool) -> Vec<u8> {
    let mut b = bc![PBUF, 1, kind, NTCTL, 21, NTCTL, 23, POP];
    b.extend(packed_put(key, value, 48));
    if defer {
        b.extend(bc![PNIL, NTCTL, 2, POP]);
    }
    b
}
pub(super) fn when_amount(index: u8, n: u8, body: Vec<u8>) -> Vec<u8> {
    unless_skip([digit(index), bc![PU8, n, EQ]].concat(), body)
}
pub(super) fn proof_fields(frame: &meter::Frame, to: Address, amt: u64) {
    let [Value::Tuple(t)] = frame.initial.as_slice() else {
        panic!("lock args {:?}", frame.initial)
    };
    assert_eq!(
        t.as_slice(),
        [
            Value::Bytes(vec![0xaa]),
            Value::U16(14),
            Value::Address(to),
            Value::Bytes(zhu(amt).encode()),
            Value::Nil
        ]
    );
}

pub(super) fn require_item(index: u8, test: Vec<u8>) -> Vec<u8> {
    [item(index), test, bc![EQ, AST]].concat()
}
pub(super) fn verify_lock(to: Address, amount: u64) -> Vec<u8> {
    [
        require_item(0, literal(&[0xaa])),
        require_item(1, bc![PU16, 0, 14]),
        require_item(2, address_literal(to)),
        require_item(3, literal(&zhu(amount).encode())),
        item(4),
        bc![TNIL, AST],
    ]
    .concat()
}
pub(super) fn inline(to: Address, amount: u64) -> Vec<u8> {
    [
        literal(&[to.encode(), zhu(amount).encode()].concat()),
        bc![ACTION, 1],
    ]
    .concat()
}

pub(super) fn placements(topic: &str, variants: Vec<Row>, mut run: impl FnMut(&Row, bool)) {
    let cases = cases(topic);
    let mut covered = std::collections::HashSet::new();
    for (i, c) in cases.iter().enumerate() {
        verify(c[0], "BLOCK", || {
            let key = c[15].split(',').next().unwrap();
            let focus = variants.iter().find(|r| r[0] == key).unwrap();
            let more = variants
                .iter()
                .skip(i)
                .step_by(cases.len())
                .filter(|r| !cases.iter().any(|c| c[15].starts_with(r[0])));
            for row in std::iter::once(focus).chain(more) {
                if row[0] == key {
                    assert!(row.contains(&c[8]));
                }
                note(row[0]);
                run(row, row[0] == key);
                covered.insert(row[0]);
            }
        });
    }
    finish();
    assert_eq!(covered.len(), variants.len());
}

pub(super) fn edit(
    who: Address,
    rev: u16,
    hooks: Vec<(u8, Vec<u8>)>,
    methods: Vec<ContractUserFunc>,
) -> Act {
    let edit = vmwire::rt::ContractEdit {
        new_revision: rev.into(),
        abstcalls: image(hooks).abstcalls,
        userfuncs: ContractUserFuncList::from(methods).unwrap(),
        ..Default::default()
    };
    Act::ContractUpdate(vmwire::contract::ContractUpdate {
        protocol_cost: zhu(edit.size() as u64 * 5_000_000),
        address: who,
        edit,
        marks: Default::default(),
    })
}
pub(super) fn merge(old: &mut ContractSto, action: &Act) {
    let Act::ContractUpdate(update) = action else {
        panic!("expected edit")
    };
    let packet = &update.edit;
    assert_eq!(old.metas.revision.uint() + 1, packet.new_revision.uint());
    old.metas.revision = packet.new_revision;
    macro_rules! apply {
        ($list:ident,$ty:ident) => {
            let mut entries = old.$list.as_list().to_vec();
            for change in packet.$list.as_list() {
                if let Some(existing) = entries.iter_mut().find(|entry| entry.sign == change.sign) {
                    *existing = change.clone();
                } else {
                    entries.push(change.clone());
                }
            }
            old.$list = $ty::from(entries).unwrap();
        };
    }
    apply!(abstcalls, ContractAbstCallList);
    apply!(userfuncs, ContractUserFuncList);
}
pub(super) fn check_image(head: &Snap, c: ContractAddress, img: &ContractSto) {
    for (key, val) in [
        (state::KEY_CONTRACT, img.encode()),
        (state::KEY_CONTRACT_EDITION, img.calc_edition().encode()),
    ] {
        assert_eq!(head.get(&state::state_key(key, &c)).unwrap(), Some(val));
    }
}
pub(super) fn floor(a: Address, hac: u64) -> Act {
    Act::BalanceFloor(protocol::guard::BalanceFloor::new(
        AddrOrPtr::Addr(a),
        zhu(hac * HAC),
        Default::default(),
        Default::default(),
    ))
}
pub(super) fn main_is(a: Address) -> Vec<u8> {
    [bc![ACTENV, 2], address_literal(a), bc![EQ]].concat()
}
pub(super) fn read_counter(k: u8) -> Vec<u8> {
    [bc![PU8, k, SGET], zero_if_absent()].concat()
}

pub(super) fn u64_literal(value: u64) -> Vec<u8> {
    [literal(&value.to_be_bytes()), bc![CU64]].concat()
}

pub(super) fn sign_check(a: Address) -> Vec<u8> {
    [literal(&a.encode()), bc![ACTVIEW, 9]].concat()
}
pub(super) fn extra_tx(
    w: &World,
    address: Address,
    extra: &[&Account],
    serial: u64,
    actions: Vec<Act>,
) -> Tx {
    let mut keys = vec![&w.sponsor];
    keys.extend(extra);
    let mut all = vec![];
    if !extra.is_empty() {
        let list = extra.iter().map(|a| addr(a)).collect();
        all.push(Act::RequiredSigners(
            protocol::guard::RequiredSigners::create_by_addrs(list).unwrap(),
        ));
    }
    all.extend(actions);
    signed(
        3,
        &keys,
        &[w.p, address],
        zhu(FEE),
        99,
        NOW - 30 + serial,
        all,
    )
}
pub(super) fn singles(code: Vec<u8>) -> Vec<u8> {
    [
        code,
        bc![
            DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, PBUF, 3, 0xf8, 1, 2, EQ, OR, AST
        ],
    ]
    .concat()
}
pub(super) fn when(mut test: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    let [hi, lo] = i16::try_from(body.len()).unwrap().to_be_bytes();
    test.extend(bc![BRSLN, hi, lo]);
    test.extend(body);
    test
}
pub(super) fn write(k: u8, v: u8) -> Vec<u8> {
    bc![PU8, k, PU8, v, SPUT]
}
pub(super) fn reads(t: &Report) -> Vec<(u8, Value)> {
    sites(t, SGET as u8)
        .map(|(_, site)| {
            let k = match site.operands.last().unwrap() {
                Value::U8(k) => *k,
                Value::Bytes(b) if b.len() == 1 => b[0],
                value => panic!("unexpected SGET key {value:?}"),
            };
            (k, reply(site).unwrap().clone())
        })
        .collect()
}
