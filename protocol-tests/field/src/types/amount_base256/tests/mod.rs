use super::*;
use num_bigint::BigUint;
use num_traits::{ToPrimitive, Zero};
use std::cmp::Ordering;

/// Simple LCG, avoiding a rand dependency for tests.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn byte(&mut self) -> u8 {
        (self.next() & 0xff) as u8
    }
    fn digit(&mut self) -> u8 {
        (self.next() % 10) as u8
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn from_decimal_matches_bigint() {
    let mut lcg = Lcg(0x5eed);
    for _ in 0..2000 {
        let len = 1 + (lcg.next() % 400) as usize;
        let mut digits = String::with_capacity(len);
        for _ in 0..len {
            digits.push((b'0' + lcg.digit()) as char);
        }
        // Only assert agreement for values within 127 bytes; wider ones should error identically
        let b256 = from_decimal_b256(&digits);
        let big = BigUint::parse_bytes(digits.as_bytes(), 10).unwrap();
        let big_bytes = big.to_bytes_be();
        match (&b256, big_bytes.len() > 127) {
            (Ok(v), false) => {
                let expected = if big.is_zero() { Vec::new() } else { big_bytes };
                assert_eq!(v, &expected, "digits={}", digits);
            }
            (Err(_), true) => {}
            (Ok(v), true) => {
                panic!(
                    "b256 accepted over-wide value ({} bytes, digits={})",
                    v.len(),
                    digits
                );
            }
            (Err(e), false) => {
                panic!("unexpected error {e} for digits={digits}");
            }
        }
    }
}

#[test]
fn from_decimal_edge_cases() {
    assert_eq!(from_decimal_b256("0").unwrap(), Vec::<u8>::new());
    assert_eq!(from_decimal_b256("000").unwrap(), Vec::<u8>::new());
    assert_eq!(from_decimal_b256("1").unwrap(), vec![1]);
    assert_eq!(from_decimal_b256("255").unwrap(), vec![0xff]);
    assert_eq!(from_decimal_b256("256").unwrap(), vec![1, 0]);
    // Cap is on byte length, not digit count: 127 bytes = 2^1016 ≈ 10^305.85,
    // so "9"×305 fits, "9"×306 overflows, while 10^305 (306 digits) still fits.
    let max127 = "9".repeat(305);
    assert!(from_decimal_b256(&max127).is_ok());
    assert!(from_decimal_b256(&format!("{max127}9")).is_err());
}

#[test]
fn to_decimal_matches_bigint() {
    let mut lcg = Lcg(0xdecaf);
    for _ in 0..2000 {
        let len = (lcg.next() % 127) as usize + 1;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(lcg.byte());
        }
        let expected = BigUint::from_bytes_be(&bytes).to_string();
        assert_eq!(to_decimal_b256(&bytes), expected);
    }
    assert_eq!(to_decimal_b256(&[]), "0");
    assert_eq!(to_decimal_b256(&[0]), "0");
    assert_eq!(to_decimal_b256(&[0, 0, 0]), "0");
    assert_eq!(to_decimal_b256(&[0, 0, 1]), "1");
    assert_eq!(to_decimal_b256(&[0xff; 1]), "255");
}

fn expect_amt_bytes(v: &BigUint) -> Vec<u8> {
    if v.is_zero() {
        Vec::new()
    } else {
        v.to_bytes_be()
    }
}

#[test]
fn mul_pow10_matches_bigint() {
    let mut lcg = Lcg(0xfeed);
    for _ in 0..1000 {
        let len = (lcg.next() % 16) as usize + 1;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(lcg.byte());
        }
        let exp = (lcg.next() % 256) as u8;
        let got = mul_pow10_b256(&bytes, exp);
        let expected = BigUint::from_bytes_be(&bytes) * BigUint::from(10u8).pow(exp as u32);
        assert_eq!(got, expect_amt_bytes(&expected));
        assert!(got.is_empty() || got[0] != 0);
    }
}

#[test]
fn div_pow10_matches_bigint() {
    let mut lcg = Lcg(0x0dd);
    for _ in 0..1000 {
        let len = (lcg.next() % 20) as usize + 1;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(lcg.byte());
        }
        let exp = (lcg.next() % 256) as u8;
        let got = div_pow10_b256(&bytes, exp);
        let quotient = BigUint::from_bytes_be(&bytes) / BigUint::from(10u8).pow(exp as u32);
        let expected = if quotient.is_zero() {
            Vec::new() // matches Amount's zero representation (empty bytes)
        } else {
            quotient.to_bytes_be()
        };
        assert_eq!(got, expected);
    }
}

#[test]
fn cmp_matches_bigint() {
    let mut lcg = Lcg(0xbeef);
    for _ in 0..1000 {
        let a_len = (lcg.next() % 20) as usize;
        let b_len = (lcg.next() % 20) as usize;
        let mut a = Vec::new();
        let mut b = Vec::new();
        for _ in 0..a_len {
            a.push(lcg.byte());
        }
        for _ in 0..b_len {
            b.push(lcg.byte());
        }
        let got = cmp_b256(&a, &b);
        let expected = BigUint::from_bytes_be(&a).cmp(&BigUint::from_bytes_be(&b));
        assert_eq!(got, expected);
    }
}

mod boundaries;
