use super::*;

/// Storage byte layout: `charge(5) + live(4) + recover(4) + value`.
#[test]
fn value_sto_byte_layout() {
    let sto = ValueSto::new(1000, Value::U64(7), 50, 60).unwrap();
    let wire = sto.encode();
    // charge 5 bytes (u40) + 4 + 4 + value(1+8)
    assert_eq!(wire.len(), 5 + 4 + 4 + 9);
    let (back, used) = ValueSto::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back, sto);
}

/// Settle law: live first, then recover; charge resets to current height.
#[test]
fn settle_burns_live_then_recover() {
    let mut sto = ValueSto::new(1000, Value::U64(7), 100, 100).unwrap();
    sto.settle_with_unit(1010, 8).unwrap(); // 80 burned off live
    assert_eq!(sto.live_credit.uint(), 20);
    assert_eq!(sto.recover_credit.uint(), 100);
    assert!(sto.is_active());

    sto.settle_with_unit(1012, 8).unwrap(); // 16 more: all off live
    assert_eq!(sto.live_credit.uint(), 4);
    assert_eq!(sto.recover_credit.uint(), 100);

    // Exhaust live: recoverable face.
    sto.settle_with_unit(1013, 8).unwrap(); // 8 burnt, only 4 live left
    assert_eq!(sto.live_credit.uint(), 0);
    assert_eq!(sto.recover_credit.uint(), 96);
    assert!(sto.is_recoverable());

    // Burn all recover: absent face.
    sto.settle_with_unit(1030, 8).unwrap(); // 136 >= 96
    assert!(sto.is_absent());
}

/// Period arithmetic boundaries.
#[test]
fn period_math() {
    assert_eq!(rest_blocks(0, 8).unwrap(), 0);
    assert_eq!(rest_blocks(1, 8).unwrap(), 1);
    assert_eq!(rest_blocks(9, 8).unwrap(), 2);
    assert!(rest_blocks(1, 0).is_err());
    assert_eq!(period_credit(8, 3, 100).unwrap(), 2400);
    assert!(period_credit(8, 3, 0).is_err());
    assert_eq!(parse_period(Value::U64(5), 10).unwrap(), 5);
    assert!(parse_period(Value::U64(0), 10).is_err());
    assert!(parse_period(Value::U64(11), 10).is_err());
    assert!(parse_period(Value::Nil, 10).is_err());
    assert_eq!(refund_for_live_credit(450, 100), 4);
    assert_eq!(clamp_credit_to_cap(90, 100), (90, 0));
    assert_eq!(clamp_credit_to_cap(150, 100), (100, 50));
}
