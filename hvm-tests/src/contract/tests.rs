use super::*;
use crate::rt::{
    AbstCall, CodeStuff, ContractEdit, ContractUserFunc, ContractUserFuncList, ItrErrCode,
    SpaceCap, FN_CONF_EXTERNAL,
};
use field::{BytesW2, Fixed1, Fixed3, Fixed4, Uint1, Uint2};

fn cap() -> SpaceCap {
    SpaceCap::new(0)
}

fn code_stuff(bytes: &[u8]) -> CodeStuff {
    CodeStuff {
        conf: Uint1::from(0u8),
        data: BytesW2::from(bytes.to_vec()).unwrap(),
    }
}

fn user_func(sign: [u8; 4], body: &[u8]) -> ContractUserFunc {
    ContractUserFunc {
        sign: Fixed4::from(sign),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]),
        pmdf: crate::rt::FuncArgvTypes::from_types(None, vec![]).unwrap(),
        code_stuff: code_stuff(body),
    }
}

fn sto_with(body: &[u8]) -> ContractSto {
    let mut s = ContractSto::default();
    s.userfuncs.push(user_func([1, 2, 3, 4], body)).unwrap();
    s
}

/// Deploy admission: a well-formed bytecode function passes; empty,
/// non-terminal and duplicate-sign records reject with the old codes.
#[test]
fn deploy_check_paths() {
    let cap = cap();
    let sto = sto_with(&[0x24, 0xee]);
    assert!(contract_check(&sto, 100, &cap, &crate::test_address_policy()).is_ok());

    let sto = sto_with(&[]);
    assert_eq!(
        contract_check(&sto, 100, &cap, &crate::test_address_policy())
            .unwrap_err()
            .0,
        ItrErrCode::CodeEmpty
    );

    let sto = sto_with(&[0x24, 0x24]);
    assert_eq!(
        contract_check(&sto, 100, &cap, &crate::test_address_policy())
            .unwrap_err()
            .0,
        ItrErrCode::CodeNotWithEnd
    );

    let mut sto = sto_with(&[0x24, 0xee]);
    sto.userfuncs
        .push(user_func([1, 2, 3, 4], &[0xee]))
        .unwrap();
    assert_eq!(
        contract_check(&sto, 100, &cap, &crate::test_address_policy())
            .unwrap_err()
            .0,
        ItrErrCode::ContractError
    );
}

/// IRNode bodies compile and verify at admission; malformed IR still
/// rejects through the old parser/verifier codes, and a malformed RV64IM
/// calc container rejects at container decode.
#[test]
fn ir_and_calc_verification() {
    let cap = cap();
    // Raw IR stream: CU8(P0), END -> compiled runtime bytecode verifies.
    let mut sto = ContractSto::default();
    let mut f = user_func([9, 9, 9, 9], &[0x30, 0x24, 0xef]);
    f.code_stuff.conf = Uint1::from(1u8);
    sto.userfuncs.push(f).unwrap();
    assert!(
        contract_check(&sto, 100, &cap, &crate::test_address_policy()).is_ok(),
        "IRNode body must compile and verify"
    );

    // Malformed IR (unknown opcode) rejects with the old InstInvalid code.
    let mut sto = ContractSto::default();
    let mut f = user_func([9, 9, 9, 8], &[0x01]);
    f.code_stuff.conf = Uint1::from(1u8);
    sto.userfuncs.push(f).unwrap();
    let e = contract_check(&sto, 100, &cap, &crate::test_address_policy()).unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstInvalid);
    assert!(e.1.contains("bytecode 0x01 is invalid"), "got {}", e.1);

    let mut sto = ContractSto::default();
    let mut f = user_func([8, 8, 8, 8], &[0xee]);
    f.code_stuff.conf = Uint1::from(2u8);
    sto.userfuncs.push(f).unwrap();
    let e = contract_check(&sto, 100, &cap, &crate::test_address_policy()).unwrap_err();
    assert_eq!(e.0, ItrErrCode::ContractError);
    assert!(e.1.contains("calcfunc container"), "got {}", e.1);
}

