use super::*;

#[test]
fn ordering_matches_oracle_for_wide() {
    let mut lcg = Lcg(0x0f0f);
    for _ in 0..3000 {
        let a = random_wide_amount(&mut lcg);
        let b = random_wide_amount(&mut lcg);
        assert_eq!(a.cmp(&b), oracle_cmp(&a, &b), "a={a:?} b={b:?}");
        assert_eq!(a.cmp(&a.clone()), Ordering::Equal);
    }
    // sign/zero sanity beyond random coverage
    let z = Amount::zero();
    let p = Amount::small(1, 0);
    let n = Amount {
        unit: 0,
        dist: -1,
        byte: vec![1],
    };
    assert_eq!(z.cmp(&z), Ordering::Equal);
    assert_eq!(z.cmp(&p), Ordering::Less);
    assert_eq!(p.cmp(&z), Ordering::Greater);
    assert_eq!(n.cmp(&z), Ordering::Less);
    assert_eq!(n.cmp(&p), Ordering::Less);
    assert_eq!(p.cmp(&n), Ordering::Greater);
}

#[test]
fn equivalent_encodings_compare_equal() {
    // Parser collapses trailing decimal zeros into unit; these structs
    // keep distinct (unit, mantissa) pairs of the same value.
    let a = raw_amount(2, vec![1], false); // 1 × 10^2
    let b = raw_amount(1, vec![10], false); // 10 × 10^1
    let c = raw_amount(0, vec![100], false); // 100 × 10^0
    assert_eq!(a.cmp(&b), Ordering::Equal);
    assert_eq!(b.cmp(&c), Ordering::Equal);
    assert_eq!(a.cmp(&c), Ordering::Equal);
    assert_ne!(a, b); // PartialEq is structural, not numeric

    let na = raw_amount(2, vec![1], true);
    let nb = raw_amount(1, vec![10], true);
    assert_eq!(na.cmp(&nb), Ordering::Equal);
    assert_eq!(na.cmp(&a), Ordering::Less);

    // leading-zero mantissa (non-canonical in-memory) vs canonical
    let padded = raw_amount(0, vec![0, 100], false);
    assert_eq!(padded.cmp(&c), Ordering::Equal);
    assert!(padded.is_zero() == c.is_zero());

    let z_empty = Amount::zero();
    let z_byte = raw_amount(7, vec![0, 0], false);
    assert!(z_byte.is_zero());
    assert_eq!(z_empty.cmp(&z_byte), Ordering::Equal);
    assert_eq!(z_byte.cmp(&a), Ordering::Less);
}

#[test]
fn equivalent_wide_encodings_compare_equal() {
    let mut lcg = Lcg(0xec0d);
    for _ in 0..400 {
        let mut mantissa = vec![0u8; 17 + lcg.pick(8)];
        for b in mantissa.iter_mut() {
            *b = lcg.byte();
        }
        mantissa[0] |= 0x80;
        let shift = 1 + lcg.pick(40) as u8;
        if mantissa.len() + (shift as usize) / 2 + 2 > 120 {
            continue;
        }
        let scaled = b256::mul_pow10_b256(&mantissa, shift);
        let high = raw_amount(shift, mantissa, false);
        let low = raw_amount(0, scaled, false);
        assert_eq!(high.cmp(&low), oracle_cmp(&high, &low));
        assert_eq!(high.cmp(&low), Ordering::Equal, "high={high:?} low={low:?}");
    }
}

#[test]
fn cmp_falls_back_to_b256_when_u128_scale_overflows() {
    // 16-byte mantissa × 10^55 exceeds u128, so the fast path must not
    // silently mis-order; the wide core has to return Equal / Greater.
    let one = raw_amount(255, vec![1], false);
    let eq = raw_amount(200, b256::mul_pow10_b256(&[1], 55), false);
    assert_eq!(one.cmp(&eq), Ordering::Equal);
    assert_eq!(oracle_cmp(&one, &eq), Ordering::Equal);

    let max16 = vec![0xffu8; 16];
    let hi = raw_amount(255, max16.clone(), false);
    let lo = raw_amount(200, max16, false);
    assert_eq!(hi.cmp(&lo), Ordering::Greater);
    assert_eq!(oracle_cmp(&hi, &lo), Ordering::Greater);
    assert_eq!(lo.cmp(&hi), Ordering::Less);
}
