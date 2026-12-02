#![no_std]
#![no_main]

include!("../wire.rs");

fn kernel(input: &[u8], out: &mut [u8]) -> usize {
    let mode = if input.is_empty() { 255u8 } else { input[0] };
    if input.len() < 25 {
        return zero_out(out, 8);
    }
    let spot = be_u64(&input[1..9]);
    let strike = be_u64(&input[9..17]);
    let is_call = be_u64(&input[17..25]);
    match mode {
        0 => {
            let v: u64 = if is_call == 1 {
                if spot > strike {
                    spot - strike
                } else {
                    0
                }
            } else if strike > spot {
                strike - spot
            } else {
                0
            };
            out[..8].copy_from_slice(&v.to_be_bytes());
            8
        }
        _ => zero_out(out, 8),
    }
}

include!("../boot.rs");
