use super::*;
use field::BytesW2;
use field::{Fixed1, Fixed2, Fixed3, Fixed4, Uint1, Uint2, Uint8};
use std::sync::Arc;
use vmwire::rt::{CodeStuff, CodeType, FuncArgvTypes, ItrErrCode, SpaceCap, ValueTy};
fn sto() -> ContractSto {
    ContractSto {
        metas: ContractMeta {
            vrsn: Fixed1::default(),
            revision: Uint2::from(0),
            mark: Fixed3::default(),
            mext: Fixed4::default(),
        },
        inherit: ContractAddrListW1::from(vec![]).unwrap(),
        library: ContractAddrListW1::from(vec![]).unwrap(),
        abstcalls: ContractAbstCallList::from(vec![]).unwrap(),
        userfuncs: ContractUserFuncList::from(vec![]).unwrap(),
        calcfuncs: ContractCalcFuncList::from(vec![]).unwrap(),
        morextend: Uint8::from(0u64),
    }
}

fn user_func() -> ContractUserFunc {
    ContractUserFunc {
        sign: Fixed4::from([0x11, 0x22, 0x33, 0x44]),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]),
        pmdf: FuncArgvTypes::from_types(Some(ValueTy::U64), vec![ValueTy::U64]).unwrap(),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(vec![0x24, 0xee]).unwrap(), // P0; END
        },
    }
}

/// IRNode function bodies load with their raw payload preserved, the
/// pre-verified compiled bytecode cached, and `exec_bytecodes` returns
/// the same cached buffer on repeated calls.
#[test]
fn irnode_load_keeps_raw_and_caches_compiled() {
    let cap = SpaceCap::new(0);
    let mut s = sto();
    let mut f = user_func();
    // Raw IR: CU8(P0), END -> compiled [P0, CU8, POP, END].
    f.code_stuff = CodeStuff {
        conf: Uint1::from(CodeType::IRNode as u8),
        data: BytesW2::from(vec![0x30, 0x24, 0xef]).unwrap(),
    };
    s.userfuncs.push(f).unwrap();
    let obj = load_contract(&s, &cap).unwrap();
    let fnobj = lookup_user(&obj, [0x11, 0x22, 0x33, 0x44]).unwrap();
    assert_eq!(fnobj.ctype, CodeType::IRNode);
    assert_eq!(fnobj.codes.as_slice(), &[0x30, 0x24, 0xef]);
    let a = fnobj.exec_bytecodes().unwrap();
    assert_eq!(a.as_slice(), &[0x24, 0x30, 0x42, 0xef]);
    let b = fnobj.exec_bytecodes().unwrap();
    assert!(Arc::ptr_eq(&a, &b), "compiled cache must be reused");

    // Malformed IR rejects through the IR parser at admission/load.
    let mut bad = sto();
    let mut f = user_func();
    f.code_stuff = CodeStuff {
        conf: Uint1::from(CodeType::IRNode as u8),
        data: BytesW2::from(vec![0x01]).unwrap(),
    };
    bad.userfuncs.push(f).unwrap();
    let e = load_contract(&bad, &cap).unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstInvalid);
}

/// HALT ecall kernel body (a0 = 0, a1 = 0, a7 = 0, ecall).
const KERNEL_CODE: [u8; 16] = [
    0x13, 0x05, 0, 0, 0x93, 0x05, 0, 0, 0x93, 0x08, 0, 0, 0x73, 0, 0, 0,
];

fn calc_user(input_max: u16, output_max: u16) -> ContractUserFunc {
    let c = vmwire::rt::calc::pack_code(
        &SpaceCap::new(0),
        vmwire::rt::calc::CALC_PROFILE_RV64IM,
        64,
        vmwire::rt::calc::CALC_CODE_BASE as u32,
        input_max,
        output_max,
        KERNEL_CODE.to_vec(),
    )
    .expect("test container must pack");
    ContractUserFunc {
        sign: Fixed4::from([1, 2, 3, 4]),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]),
        pmdf: FuncArgvTypes::from_types(Some(ValueTy::Bytes), vec![ValueTy::Bytes]).unwrap(),
        code_stuff: CodeStuff {
            conf: Uint1::from(CodeType::RV64IM as u8),
            data: BytesW2::from(c.encode().unwrap()).unwrap(),
        },
    }
}

