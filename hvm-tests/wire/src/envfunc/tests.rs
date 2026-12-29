use super::*;
use base::ActScope;
use field::Decode as _;
use field::Encode as _;

fn privkey_addr(n: u8) -> Address {
    let mut bytes = [0u8; Address::SIZE];
    bytes[1] = n;
    Address::from(bytes)
}

/// Kinds and scopes of the whole syscall family (old codec facts).
#[test]
fn kinds_and_scopes() {
    assert_eq!(EnvHeight::KIND, 0x0701);
    assert_eq!(TxMessage::KIND, 0x0621);
    assert_eq!(TxBlobSize::KIND, 0x0624);
    assert_eq!(SigsetCount::KIND, 0x060A);
    assert_eq!(SigsetAtLeast::KIND, 0x060B);
    assert_eq!(HacdSmelt::KIND, 0x0615);
    assert_eq!(BalanceCoin::SCOPE, ActScope::CALL_ONLY);
    assert_eq!(EnvHeight::SCOPE, ActScope::CALL_ONLY);
    assert_eq!(BalanceCoin::MIN_TX_TYPE, 3);
    // CALL_ONLY never admits at top level (precheck rejects the tx).
    assert!(!BalanceCoin::SCOPE.allows(base::ExecFrom::Top));
    assert!(BalanceCoin::SCOPE.allows(base::ExecFrom::Call));
}

/// Wire roundtrips incl. the n-key address list sizing (old tests).
#[test]
fn sigset_wire_roundtrips() {
    let one = AddressW1::from(vec![privkey_addr(1)]).unwrap();
    let count = SigsetCount { keys: one.clone() };
    let wire = count.encode();
    assert_eq!(count.size(), wire.len());
    let (decoded, used) =
        SigsetCount::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.encode(), wire);

    let at_least = SigsetAtLeast {
        keys: one,
        threshold: Uint1::from(1),
    };
    let wire = at_least.encode();
    let (decoded, used) =
        SigsetAtLeast::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.threshold.uint(), 1);

    let n200 = AddressW1::from((1u8..=200).map(privkey_addr).collect()).unwrap();
    assert_eq!(n200.encode().len(), 1 + 21 * 200);
    let count200 = SigsetCount { keys: n200 };
    assert_eq!(count200.size(), 2 + 4201);

    // Malformed bodies fail decode.
    let mut truncated = SigsetCount::KIND.to_be_bytes().to_vec();
    truncated.push(1);
    assert!(SigsetCount::decode(&truncated, crate::test_address_policy().context()).is_err());
}

/// BalanceTableCheck wire layout: kind(2) + addr(21) + count(1) + rows.
#[test]
fn balance_table_check_wire() {
    let action = BalanceTableCheck {
        addr: privkey_addr(1),
        table: AssetAmtW1::from(vec![
            field::AssetAmt {
                serial: Fold64::from(1).unwrap(),
                amount: Fold64::from(100).unwrap(),
            },
            field::AssetAmt {
                serial: Fold64::from(11).unwrap(),
                amount: Fold64::from(7).unwrap(),
            },
        ])
        .unwrap(),
    };
    let wire = action.encode();
    // Fold64 is variable-length in the ported field: 1 byte for values
    // < 256, so each row contributes serial + amount = 2 bytes; the
    // list itself adds a 1-byte length prefix.
    let row_size = 2 * Fold64::from(1).unwrap().size();
    assert_eq!(wire.len(), 2 + 21 + 1 + 1 + 2 * row_size);
    let (decoded, used) =
        BalanceTableCheck::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.table.length(), 2);
}
