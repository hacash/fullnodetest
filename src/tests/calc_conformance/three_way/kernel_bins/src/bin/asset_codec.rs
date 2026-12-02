#![no_std]
#![no_main]

include!("../wire.rs");

fn kernel(input: &[u8], out: &mut [u8]) -> usize {
    let mode = if input.is_empty() { 255u8 } else { input[0] };
    match mode {
        0 => {
            if input.len() < 17 {
                return zero_out(out, 16);
            }
            out[..8].copy_from_slice(&input[1..9]);
            out[8..16].copy_from_slice(&input[9..17]);
            16
        }

        1 => {
            if input.len() < 9 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&input[1..9]);
            8
        }

        2 => {
            if input.len() != 17 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&input[1..9]);
            8
        }

        3 => {
            if input.len() != 17 {
                return zero_out(out, 8);
            }
            out[..8].copy_from_slice(&input[9..17]);
            8
        }

        4 => {
            if input.len() != 25 {
                return zero_out(out, 4);
            }
            let serial = be_u64(&input[1..9]);
            let expected = be_u64(&input[17..25]);
            let v: u32 = if serial == expected { 1 } else { 0 };
            out[..4].copy_from_slice(&v.to_be_bytes());
            4
        }
        _ => zero_out(out, 8),
    }
}

include!("../boot.rs");