#[test]
fn rv64im_user_func_checks_and_loads() {
    let cap = SpaceCap::new(0);
    let mut s = sto();
    let f = calc_user(16, 16);
    let sign = f.sign.into_array();
    s.userfuncs.push(f).unwrap();
    check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap();

    let obj = load_contract(&s, &cap).unwrap();
    let fnobj = lookup_user(&obj, sign).unwrap();
    assert!(fnobj.is_rv64im());
    let attached = fnobj.rv64im_fn().expect("calc object attached");
    assert_eq!(attached.mem_kib(), 64);
    assert_eq!(attached.output_max(), 16);
    let e = fnobj.exec_bytecodes().unwrap_err();
    assert_eq!(e.0, ItrErrCode::CodeTypeError);
}

#[test]
fn rv64im_cap_and_pmdf_rules() {
    let cap = SpaceCap::new(0);

    let mut s = sto();
    let mut f = calc_user(16, 16);
    f.fncnf = Fixed1::from([FN_CONF_EXTERNAL]);
    s.userfuncs.push(f).unwrap();
    let e = check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap_err();
    assert!(e.1.contains("calc function cannot be external"), "{e:?}");
    let e = load_contract(&s, &cap).unwrap_err();
    assert!(e.1.contains("calc function cannot be external"), "{e:?}");

    let mut s = sto();
    s.userfuncs.push(calc_user(16, 4096)).unwrap();
    let e = check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap_err();
    assert!(e.1.contains("output_max exceeds HVM value_size"), "{e:?}");
    let e = load_contract(&s, &cap).unwrap_err();
    assert!(e.1.contains("output_max exceeds HVM value_size"), "{e:?}");

    let mut s = sto();
    s.userfuncs.push(calc_user(6000, 16)).unwrap();
    let e = check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap_err();
    assert!(e.1.contains("call_data_size"), "{e:?}");

    let mut s = sto();
    let mut f = calc_user(16, 16);
    f.pmdf = FuncArgvTypes::from_types(Some(ValueTy::U64), vec![ValueTy::U64]).unwrap();
    s.userfuncs.push(f).unwrap();
    let e = check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap_err();
    assert!(e.1.contains("calc pmdf"), "{e:?}");
}

#[test]
fn rv64im_abstcall_is_rejected() {
    let cap = SpaceCap::new(0);
    let mut s = sto();
    s.abstcalls
        .push(ContractAbstCall {
            sign: Fixed1::from([AbstCall::Construct.as_u8()]),
            mark: Fixed2::default(),
            fncnf: Fixed1::default(),
            code_stuff: CodeStuff {
                conf: Uint1::from(CodeType::RV64IM as u8),
                data: BytesW2::from(vec![0xee]).unwrap(),
            },
        })
        .unwrap();
    let e = check_content(
        &s,
        100,
        &cap,
        &vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::CodeTypeError);
    assert!(
        e.1.contains("calc code type is only valid on contract user functions"),
        "{e:?}"
    );
}

#[test]
fn verification_only_allocates_executable_code_for_ir() {
    use std::borrow::Cow;
    use vmwire::rt::verify::VerifyEntryStack::Empty;
    let cap = SpaceCap::new(0);
    let mut check = |_, _| Ok(());
    let raw = [0x24, 0xee];
    let bytes =
        admission::convert_and_verify(&cap, CodeType::Bytecode, &raw, Empty, &mut check).unwrap();
    assert!(matches!(bytes, Cow::Borrowed(_)));
    assert_eq!(bytes.as_ptr(), raw.as_ptr());
    let ir = [0x30, 0x24, 0xef];
    let bytes =
        admission::convert_and_verify(&cap, CodeType::IRNode, &ir, Empty, &mut check).unwrap();
    assert!(matches!(bytes, Cow::Owned(_)));
    assert_eq!(bytes.as_ref(), &[0x24, 0x30, 0x42, 0xef]);
}
