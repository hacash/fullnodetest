use super::*;
use protocol::guard::{Blob, Message};
pub const D: usize = 0;
pub const L: usize = 1;
pub const U: usize = 2;
pub const A: usize = 3;
pub fn ca(b: &Book, i: usize) -> ContractAddress {
    contract_id(b.aa, 11 + i as u32)
}
pub fn addr_of(b: &Book, i: usize) -> Address {
    ca(b, i).to_addr()
}
pub fn table(s: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    s.lines().skip(1).map(|line| line.split('\t').collect())
}
pub fn literal(v: &[u8]) -> Vec<u8> {
    let mut out = op![PBUF, u8::try_from(v.len()).unwrap()];
    out.extend_from_slice(v);
    out
}
pub fn fun(id: u8, code: Vec<u8>) -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, id].into(),
        fncnf: [128].into(),
        pmdf: FuncArgvTypes::from_types(Some(ValueTy::U8), vec![]).unwrap(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(code).unwrap(),
        },
        ..Default::default()
    }
}
pub fn invoke(target: &str, effect: &str, slot: u8, id: u8) -> Vec<u8> {
    let target = match target {
        "This" => 0,
        "Self" => 1,
        "Upper" => 2,
        "Super" => 3,
        "Ext" => 4,
        "Use" => 5,
        "CODE_CALL" => return op![PNIL, CODE_CALL, slot, 0, 0, 0, id],
        _ => unreachable!(),
    };
    let mode = match effect {
        "Edit" => 0,
        "View" => 8,
        "Pure" => 16,
        _ => unreachable!(),
    };
    op![
        PNIL,
        CALL,
        mode + target,
        if target >= 4 { slot } else { 0 },
        0,
        0,
        0,
        id
    ]
}
fn tail(target: &str, effect: &str, slot: u8, id: u8) -> Vec<u8> {
    let mut body = invoke(target, effect, slot, id);
    if target != "CODE_CALL" {
        body.push(RET as u8)
    }
    body
}
fn image(
    b: &Book,
    parents: &[usize],
    libs: &[usize],
    hooks: Vec<ContractAbstCall>,
    funcs: Vec<ContractUserFunc>,
) -> ContractSto {
    let ids =
        |v: &[usize]| ContractAddrListW1::from(v.iter().map(|&i| ca(b, i)).collect()).unwrap();
    ContractSto {
        inherit: ids(parents),
        library: ids(libs),
        abstcalls: ContractAbstCallList::from(hooks).unwrap(),
        userfuncs: ContractUserFuncList::from(funcs).unwrap(),
        ..Default::default()
    }
}
pub struct Images {
    pub model: Option<&'static str>,
    pub init_keys: bool,
    pub hooks: [Vec<ContractAbstCall>; 4],
    pub funcs: [Vec<ContractUserFunc>; 4],
    pub parents: [Vec<usize>; 4],
    pub libraries: [Vec<usize>; 4],
    pub entry: Vec<u8>,
}
impl Images {
    pub fn new(site: &str, probe: Vec<u8>) -> Self {
        let mut out = Self {
            model: None,
            init_keys: false,
            hooks: Default::default(),
            funcs: Default::default(),
            parents: Default::default(),
            libraries: [vec![], vec![], vec![L], vec![L]],
            entry: vec![],
        };
        if matches!(site, "M2" | "M7" | "M8" | "A1" | "A2" | "A5" | "A7") {
            out.parents[A] = vec![U, L];
            out.libraries[A].clear();
        }
        match site {
            "M0" | "S0" => out.entry = probe,
            "M1" | "M2" => {
                out.funcs[if site == "M1" { A } else { U }].push(fun(PROBE, probe));
                out.entry = tail("Ext", "Edit", 1, PROBE)
            }
            "M3" | "M7" | "M8" => {
                out.funcs[L].push(fun(PROBE, probe));
                let (t, e) = match site {
                    "M3" => ("Use", "Edit"),
                    "M7" => ("Use", "View"),
                    _ => ("Ext", "Edit"),
                };
                out.funcs[if site == "M3" { A } else { U }].push(fun(VIA, tail(t, e, 0, PROBE)));
                out.entry = tail("Ext", "Edit", 1, VIA)
            }
            "M4" | "M5" | "M6" | "S1" | "S2" | "S3" | "S4" => {
                out.funcs[L].push(fun(PROBE, probe));
                let (t, e) = match site {
                    "M4" | "S2" => ("Ext", "View"),
                    "M5" | "S3" => ("Use", "Pure"),
                    "S1" => ("Use", "Edit"),
                    _ => ("CODE_CALL", "inherit"),
                };
                out.entry = tail(t, e, if site.starts_with('M') { 2 } else { 0 }, PROBE);
            }
            "A0" | "A1" => out.hooks[if site == "A0" { A } else { U }].push(hook(65, probe)),
            "A2" | "A3" | "A4" | "A5" => {
                let (caller, callee, t, e) = match site {
                    "A2" => (U, L, "Use", "Edit"),
                    "A3" => (A, A, "Self", "View"),
                    "A4" => (A, L, "Use", "Pure"),
                    _ => (U, L, "CODE_CALL", "inherit"),
                };
                out.funcs[callee].push(fun(PROBE, probe));
                out.hooks[caller].push(hook(65, tail(t, e, 0, PROBE)))
            }
            "A6" => out.hooks[A].push(hook(0, probe)),
            "A7" => {
                out.hooks[U].push(hook(50, probe));
                out.hooks[A].push(hook(65, op![PNIL, NTCTL, 1, POP, END]))
            }
            _ => unreachable!(),
        }
        out
    }
}
pub struct Context {
    pub state: Snap,
    pub signed: Tx,
    pub script: Option<Address>,
    pub gate: Gate,
}
pub fn parent(b: &Book) -> Snap {
    fund(&fund(&b.parent(H0 - 1), b.aa, 5000 * ONE), b.bb, 40 * ONE)
}
pub fn assemble(b: &Book, site: &str, images: Images, seed: Snap, sign: bool) -> Context {
    let Images {
        hooks,
        funcs,
        parents,
        libraries,
        entry,
        model,
        init_keys,
    } = images;
    let mut projected = seed.clone();
    let mut init = vec![];
    let mut setup = vec![];
    let mut op = None;
    for (i, (mut f, h)) in funcs.into_iter().zip(hooks).enumerate() {
        // Every address can be resolved and contains distinct, inert code.
        f.push(fun(100 + i as u8, op![P0, RET]));
        if init_keys {
            f.push(fun(91, op![PU8, 113, PU8, 41 + i, SPUT, P0, RET]));
            if site != "A6" || i != A {
                init.push(signed(
                    3,
                    &[&b.a],
                    &[b.aa, addr_of(b, i)],
                    zhu(10000),
                    99,
                    NOW - 111 + i as u64,
                    vec![maincall(tail("Ext", "Edit", 1, 91))],
                ));
            }
        }
        let shape = image(b, &parents[i], &libraries[i], h, f);
        if model.is_some() {
            use hvm::state::{KEY_CONTRACT, KEY_CONTRACT_EDITION, state_key};
            let id = ca(b, i);
            projected = set(&projected, &state_key(KEY_CONTRACT, &id), shape.encode());
            projected = set(
                &projected,
                &state_key(KEY_CONTRACT_EDITION, &id),
                shape.calc_edition().encode(),
            );
        }
        let action = deploy(11 + i as u32, &shape);
        if site == "A6" && i == A {
            op = Some(action)
        } else {
            setup.push(signed(
                3,
                &[&b.a],
                &[],
                zhu(10_000),
                99,
                NOW - 201 + i as u64,
                vec![action],
            ))
        }
    }
    let start = if let Some(reason) = model {
        let msg = failure(b.chain.block(&seed, &setup), reason);
        note(format!(
            "Static setup refused: {msg}. Bound MODEL records for the independent runtime gate. No deployment reachability inferred."
        ));
        setup.clear();
        projected
    } else {
        seed
    };
    setup.extend(init);
    let mut acts = vec![
        Act::Message(Message::new(BytesW1::from(vec![0x61]).unwrap())),
        Act::Blob(Blob::new(BytesW2::from(vec![3, 9, 8, 4]).unwrap())),
    ];
    let mut who = vec![&b.a];
    if sign {
        who.push(&b.b);
        acts.push(require(&[b.bb]))
    }
    let mut script = None;
    let entry_action = if site.starts_with('M') {
        maincall(entry)
    } else if site.starts_with('S') {
        let witness = vmwire::contract::P2SHScriptProve {
            argvkey: BytesW2::from(vec![1]).unwrap(),
            adrlibs: ContractAddrListW1::from(vec![ca(b, L)]).unwrap(),
            codeconf: Default::default(),
            lockbox: BytesW2::from(entry).unwrap(),
            merkels: Default::default(),
            marks: Default::default(),
        };
        let target = vmwire::rt::calc_scriptmh_from_lockbox(
            &witness.adrlibs,
            vmwire::rt::CodeConf::parse(0).unwrap(),
            &witness.lockbox,
            &witness.merkels,
            &mainnet::params::address_policy(),
        )
        .unwrap()
        .address;
        script = Some(target);
        setup.push(signed(
            2,
            &[&b.witness],
            &[],
            zhu(1),
            0,
            NOW - 100,
            vec![pay(target, zhu(5))],
        ));
        acts.push(Act::P2SHScriptProve(witness));
        from(target, zhu(1))
    } else if site == "A6" {
        op.unwrap()
    } else {
        pay(addr_of(b, A), zhu(1))
    };
    let addresses = [b.aa, addr_of(b, A), addr_of(b, L)];
    if site == "A6" {
        acts.push(entry_action)
    } else {
        acts.push(select(1, 1, vec![entry_action, pay(b.cc, zhu(11))]))
    }
    let gate = Gate::new(b.mm, H0, V - 302, V - 2, V);
    let state = gate.bind(
        &b.chain
            .block(&start, &setup)
            .expect("signed authority setup"),
    );
    let signed = signed(3, &who, &addresses, zhu(10_000), 99, NOW - 20, acts);
    Context {
        state,
        signed,
        script,
        gate,
    }
}
impl Context {
    pub fn execute(
        &self,
        b: &Book,
    ) -> (
        Result<engine::receipts::ExecuteProduct, String>,
        meter::Report,
    ) {
        let txs = std::slice::from_ref(&self.signed);
        let r = self
            .gate
            .admit(&b.chain, &self.state, &self.gate.build(b.mm, txs));
        let trace = meter::trace(&b.chain, &self.state, txs, 0);
        note(format!(
            "C/R/S/J={:?}, error={:?}, frames={:?}",
            trace.cost, trace.error, trace.frames
        ));
        assert_eq!(r.is_ok(), trace.error.is_none());
        if let Ok(out) = &r {
            let tx = &out.step.receipts().unwrap().transactions[1];
            assert_eq!(tx.gas_used, trace.used());
            assert_eq!(tx.gas_charged, trace.used() - trace.rebate);
            assert_eq!(
                zbal(&out.snapshot, b.mm),
                zbal(&self.state, b.mm) + 8 * ONE + 10000
            );
        } else {
            assert_eq!(index(&self.state, &self.signed), None)
        }
        (r, trace)
    }
}
