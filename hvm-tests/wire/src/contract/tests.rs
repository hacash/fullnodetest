use super::*;

use field::Decode as _;
use field::Encode as _;

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[1] = n;
    Address::from(bytes)
}

fn caddr_list(n: u8) -> ContractAddrListW1 {
    let raw = {
        let mut b = [0u8; 21];
        b[0] = 1u8;
        b[1] = n;
        Address::from(b)
    };
    ContractAddrListW1::from(vec![crate::rt::ContractAddress::from_addr(
        raw,
        &crate::test_address_policy(),
    )
    .unwrap()])
    .unwrap()
}

/// The MAINNET wire shapes: field order and the kind prefix are the old
/// `old/vm/src/action/*.rs` records (the one-byte abstcall selector
/// lesson: wire order IS consensus).
#[test]
fn mainnet_wire_roundtrips_and_kinds() {
    let deploy = ContractDeploy {
        protocol_cost: field::Amount::zhu(100),
        nonce: Uint4::from(7),
        construct_argv: BytesW2::from(vec![1, 2, 3]).unwrap(),
        marks: Fixed4::default(),
        contract: crate::rt::ContractSto::default(),
    };
    let wire = deploy.encode();
    assert_eq!(&wire[..2], &40u16.to_be_bytes());
    let (back, used) =
        ContractDeploy::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);
    assert_eq!(ContractDeploy::KIND, 40);
    assert_eq!(ContractDeploy::SCOPE, ActScope::TOP);

    let update = ContractUpdate {
        protocol_cost: field::Amount::zhu(1),
        address: addr(3),
        marks: Fixed2::default(),
        edit: crate::rt::ContractEdit {
            new_revision: field::Uint2::from(1u16),
            inherit_add: ContractAddrListW1::from(vec![]).unwrap(),
            inherit_replace_at: crate::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
            library_add: ContractAddrListW1::from(vec![]).unwrap(),
            library_replace_at: crate::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
            abstcalls: crate::rt::ContractAbstCallList::from(vec![]).unwrap(),
            userfuncs: crate::rt::ContractUserFuncList::from(vec![]).unwrap(),
            calcfuncs: crate::rt::ContractCalcFuncList::from(vec![]).unwrap(),
        },
    };
    let wire = update.encode();
    assert_eq!(&wire[..2], &41u16.to_be_bytes());
    let (back, used) =
        ContractUpdate::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);
    assert_eq!(ContractUpdate::SCOPE, ActScope::TOP_ONLY_CAN_WITH_GUARD);

    let call = ContractMainCall {
        marks: Fixed3::default(),
        codeconf: Uint1::from(0u8),
        codes: BytesW2::from(vec![0xef]).unwrap(),
    };
    let wire = call.encode();
    assert_eq!(&wire[..2], &44u16.to_be_bytes());
    let (back, used) =
        ContractMainCall::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);
    assert_eq!(ContractMainCall::SCOPE, ActScope::AST);

    let prove = P2SHScriptProve {
        argvkey: BytesW2::from(b"sig".to_vec()).unwrap(),
        adrlibs: caddr_list(4),
        codeconf: Uint1::from(0u8),
        lockbox: BytesW2::from(vec![0xef]).unwrap(),
        merkels: crate::rt::MerkelStuffs::from(vec![crate::rt::PosiHash {
            posi: Uint1::from(1u8),
            hash: field::Hash::from(sys::calculate_hash(b"sib")),
        }])
        .unwrap(),
        marks: Fixed2::default(),
    };
    let wire = prove.encode();
    assert_eq!(&wire[..2], &46u16.to_be_bytes());
    let (back, used) =
        P2SHScriptProve::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);
    assert_eq!(P2SHScriptProve::KIND, 46);
}
