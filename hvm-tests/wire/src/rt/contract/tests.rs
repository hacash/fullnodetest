use super::*;
use crate::rt::{CodeStuff, FuncArgvTypes, ValueTy};
use field::BytesW2;
use field::{Decode, Encode};
use field::{Fixed1, Fixed2, Fixed3, Fixed4, Uint1, Uint2, Uint8};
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

/// Full ContractSto byte round-trip and edition stability: the edition
/// hash is the sha3 of the encoded record, the size matches.
#[test]
fn sto_roundtrip_and_edition() {
    let mut s = sto();
    s.userfuncs.push(user_func()).unwrap();
    let wire = s.encode();
    let (back, used) = ContractSto::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back, s);
    let ed = s.calc_edition();
    assert_eq!(ed.revision.uint(), 0);
    assert_eq!(ed.raw_size.uint(), wire.len() as u32);
    let ed2 = s.calc_edition();
    assert_eq!(ed, ed2);
    // Any content change moves the edition.
    s.userfuncs.push(user_func()).unwrap();
    assert_ne!(s.calc_edition(), ed);
}

/// Record validations: zero marks required, external flag is the only
/// userfunc config bit, abstcall signs must be reserved selectors.
#[test]
fn record_validation() {
    let mut f = user_func();
    assert!(f.check(100).is_ok());
    f.mark = Fixed3::from([1, 2, 3]);
    assert!(f.check(100).is_err());
    let mut f = user_func();
    f.fncnf = Fixed1::from([FN_CONF_EXTERNAL]);
    assert!(f.check(100).is_ok(), "external flag is known");
    let mut f = user_func();
    f.fncnf = Fixed1::from([0xfe]);
    assert!(f.check(100).is_err());

    let mut a = ContractAbstCall {
        sign: Fixed1::from([AbstCall::Construct.as_u8()]),
        mark: Fixed2::default(),
        fncnf: Fixed1::default(),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(vec![0xef]).unwrap(),
        },
    };
    assert!(a.check(100).is_ok());
    a.mark = Fixed2::from([9, 9]);
    assert!(a.check(100).is_err());

    assert!(AbstCall::check(0x01).is_ok());
    assert!(AbstCall::check(0x7f).is_err());
    for call in AbstCall::ALL {
        assert_eq!(AbstCall::from_name(call.name()).unwrap(), call);
    }
    assert!(ContractSto::reject_calcfuncs(0).is_ok());
    assert!(ContractSto::reject_calcfuncs(1).is_err());
}

/// The abstcall sign byte is MAINNET WIRE (`ContractSto.abstcalls`
/// selector): the numbering is pinned to the old
/// `rt/abst_call.rs` table exactly.
#[test]
fn abstcall_selector_numbering_is_the_old_wire() {
    use AbstCall::*;
    let want: [(AbstCall, u8); 12] = [
        (Construct, 0),
        (Change, 1),
        (Append, 2),
        (Deferred, 50),
        (PermitHAC, 55),
        (PermitSAT, 56),
        (PermitHACD, 57),
        (PermitAsset, 58),
        (PayableHAC, 65),
        (PayableSAT, 66),
        (PayableHACD, 67),
        (PayableAsset, 68),
    ];
    for (call, byte) in want {
        assert_eq!(call.as_u8(), byte, "{call:?}");
        assert_eq!(AbstCall::try_from_u8(byte).unwrap(), call);
    }
    // The hooks sit above the Deferred boundary (old can_register_defer).
    for call in [PermitHAC, PermitSAT, PermitHACD, PermitAsset] {
        assert!(call.can_register_defer());
    }
    for call in [Construct, Change, Append, Deferred] {
        assert!(!call.can_register_defer());
    }
    // The Permit/Payable ABI table (old `param_types`).
    assert_eq!(
        PermitHAC.param_types(),
        vec![ValueTy::Address, ValueTy::Bytes]
    );
    assert_eq!(
        PayableAsset.param_types(),
        vec![ValueTy::Address, ValueTy::U64, ValueTy::U64]
    );
    assert!(Change.param_types().is_empty());
    assert_eq!(Construct.param_types(), vec![ValueTy::Bytes]);
}

/// The empty contract (default fields) round-trips; zero-valued fields
/// keep their exact wire widths (list prefixes, fixed fields).
#[test]
fn empty_sto_layout() {
    let s = sto();
    let wire = s.encode();
    let (back, _used) = ContractSto::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(back, s);
    assert_eq!(back.encode(), wire);
}