/// Update flow: revision must be exactly old+1; a same-sign userfunc
/// replacement is a Change, an additive append is not.
#[test]
fn apply_edit_semantics() {
    let cap = cap();
    let mut sto = sto_with(&[0x24, 0xee]);

    let edit = ContractEdit {
        new_revision: Uint2::from(5),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: Default::default(),
        abstcalls: Default::default(),
        userfuncs: ContractUserFuncList::from(vec![user_func([5, 5, 5, 5], &[0xee])]).unwrap(),
        calcfuncs: Default::default(),
    };
    let e =
        contract_apply_edit(&mut sto, &edit, 100, &cap, &crate::test_address_policy()).unwrap_err();
    assert!(e.1.contains("revision mismatch"));

    let edit = ContractEdit {
        new_revision: Uint2::from(1),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: Default::default(),
        abstcalls: Default::default(),
        userfuncs: ContractUserFuncList::from(vec![user_func([5, 5, 5, 5], &[0xee])]).unwrap(),
        calcfuncs: Default::default(),
    };
    let changed =
        contract_apply_edit(&mut sto, &edit, 100, &cap, &crate::test_address_policy()).unwrap();
    assert!(!changed, "fresh sign is an Append");
    assert_eq!(sto.userfuncs.length(), 2);
    assert_eq!(sto.metas.revision.uint(), 1);

    let edit = ContractEdit {
        new_revision: Uint2::from(2),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: Default::default(),
        abstcalls: Default::default(),
        userfuncs: ContractUserFuncList::from(vec![user_func([5, 5, 5, 5], &[0x24, 0xee])])
            .unwrap(),
        calcfuncs: Default::default(),
    };
    let changed =
        contract_apply_edit(&mut sto, &edit, 100, &cap, &crate::test_address_policy()).unwrap();
    assert!(changed, "same sign selects Change");
    assert_eq!(sto.userfuncs.length(), 2, "replaced in place");
    assert_eq!(sto.metas.revision.uint(), 2);

    // An empty edit rejects.
    let edit = ContractEdit {
        new_revision: Uint2::from(3),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: Default::default(),
        abstcalls: Default::default(),
        userfuncs: Default::default(),
        calcfuncs: Default::default(),
    };
    let e =
        contract_apply_edit(&mut sto, &edit, 100, &cap, &crate::test_address_policy()).unwrap_err();
    assert!(e.1.contains("contract edit is empty"));
}

/// Loading indexes functions by selector/sign; the external bit reads.
#[test]
fn load_contract_indexes() {
    let cap = cap();
    let sto = sto_with(&[0x24, 0xee]);
    let obj = load_contract(&sto, &cap).unwrap();
    let f = lookup_user(&obj, [1, 2, 3, 4]).expect("user func indexed");
    assert_eq!(f.codes.as_slice(), &[0x24, 0xee]);
    assert!(!f.is_external());
    assert!(lookup_abst(&obj, AbstCall::Construct).is_none());
    assert!(fn_conf_is_external(FN_CONF_EXTERNAL));
    assert!(!fn_conf_is_external(0));
    assert_eq!(code_conf_bytecode(), 0);
}

/// Charge bytes: record size + the fixed 64-byte overhead; the retired
/// record check stays available.
#[test]
fn deploy_charge_bytes_and_reserved_record() {
    let sto = sto_with(&[0x24, 0xee]);
    assert_eq!(contract_deploy_charge_bytes(&sto), sto.size() + 64);
    assert!(reject_calcfuncs(0).is_ok());
    assert!(reject_calcfuncs(1).is_err());
}

#[test]
fn rv64_loader_attaches_the_selected_runtime_once() {
    use crate::rt::{CodeType, FuncArgvTypes, ValueTy};
    let cap = cap();
    let image = rv64::pack_code(
        &cap,
        rv64::CALC_PROFILE_RV64IM,
        8,
        rv64::CALC_CODE_BASE as u32,
        16,
        16,
        vec![0x13, 5, 0, 0, 0x93, 5, 0, 0, 0x93, 8, 0, 0, 0x73, 0, 0, 0],
    )
    .unwrap();
    let mut sto = ContractSto::default();
    let sign = [1, 2, 3, 4];
    sto.userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from(sign),
            mark: Fixed3::default(),
            fncnf: Fixed1::from([0]),
            pmdf: FuncArgvTypes::from_types(Some(ValueTy::Bytes), vec![ValueTy::Bytes]).unwrap(),
            code_stuff: CodeStuff {
                conf: Uint1::from(CodeType::RV64IM as u8),
                data: BytesW2::from(image.encode().unwrap()).unwrap(),
            },
        })
        .unwrap();
    let loaded = load_contract(&sto, &cap).unwrap();
    let func = lookup_user(&loaded, sign).unwrap();
    let kernel = func.rv64im_fn().unwrap();
    assert!(std::sync::Arc::ptr_eq(
        kernel,
        lookup_user(&loaded, sign).unwrap().rv64im_fn().unwrap()
    ));
    assert_eq!(
        kernel.aot_mounted(),
        cfg!(all(target_arch = "x86_64", not(feature = "close-rv64-aot")))
    );
    let result = kernel.run(
        &[],
        rv64::CalcRunLimits {
            cycles: 1000,
            resource: 100,
            deadline: None,
        },
    );
    assert_eq!(result.result, Ok(Vec::new()));
    assert_eq!(
        result.cycles_used,
        rv64::CALC_SETUP_BASE_CYCLES + 8 * rv64::CALC_SETUP_PER_KIB_CYCLES + 4
    );
}
