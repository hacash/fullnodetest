//! Contract images are assembled independently from the case descriptions.
//! A four-byte selector below 256 always has three leading zeroes.
use super::*;

pub(super) fn user(
    selector: u8,
    external: bool,
    args: bool,
    boolean: bool,
    data: Vec<u8>,
) -> ContractUserFunc {
    let pmdf = FuncArgvTypes::from_types(
        Some(if boolean { ValueTy::Bool } else { ValueTy::U8 }),
        if args { vec![ValueTy::U8] } else { vec![] },
    )
    .unwrap();
    ContractUserFunc {
        sign: [0, 0, 0, selector].into(),
        fncnf: [if external { 0x80 } else { 0 }].into(),
        pmdf,
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(data).unwrap(),
        },
        ..Default::default()
    }
}

pub(super) fn u(selector: u8, external: bool, data: Vec<u8>) -> ContractUserFunc {
    user(selector, external, true, false, data)
}
pub(super) fn vote(selector: u8, data: Vec<u8>) -> ContractUserFunc {
    user(selector, true, true, true, data)
}
pub(super) fn no_args(selector: u8, data: Vec<u8>) -> ContractUserFunc {
    user(selector, true, false, false, data)
}

pub(super) fn hook(selector: u8, data: Vec<u8>) -> ContractAbstCall {
    ContractAbstCall {
        sign: [selector].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(data).unwrap(),
        },
        ..Default::default()
    }
}

pub(super) fn image(
    parents: &[ContractAddress],
    libs: &[ContractAddress],
    hooks: Vec<ContractAbstCall>,
    funcs: Vec<ContractUserFunc>,
) -> ContractSto {
    ContractSto {
        inherit: ContractAddrListW1::from(parents.to_vec()).unwrap(),
        library: ContractAddrListW1::from(libs.to_vec()).unwrap(),
        abstcalls: ContractAbstCallList::from(hooks).unwrap(),
        userfuncs: ContractUserFuncList::from(funcs).unwrap(),
        ..Default::default()
    }
}

pub(super) fn packet(
    revision: u16,
    hooks: Vec<ContractAbstCall>,
    funcs: Vec<ContractUserFunc>,
) -> ContractEdit {
    ContractEdit {
        new_revision: revision.into(),
        abstcalls: ContractAbstCallList::from(hooks).unwrap(),
        userfuncs: ContractUserFuncList::from(funcs).unwrap(),
        ..Default::default()
    }
}

// All edit packets used here replace or append named functions. Build the
// expected record directly without invoking either runtime's edit algorithm.
pub(super) fn edited(old: &ContractSto, edit: &ContractEdit) -> ContractSto {
    let mut merged = old.clone();
    merged.metas.revision = edit.new_revision;
    macro_rules! merge {
        ($field:ident, $ty:ident) => {{
            let mut records = old.$field.as_list().to_vec();
            for item in edit.$field.as_list() {
                if let Some(index) = records.iter().position(|x| x.sign == item.sign) {
                    records[index] = item.clone();
                } else {
                    records.push(item.clone());
                }
            }
            merged.$field = $ty::from(records).unwrap();
        }};
    }
    merge!(userfuncs, ContractUserFuncList);
    merge!(abstcalls, ContractAbstCallList);
    merged
}

pub(super) fn update(who: ContractAddress, edit: ContractEdit) -> Action {
    Action::ContractUpdate(vmwire::contract::ContractUpdate {
        protocol_cost: Amount::zhu(edit.size() as u64 * 5_000_000),
        address: who.to_addr(),
        marks: Default::default(),
        edit,
    })
}

