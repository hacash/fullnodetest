use super::*;
use base::ActionConf as _;
use field::Decode as _;
use field::Encode as _;

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[1] = n;
    Address::from(bytes)
}

fn privkey(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0u8;
    bytes[1] = n;
    Address::from(bytes)
}

/// Message/Blob expose their payload through the §8.8 readers; wire
/// roundtrips keep the kind prefix.
#[test]
fn payload_carriers_expose_and_roundtrip() {
    let msg = Message::new(BytesW1::from(b"hello".to_vec()).unwrap());
    assert_eq!(msg.message_bytes().unwrap(), b"hello");
    let wire = msg.encode();
    assert_eq!(&wire[..2], &0x0401u16.to_be_bytes());
    let (back, used) = Message::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.data.as_ref(), b"hello");

    let blob = Blob::new(BytesW2::from(vec![1, 2, 3]).unwrap());
    assert_eq!(blob.blob_bytes().unwrap(), &[1, 2, 3][..]);
    assert!(Blob::decode(&blob.encode(), crate::test_policy().context()).is_ok());
    assert!(msg.blob_bytes().is_none());
    assert!(blob.message_bytes().is_none());
    assert_eq!(Message::SCOPE, ActScope::GUARD);
    assert_eq!(Blob::SCOPE, ActScope::GUARD);
}

/// RequiredSigners validation rules (old `validate_against`).
#[test]
fn required_signers_validate_against() {
    assert!(
        RequiredSigners::create_by(Vec::new()).is_err(),
        "empty list refused"
    );

    let ok = RequiredSigners::create_by_addrs(vec![privkey(1), privkey(2)]).unwrap();
    assert_eq!(
        ok.validate_against(&[], &crate::test_policy()).unwrap(),
        vec![privkey(1), privkey(2)]
    );

    // Non-privkey refused.
    let contract = {
        let mut b = [0u8; 21];
        b[0] = 1;
        b[1] = 3;
        Address::from(b)
    };
    let e = RequiredSigners::create_by_addrs(vec![contract])
        .unwrap()
        .validate_against(&[], &crate::test_policy())
        .unwrap_err();
    assert!(e.msg.contains("must be PRIVAKEY type"), "{e}");

    // Duplicate refused.
    let e = RequiredSigners::create_by_addrs(vec![privkey(4), privkey(4)])
        .unwrap()
        .validate_against(&[], &crate::test_policy())
        .unwrap_err();
    assert!(e.msg.contains("duplicated"), "{e}");

    // Unknown system address refused: a privkey whose big-endian body
    // sits below u32::MAX is the system (unknown-key) range.
    let unknown = {
        let mut b = [0u8; 21];
        b[20] = 1; // tail < u32::MAX, prefix all-zero
        Address::from(b)
    };
    let e = RequiredSigners::create_by_addrs(vec![unknown])
        .unwrap()
        .validate_against(&[], &crate::test_policy())
        .unwrap_err();
    assert!(e.msg.contains("unknown private key"), "{e}");

    // Out-of-range pointer resolution errors.
    let ptr = RequiredSigners::create_by(vec![AddrOrPtr::from_ptr(3)]).unwrap();
    assert!(ptr
        .validate_against(&[addr(1)], &crate::test_policy())
        .is_err());
    assert_eq!(
        ptr.validate_against(&[addr(1), addr(2), addr(3), addr(4)], &crate::test_policy())
            .unwrap(),
        vec![addr(4)]
    );

    // Wire roundtrip + TOP_GUARD_UNIQUE scope.
    let action = RequiredSigners::create_by_addrs(vec![privkey(7)]).unwrap();
    let wire = action.encode();
    assert_eq!(&wire[..2], &0x0414u16.to_be_bytes());
    let (back, used) = RequiredSigners::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.signers.as_list().len(), 1);
    assert_eq!(RequiredSigners::SCOPE, ActScope::TOP_GUARD_UNIQUE);
}

/// Height-range predicate (old `height_in_range`).
#[test]
fn height_scope_predicate() {
    assert!(height_in_range(100, 200, 150));
    assert!(!height_in_range(100, 200, 99));
    assert!(!height_in_range(100, 200, 201));
    assert!(height_in_range(100, 0, u64::MAX), "end 0 = unlimited");
    assert!(
        !height_in_range(200, 100, 150),
        "inverted range never matches"
    );
}
