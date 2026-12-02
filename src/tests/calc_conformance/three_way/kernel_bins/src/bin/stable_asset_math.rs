#![no_std]
#![no_main]

include!("../wire.rs");

fn div_ceil_u128(k: u128, d: u128) -> u128 {
    let n = match k.checked_add(d - 1) {
        Some(v) => v,
        None => guest_exit(90),
    };
    n / d
}

fn checked_add(a: u128, b: u128) -> u128 {
    match a.checked_add(b) {
        Some(v) => v,
        None => guest_exit(90),
    }
}

fn checked_mul(a: u128, b: u128) -> u128 {
    match a.checked_mul(b) {
        Some(v) => v,
        None => guest_exit(90),
    }
}

fn kernel(input: &[u8], out: &mut [u8]) -> usize {
    let mode = if input.is_empty() { 255u8 } else { input[0] };
    if input.len() < 41 {
        return zero_out(out, 8);
    }
    let a = be_u64(&input[1..9]);
    let b = be_u64(&input[9..17]);
    let c = be_u64(&input[17..25]);
    let d = be_u64(&input[25..33]);
    let e = be_u64(&input[33..41]);
    match mode {
        0 => {
            let m = if a < b { a } else { b };
            out[..8].copy_from_slice(&m.to_be_bytes());
            8
        }

        1 => {
            if b == 0 || c == 0 {
                return zero_out(out, 8);
            }
            let q = (a as u128 * c as u128) / b as u128;
            if q > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(q as u64).to_be_bytes());
            8
        }

        2 => {
            let m = if a < b { a } else { b };
            out[..8].copy_from_slice(&m.to_be_bytes());
            8
        }

        3 => {
            if b == 0 || c == 0 {
                return zero_out(out, 8);
            }
            let q = (a as u128 * b as u128) / c as u128;
            if q > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(q as u64).to_be_bytes());
            8
        }

        4 => {
            if b == 0 || c == 0 || d >= 10000 || e == 0 {
                return zero_out(out, 8);
            }
            let in_eff = (a as u128 * (10000 - d) as u128) / 10000;
            if in_eff > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            let vin = checked_mul(b as u128, e as u128);
            let vout = checked_mul(c as u128, e as u128);
            let new_vin = checked_add(vin, checked_mul(in_eff, e as u128));
            if new_vin <= vin {
                return zero_out(out, 8);
            }
            let k = checked_mul(vin, vout);
            let new_vout = k / new_vin;
            if vout <= new_vout {
                return zero_out(out, 8);
            }
            let out_v = vout - new_vout;
            let res = out_v / e as u128;
            if res > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(res as u64).to_be_bytes());
            8
        }

        5 => {
            if b == 0 || c <= a || d >= 10000 || e == 0 {
                return zero_out(out, 8);
            }
            let vin = checked_mul(b as u128, e as u128);
            let vout = checked_mul(c as u128, e as u128);
            let out_v = checked_mul(a as u128, e as u128);
            let new_vout = vout - out_v;
            let k = checked_mul(vin, vout);
            let new_vin = div_ceil_u128(k, new_vout);
            if new_vin <= vin {
                return zero_out(out, 8);
            }
            let in_eff_v = new_vin - vin;
            let in_eff = in_eff_v / e as u128;
            if in_eff > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            let den = (10000 - d) as u128;
            let res = (in_eff * 10000 + den - 1) / den;
            if res > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(res as u64).to_be_bytes());
            8
        }

        6 => {
            if b == 0 {
                return zero_out(out, 8);
            }
            let q = (a as u128 * c as u128) / b as u128;
            if q > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(q as u64).to_be_bytes());
            8
        }
        _ => zero_out(out, 8),
    }
}

include!("../boot.rs");