pub(super) fn script(body: Vec<u8>, libs: &[ContractAddress], witness: u8) -> (Address, Action) {
    let req = vmwire::contract::P2SHScriptProve {
        argvkey: BytesW2::from(vec![witness]).unwrap(),
        adrlibs: ContractAddrListW1::from(libs.to_vec()).unwrap(),
        codeconf: Default::default(),
        lockbox: BytesW2::from(body).unwrap(),
        merkels: Default::default(),
        marks: Default::default(),
    };
    let who = vmwire::rt::calc_scriptmh_from_lockbox(
        &req.adrlibs,
        CodeConf::parse(0).unwrap(),
        &req.lockbox,
        &req.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    assert_eq!(who.version(), 5);
    (who, Action::P2SHScriptProve(req))
}

pub(super) fn put_literal(buf: &mut Vec<u8>, data: &[u8]) {
    buf.extend(bc![PBUF, u8::try_from(data.len()).unwrap()]);
    buf.extend(data);
}
pub(super) fn threshold(buf: &mut Vec<u8>, p: Address, value: u64, skip: u8) {
    let start = buf.len();
    buf.extend(bc![PBUF, 22]);
    buf.extend(p.as_bytes());
    buf.extend(bc![1, ACTVIEW, 3]);
    put_literal(buf, &value.to_be_bytes());
    buf.extend(bc![CU64, LT, BRS, skip]);
    assert_eq!(buf.len() - start, 40);
}
pub(super) fn peek() -> Vec<u8> {
    bc![P1, SGET, PU8, 10, MUL, P2, SGET, ADD, RET]
}
pub(super) fn counters() -> ContractAbstCall {
    hook(0, bc![P1, P0, SPUT, P2, P0, SPUT, P3, P0, SPUT, END])
}
pub(super) fn dispatch(selector: u8) -> Action {
    main_raw(bc![P1, CALLEXT, 1, 0, 0, 0, selector, RET])
}
pub(super) fn pay(from: Address, to: Address, amount: u64) -> Action {
    Action::TransferHacFromTo(protocol::transfer::TransferHacFromTo::new(
        field::AddrOrPtr::Addr(from),
        field::AddrOrPtr::Addr(to),
        Amount::mei(amount),
    ))
}
pub(super) fn fallback(f: &Fixture) -> Action {
    Action::TransferHacTo(protocol::transfer::TransferHacTo::new(
        field::AddrOrPtr::Addr(addr(&f.other)),
        zhu(1),
    ))
}
pub(super) fn ir_main(body: Vec<u8>) -> Action {
    let Action::ContractMainCall(mut m) = main_raw(body) else {
        unreachable!()
    };
    m.codeconf = 1.into();
    Action::ContractMainCall(m)
}
pub(super) fn ir_hook(selector: u8, body: Vec<u8>) -> ContractAbstCall {
    let mut h = hook(selector, body);
    h.code_stuff.conf = 1.into();
    h
}
pub(super) fn untyped(selector: u8, body: Vec<u8>, ir: bool) -> ContractUserFunc {
    let mut f = no_args(selector, body);
    f.pmdf = FuncArgvTypes::default();
    f.code_stuff.conf = u8::from(ir).into();
    f
}
pub(super) fn ir_script(body: Vec<u8>, libs: &[ContractAddress]) -> (Address, Action) {
    let (_, Action::P2SHScriptProve(mut req)) = script(body, libs, 0xaa) else {
        unreachable!()
    };
    req.codeconf = 1.into();
    let who = vmwire::rt::calc_scriptmh_from_lockbox(
        &req.adrlibs,
        CodeConf::parse(1).unwrap(),
        &req.lockbox,
        &req.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    (who, Action::P2SHScriptProve(req))
}
pub(super) fn prepare(
    body: &[u8],
    entry: vmwire::rt::verify::VerifyEntryStack,
) -> Result<Vec<u8>, String> {
    let pkg = CodeStuff {
        conf: 1.into(),
        data: BytesW2::from(body.to_vec()).unwrap(),
    };
    hvm::contract::FnObj::prepare_with_entry(
        0,
        pkg.try_into().unwrap(),
        None,
        &vmwire::rt::SpaceCap::new(900_000),
        entry,
        &mut |_, _| Ok(()),
    )
    .and_then(|obj| obj.exec_bytecodes_with_entry(entry))
    .map(|v| v.as_ref().clone())
    .map_err(|e| e.to_string())
}
pub(super) fn replace_slots(
    rows: &[(u8, ContractAddress)],
) -> vmwire::rt::ContractAddrReplaceAtList {
    vmwire::rt::ContractAddrReplaceAtList::from(
        rows.iter()
            .map(|&(idx, addr)| vmwire::rt::ContractAddrReplaceAt {
                idx: idx.into(),
                addr,
            })
            .collect::<Vec<_>>(),
    )
    .unwrap()
}
pub(super) fn install(n: u32, record: &ContractSto, input: Vec<u8>) -> Action {
    Action::ContractDeploy(vmwire::contract::ContractDeploy {
        nonce: n.into(),
        protocol_cost: zhu((record.size() as u64 + 64) * 5_000_000),
        marks: Default::default(),
        contract: record.clone(),
        construct_argv: BytesW2::from(input).unwrap(),
    })
}
pub(super) fn typed(
    n: u8,
    external: bool,
    inputs: &[ValueTy],
    output: Option<ValueTy>,
    body: Vec<u8>,
) -> ContractUserFunc {
    let mut t = no_args(n, body);
    t.fncnf = [if external { 128 } else { 0 }].into();
    t.pmdf = FuncArgvTypes::from_types(output, inputs.to_vec()).unwrap();
    t
}
