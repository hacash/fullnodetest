use super::*;

/// Amounts with a >16-byte mantissa: base-256 `to_fin_string` and the BigUint
/// formatter must produce byte-identical output (the two cores compared directly).
#[test]
fn fin_string_matches_bigint_for_wide_mantissa() {
    let mut lcg = Lcg(0x77aa);
    for _ in 0..200 {
        let len = 17 + (lcg.next() % 110) as usize;
        let mut byte = Vec::with_capacity(len);
        for _ in 0..len {
            byte.push(lcg.byte());
        }
        byte[0] |= 0x80; // guarantees no leading zero and >16 bytes
        let expected = BigUint::from_bytes_be(&byte).to_string();
        assert_eq!(mantissa_string(&byte), expected);
    }
}
#[test]
fn fin_string_matches_oracle_for_wide() {
    let mut lcg = Lcg(0x1234);
    for _ in 0..3000 {
        let a = random_wide_amount(&mut lcg);
        assert_eq!(a.to_fin_string(), oracle_fin_string(&a), "amount={a:?}");
    }
}

#[test]
fn parse_roundtrip_preserves_value_for_wide() {
    let mut lcg = Lcg(0x5678);
    for _ in 0..2000 {
        let a = random_wide_amount(&mut lcg);
        let s = a.to_fin_string();
        let b = Amount::from(&s).unwrap();
        assert_eq!(oracle_signed(&b), oracle_signed(&a), "roundtrip {s}");
    }
    for s in ["0", "0:0", "-0", "0:244"] {
        let a = Amount::from(s).unwrap();
        assert_eq!(oracle_signed(&a), BigInt::from(0), "zero form {s}");
    }
    // Cap boundary through the full parser: 127-byte mantissa cap — all-nines
    // 305 fit / 306 do not; powers of ten raise the unit instead of erroring.
    assert!(Amount::from(&"9".repeat(305)).is_ok());
    assert!(Amount::from(&"9".repeat(306)).is_err());
    let a = Amount::from(&format!("1{}", "0".repeat(305))).unwrap();
    assert_eq!(oracle_signed(&a), BigInt::from(10u8).pow(553));
}

#[test]
fn unit_string_matches_oracle_for_wide() {
    let mut lcg = Lcg(0x9abc);
    for _ in 0..3000 {
        let a = random_wide_amount(&mut lcg);
        let base = 1 + lcg.pick(255) as u8; // base 0 falls back to fin form
        let expected = oracle_unit_string(&a, base);
        assert_eq!(
            a.to_unit_string(&base.to_string()),
            expected,
            "amount={a:?} base={base}"
        );
        // documented fallback: unit 0 and unknown units return the fin form
        assert_eq!(a.to_unit_string("0"), a.to_fin_string(), "amount={a:?}");
        assert_eq!(a.to_unit_string("bogus"), a.to_fin_string(), "amount={a:?}");
    }
}
#[test]
fn small_mantissa_matches_oracle() {
    // u128 fast path and zero-with-arbitrary-unit forms: 1..=20-byte mantissas
    // straddle the 16-byte u128 boundary and may collapse to zero.
    let mut lcg = Lcg(0x2020);
    for _ in 0..1500 {
        let a = random_amount(&mut lcg);
        let base = 1 + lcg.pick(255) as u8;
        assert_eq!(a.to_fin_string(), oracle_fin_string(&a), "amount={a:?}");
        assert_eq!(
            a.to_unit_string(&base.to_string()),
            oracle_unit_string(&a, base),
            "amount={a:?} base={base}"
        );
        let b = random_amount(&mut lcg);
        assert_eq!(a.cmp(&b), oracle_cmp(&a, &b), "a={a:?} b={b:?}");
        let got = a.to_unit_u128(base);
        let expected = if a.is_negative() {
            Err(())
        } else {
            let q = oracle_magnitude(&a) / BigUint::from(10u8).pow(base as u32);
            q.to_u128().ok_or(())
        };
        match (got, expected) {
            (Ok(g), Ok(e)) => assert_eq!(g, e, "amount={a:?} base={base}"),
            (Err(_), Err(())) => {}
            (Ok(g), Err(())) => panic!("Ok({g}) but oracle overflow: {a:?} @{base}"),
            (Err(e), Ok(_)) => panic!("Err({e}) but oracle ok: {a:?} @{base}"),
        }
    }
}
#[test]
fn parse_wide_with_unit_matches_oracle() {
    let mut lcg = Lcg(0x7777);
    for _ in 0..2000 {
        let len = 1 + lcg.pick(400);
        let mut s = String::with_capacity(len);
        for _ in 0..len {
            s.push((b'0' + lcg.pick(10) as u8) as char);
        }
        let t = s.trim_start_matches('0');
        let m = if t.is_empty() {
            BigUint::zero()
        } else {
            BigUint::parse_bytes(t.as_bytes(), 10).unwrap()
        };
        if m.to_bytes_be().len() > 127 {
            continue; // over-cap errors covered elsewhere
        }
        let unit = lcg.pick(256) as u8;
        let neg = lcg.pick(2) == 0;
        let fin = format!("{}{}:{}", if neg { "-" } else { "" }, &s, unit);
        let a = Amount::from(&fin).unwrap();
        let expected = m * BigUint::from(10u8).pow(unit as u32);
        assert_eq!(oracle_magnitude(&a), expected, "fin={fin}");
    }
}

