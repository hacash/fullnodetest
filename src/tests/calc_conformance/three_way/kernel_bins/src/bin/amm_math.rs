#![no_std]
#![no_main]

include!("../wire.rs");

fn mul3div_floor_u128(x: u128, y: u128, c: u128, den: u128) -> u128 {
    let p = x * y;
    let q1 = p / den;
    let r1 = p % den;
    let qc = match q1.checked_mul(c) {
        Some(v) => v,
        None => guest_exit(90),
    };

    let r2 = (r1 * c) / den;
    match qc.checked_add(r2) {
        Some(v) => v,
        None => guest_exit(90),
    }
}

fn kernel(input: &[u8], out: &mut [u8]) -> usize {
    let mode = if input.is_empty() { 255u8 } else { input[0] };
    if input.len() < 25 {
        return zero_out(out, 8);
    }
    let a = be_u64(&input[1..9]);
    let b = be_u64(&input[9..17]);
    let c = be_u64(&input[17..25]);
    match mode {
        0 => {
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

        1 => {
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

        2 => {
            if b <= a || c == 0 {
                return zero_out(out, 8);
            }
            let den = (b - a) as u128 * 997;
            let q = mul3div_floor_u128(c as u128, a as u128, 1000, den);
            if q > (u64::MAX - 1) as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(q as u64 + 1).to_be_bytes());
            8
        }

        3 => {
            let sum = match b.checked_add(a) {
                Some(v) => v,
                None => guest_exit(90),
            };
            let den = sum as u128 * 1000;
            if den == 0 {
                return zero_out(out, 8);
            }
            let q = mul3div_floor_u128(c as u128, a as u128, 997, den);
            if q > u64::MAX as u128 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&(q as u64).to_be_bytes());
            8
        }

        4 => {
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
