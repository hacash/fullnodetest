//! Deterministic generators and BigInt reference calculations.
mod encoding;
mod ordering;
mod units;

use super::decimal::mantissa_string;
use super::*;
use crate::types::amount_base256 as b256;
use crate::{Decode, Encode};
use num_bigint::{BigInt, BigUint};
use num_traits::{ToPrimitive, Zero};
use std::cmp::Ordering;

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
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn random_amount(lcg: &mut Lcg) -> Amount {
    let len = (lcg.next() % 20) as usize + 1;
    let mut byte = Vec::with_capacity(len);
    for _ in 0..len {
        byte.push(lcg.byte());
    }
    // Canonical form: no leading zeros (all zeros collapse to empty)
    while byte.len() > 1 && byte[0] == 0 {
        byte.remove(0);
    }
    if byte.iter().all(|&b| b == 0) {
        byte.clear();
    }
    let unit = (lcg.next() % 256) as u8;
    let dist = if byte.is_empty() {
        0
    } else if lcg.next() % 2 == 0 {
        byte.len() as i8
    } else {
        -(byte.len() as i8)
    };
    Amount { unit, dist, byte }
}
// --- Wide-mantissa oracle tests (num-bigint as test oracle) ---
// Random amounts up to the 127-byte cap checked against an independent num-bigint oracle.

/// Magnitude oracle: mantissa as BigUint, scaled by 10^unit (exact).
fn oracle_magnitude(a: &Amount) -> BigUint {
    if a.is_zero() {
        return BigUint::zero();
    }
    BigUint::from_bytes_be(a.byte()) * BigUint::from(10u8).pow(a.unit() as u32)
}

/// Signed oracle.
fn oracle_signed(a: &Amount) -> BigInt {
    let m = oracle_magnitude(a);
    if a.is_negative() {
        -BigInt::from(m)
    } else {
        BigInt::from(m)
    }
}

/// Oracle for to_fin_string: the fin form is the mantissa decimal with the
/// unit as a suffix, not the scaled value.
fn oracle_fin_string(a: &Amount) -> String {
    if a.is_zero() {
        return "0:0".to_owned();
    }
    let m = BigUint::from_bytes_be(a.byte()).to_string();
    format!(
        "{}{}:{}",
        if a.is_negative() { "-" } else { "" },
        m,
        a.unit()
    )
}

/// Wide random amount: mantissa 1..=127 bytes (weighted toward the u128
/// boundary and the 127-byte cap), random unit and sign.
fn random_wide_amount(lcg: &mut Lcg) -> Amount {
    let len = match lcg.pick(10) {
        0 => 15,
        1 => 16,
        2 => 17,
        3 => 18,
        4 => 31,
        5 => 63,
        6 => 127,
        _ => 1 + lcg.pick(127),
    };
    let mut v = vec![0u8; len];
    for b in v.iter_mut() {
        *b = lcg.byte();
    }
    v[0] |= 0x80; // canonical: msb nonzero
    let unit = lcg.pick(256) as u8;
    let neg = lcg.pick(2) == 0;
    let dist = if neg { -(v.len() as i8) } else { v.len() as i8 };
    Amount {
        unit,
        dist,
        byte: v,
    }
}

/// Independent oracle for to_unit_string (bases 1..=255): exact terminating
/// decimal of value/10^base from the BigUint magnitude (base 0 never reaches this path).
fn oracle_unit_string(a: &Amount, base: u8) -> String {
    debug_assert!(base > 0);
    if a.is_zero() {
        return "0".to_owned();
    }
    let m = oracle_magnitude(a); // M × 10^unit
    let mut s = if a.unit() >= base {
        (m / BigUint::from(10u8).pow(base as u32)).to_string()
    } else {
        let k = base as usize;
        let ms = m.to_string();
        let mut out = String::new();
        if ms.len() <= k {
            out.push_str("0.");
            out.push_str(&"0".repeat(k - ms.len()));
            out.push_str(&ms);
        } else {
            out.push_str(&ms[..ms.len() - k]);
            out.push('.');
            out.push_str(&ms[ms.len() - k..]);
        }
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
        out
    };
    if a.is_negative() {
        s.insert(0, '-');
    }
    s
}

fn oracle_cmp(a: &Amount, b: &Amount) -> Ordering {
    match (a.is_negative(), b.is_negative()) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (true, true) => oracle_mag_cmp(a, b).reverse(),
        (false, false) => oracle_mag_cmp(a, b),
    }
}

fn oracle_mag_cmp(a: &Amount, b: &Amount) -> Ordering {
    if a.is_zero() || b.is_zero() {
        return a.not_zero().cmp(&b.not_zero());
    }
    oracle_magnitude(a).cmp(&oracle_magnitude(b))
}
fn raw_amount(unit: u8, byte: Vec<u8>, negative: bool) -> Amount {
    let dist = if byte.is_empty() {
        0
    } else if negative {
        -(byte.len() as i8)
    } else {
        byte.len() as i8
    };
    Amount { unit, dist, byte }
}