#[test]
fn wire_roundtrip_for_wide() {
    let mut lcg = Lcg(0x4242);
    for _ in 0..2000 {
        let a = random_wide_amount(&mut lcg);
        let enc = a.encode();
        let (d, used) = Amount::decode(&enc, ()).unwrap();
        assert_eq!(used, enc.len());
        assert_eq!(d, a, "wire roundtrip {a:?}");
    }
    // the 127-byte wire cap
    assert!(Amount::from_unit_byte(0, vec![0u8; 128]).is_err());
    assert!(Amount::from_unit_byte(0, vec![0xffu8; 127]).is_ok());
}

#[test]
fn u128_fast_path_matches_b256_core() {
    let cases: &[u128] = &[
        0,
        1,
        10,
        255,
        256,
        u64::MAX as u128,
        u64::MAX as u128 + 1,
        u128::MAX,
    ];
    for &v in cases {
        let via_u128 = drop_left_zero(&v.to_be_bytes());
        let via_b256 = b256::from_decimal_b256(&v.to_string()).unwrap();
        assert_eq!(via_u128, via_b256, "digits={v}");
        assert_eq!(mantissa_string(&via_u128), v.to_string());
        assert_eq!(b256::to_decimal_b256(&via_u128), v.to_string());
        let amt = Amount::from(&format!("{v}:0")).unwrap();
        if v == 0 {
            assert!(amt.is_zero());
        } else {
            assert_eq!(oracle_signed(&amt), BigInt::from(v));
        }
    }
    let mut lcg = Lcg(0x1212);
    for _ in 0..500 {
        let mut buf = [0u8; 16];
        for b in buf.iter_mut() {
            *b = lcg.byte();
        }
        buf[0] |= 0x80;
        let v = u128::from_be_bytes(buf);
        let via_u128 = drop_left_zero(&buf);
        let via_b256 = b256::from_decimal_b256(&v.to_string()).unwrap();
        assert_eq!(via_u128, via_b256);
        assert_eq!(mantissa_string(&via_u128), b256::to_decimal_b256(&via_b256));
    }
}

#[test]
fn decode_rejects_non_canonical_and_wireamount_zero_fallback() {
    let canonical_zero = Amount::decode(&[0, 0], ()).unwrap();
    assert!(canonical_zero.0.is_zero());
    assert_eq!(canonical_zero.1, 2);

    let one = Amount::decode(&[248, 1, 1], ()).unwrap();
    assert_eq!(one.0, Amount::small(1, 248));

    for (label, buf) in [
        ("leading zero", &[248u8, 2, 0, 1][..]),
        ("multi-byte all zero", &[248, 2, 0, 0][..]),
        ("semantic zero unit", &[248, 0][..]),
        ("semantic zero dist=1 byte=0", &[0, 1, 0][..]),
        ("dist i8::MIN", &[0, 128][..]),
    ] {
        assert!(
            Amount::decode(buf, ()).is_err(),
            "Amount::decode must reject {label}: {buf:?}"
        );
    }

    // WireAmount keeps the raw bytes for historical semantic zeros.
    let (wa, used) = WireAmount::decode(&[248, 0], ()).unwrap();
    assert!(wa.amount().is_zero());
    assert_eq!(used, 2);
    assert_eq!(wa.wire(), &[248, 0]);
    assert!(!wa.is_canonical_wire());
    assert!(wa.require_canonical_wire().is_err());

    let (wa1, used1) = WireAmount::decode(&[248, 1, 0], ()).unwrap();
    assert!(wa1.amount().is_zero());
    assert_eq!(used1, 3);
    assert_eq!(wa1.wire(), &[248, 1, 0]);

    let (wz, _) = WireAmount::decode(&[0, 0], ()).unwrap();
    assert!(wz.amount().is_zero());
    assert!(wz.is_canonical_wire());

    let stripped = Amount::from_unit_byte(5, vec![0, 0, 7]).unwrap();
    assert_eq!(stripped.unit(), 5);
    assert_eq!(stripped.byte(), &vec![7]);
    assert!(Amount::from_unit_byte(5, vec![0, 0]).unwrap().is_zero());
}
