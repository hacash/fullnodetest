pub fn sx32(v: impl Into<u64>) -> u64 {
    let v: u64 = v.into();
    v as u32 as i32 as i64 as u64
}

fn sx8(v: u64) -> u64 {
    v as u8 as i8 as i64 as u64
}

fn sx16(v: u64) -> u64 {
    v as u16 as i16 as i64 as u64
}

pub fn ref_r(name: &str, a: u64, b: u64) -> u64 {
    match name {
        "add" => a.wrapping_add(b),
        "sub" => a.wrapping_sub(b),
        "sll" => a.wrapping_shl((b & 63) as u32),
        "slt" => ((a as i64) < (b as i64)) as u64,
        "sltu" => (a < b) as u64,
        "xor" => a ^ b,
        "srl" => a.wrapping_shr((b & 63) as u32),
        "sra" => ((a as i64).wrapping_shr((b & 63) as u32)) as u64,
        "or" => a | b,
        "and" => a & b,

        "mul" => a.wrapping_mul(b),
        "mulh" => (((a as i64 as i128) * (b as i64 as i128)) >> 64) as u64,
        "mulhsu" => (((a as i64 as i128) * (b as u128 as i128)) >> 64) as u64,
        "mulhu" => (((a as u128) * (b as u128)) >> 64) as u64,
        "div" => match b {
            0 => u64::MAX,
            _ if a == 0x8000000000000000 && b == u64::MAX => 0x8000000000000000,
            _ => ((a as i64).wrapping_div(b as i64)) as u64,
        },
        "divu" => match b {
            0 => u64::MAX,
            _ => a / b,
        },
        "rem" => match b {
            0 => a,
            _ if a == 0x8000000000000000 && b == u64::MAX => 0,
            _ => ((a as i64).wrapping_rem(b as i64)) as u64,
        },
        "remu" => match b {
            0 => a,
            _ => a % b,
        },

        "addw" => sx32(a.wrapping_add(b)),
        "subw" => sx32(a.wrapping_sub(b)),
        "sllw" => sx32(a.wrapping_shl((b & 31) as u32)),
        "srlw" => sx32((a as u32).wrapping_shr((b & 31) as u32)),
        "sraw" => sx32(((a as i32).wrapping_shr((b & 31) as u32)) as u32 as u64),
        "mulw" => sx32((a as i32).wrapping_mul(b as i32) as u32 as u64),
        "divw" => {
            let (x, y) = (a as i32, b as i32);
            sx32(match y {
                0 => u32::MAX,
                _ if x == i32::MIN && y == -1 => x as u32,
                _ => x.wrapping_div(y) as u32,
            } as u64)
        }
        "divuw" => {
            let (x, y) = (a as u32, b as u32);
            sx32(match y {
                0 => u32::MAX,
                _ => x / y,
            } as u64)
        }
        "remw" => {
            let (x, y) = (a as i32, b as i32);
            sx32(match y {
                0 => x as u32,
                _ if x == i32::MIN && y == -1 => 0,
                _ => x.wrapping_rem(y) as u32,
            } as u64)
        }
        "remuw" => {
            let (x, y) = (a as u32, b as u32);
            sx32(match y {
                0 => x,
                _ => x % y,
            } as u64)
        }

        "sh1add" => a.wrapping_shl(1).wrapping_add(b),
        "sh2add" => a.wrapping_shl(2).wrapping_add(b),
        "sh3add" => a.wrapping_shl(3).wrapping_add(b),
        "add.uw" => (a as u32 as u64).wrapping_add(b),
        "sh1add.uw" => (a as u32 as u64).wrapping_shl(1).wrapping_add(b),
        "sh2add.uw" => (a as u32 as u64).wrapping_shl(2).wrapping_add(b),
        "sh3add.uw" => (a as u32 as u64).wrapping_shl(3).wrapping_add(b),

        "andn" => a & !b,
        "orn" => a | !b,
        "xnor" => !(a ^ b),
        "rol" => a.rotate_left((b & 63) as u32),
        "ror" => a.rotate_right((b & 63) as u32),
        "rolw" => sx32((a as u32).rotate_left((b & 31) as u32)),
        "rorw" => sx32((a as u32).rotate_right((b & 31) as u32)),
        "min" => (a as i64).min(b as i64) as u64,
        "minu" => a.min(b),
        "max" => (a as i64).max(b as i64) as u64,
        "maxu" => a.max(b),
        "zext.h" => a as u16 as u64,

        "clmul" => clmul128(a, b) as u64,
        "clmulh" => (clmul128(a, b) >> 64) as u64,
        "clmulr" => ((clmul128(a, b) >> 63) & (u64::MAX as u128)) as u64,

        "bset" => a | (1u64.wrapping_shl((b & 63) as u32)),
        "bclr" => a & !(1u64.wrapping_shl((b & 63) as u32)),
        "binv" => a ^ (1u64.wrapping_shl((b & 63) as u32)),
        "bext" => (a.wrapping_shr((b & 63) as u32)) & 1,
        _ => panic!("ref_r: unknown form {name}"),
    }
}

fn clmul128(a: u64, b: u64) -> u128 {
    let mut r = 0u128;
    for i in 0..64 {
        if (b >> i) & 1 == 1 {
            r ^= (a as u128).wrapping_shl(i);
        }
    }
    r
}

pub fn ref_i(name: &str, a: u64, imm: i64) -> u64 {
    match name {
        "addi" => a.wrapping_add(imm as u64),
        "slti" => ((a as i64) < imm) as u64,

        "sltiu" => (a < imm as u64) as u64,
        "xori" => a ^ (imm as u64),
        "ori" => a | (imm as u64),
        "andi" => a & (imm as u64),
        "slli" => a.wrapping_shl((imm as u64 & 63) as u32),
        "srli" => a.wrapping_shr((imm as u64 & 63) as u32),
        "srai" => ((a as i64).wrapping_shr((imm as u64 & 63) as u32)) as u64,
        "addiw" => sx32(a.wrapping_add(imm as u64)),
        "slliw" => sx32(a.wrapping_shl((imm as u64 & 31) as u32)),
        "srliw" => sx32((a as u32).wrapping_shr((imm as u64 & 31) as u32)),
        "sraiw" => sx32(((a as i32).wrapping_shr((imm as u64 & 31) as u32)) as u32 as u64),

        "bseti" => a | (1u64.wrapping_shl((imm as u64 & 63) as u32)),
        "bclri" => a & !(1u64.wrapping_shl((imm as u64 & 63) as u32)),
        "binvi" => a ^ (1u64.wrapping_shl((imm as u64 & 63) as u32)),
        "bexti" => (a.wrapping_shr((imm as u64 & 63) as u32)) & 1,
        "rori" => a.rotate_right((imm as u64 & 63) as u32),
        "roriw" => sx32((a as u32).rotate_right((imm as u64 & 31) as u32)),

        "slli.uw" => (a as u32 as u64).wrapping_shl((imm as u64 & 63) as u32),
        _ => panic!("ref_i: unknown form {name}"),
    }
}

pub fn ref_unary(name: &str, a: u64) -> u64 {
    match name {
        "clz" => a.leading_zeros() as u64,
        "ctz" => a.trailing_zeros() as u64,
        "cpop" => a.count_ones() as u64,
        "clzw" => (a as u32).leading_zeros() as u64,
        "ctzw" => (a as u32).trailing_zeros() as u64,
        "cpopw" => (a as u32).count_ones() as u64,
        "sext.b" => sx8(a),
        "sext.h" => sx16(a),
        "rev8" => a.swap_bytes(),
        "zext.h" => a as u16 as u64,
        "orc.b" => {
            let mut r = 0u64;
            for i in 0..8 {
                if (a >> (8 * i)) & 0xff != 0 {
                    r |= 0xffu64 << (8 * i);
                }
            }
            r
        }
        _ => panic!("ref_unary: unknown form {name}"),
    }
}

pub fn ref_lui(imm20: u32) -> u64 {
    sx32((imm20 & 0xfffff) << 12)
}

pub fn ref_branch(name: &str, a: u64, b: u64) -> u64 {
    let taken = match name {
        "beq" => a == b,
        "bne" => a != b,
        "blt" => (a as i64) < (b as i64),
        "bge" => (a as i64) >= (b as i64),
        "bltu" => a < b,
        "bgeu" => a >= b,
        _ => panic!("ref_branch: unknown form {name}"),
    };
    taken as u64
}

pub fn ref_load(name: &str, pattern: &[u8], off: usize) -> u64 {
    assert!(off + 8 <= pattern.len(), "ref_load out of pattern");
    let le = |i: usize| pattern[i] as u64;
    match name {
        "lb" => sx8(le(off)),
        "lh" => sx16(le(off) | (le(off + 1) << 8)),
        "lw" => sx32(le(off) | (le(off + 1) << 8) | (le(off + 2) << 16) | (le(off + 3) << 24)),
        "ld" => (0..8).fold(0u64, |acc, i| acc | (le(off + i) << (8 * i))),
        "lbu" => le(off),
        "lhu" => le(off) | (le(off + 1) << 8),
        "lwu" => (0..4).fold(0u64, |acc, i| acc | (le(off + i) << (8 * i))),
        _ => panic!("ref_load: unknown form {name}"),
    }
}

pub fn ref_store(name: &str, val: u64, mem: &mut [u8], off: usize) {
    let bytes: Vec<u8> = match name {
        "sb" => vec![val as u8],
        "sh" => vec![val as u8, (val >> 8) as u8],
        "sw" => (0..4).map(|i| (val >> (8 * i)) as u8).collect(),
        "sd" => (0..8).map(|i| (val >> (8 * i)) as u8).collect(),
        _ => panic!("ref_store: unknown form {name}"),
    };
    mem[off..off + bytes.len()].copy_from_slice(&bytes);
}

pub fn golden32(w: u32) -> Option<&'static str> {
    let op = w & 0x7f;
    let f3 = (w >> 12) & 0x7;
    let rs2 = (w >> 20) & 0x1f;
    let f7 = w >> 25;
    let f6 = f7 >> 1;
    let sh5 = f7 & 1;
    Some(match (op, f3, f7) {
        (0b0110111, _, _) => "lui",
        (0b0010111, _, _) => "auipc",
        (0b1101111, _, _) => "jal",
        (0b1100111, 0b000, _) => "jalr",
        (0b1100011, 0b000, _) => "beq",
        (0b1100011, 0b001, _) => "bne",
        (0b1100011, 0b100, _) => "blt",
        (0b1100011, 0b101, _) => "bge",
        (0b1100011, 0b110, _) => "bltu",
        (0b1100011, 0b111, _) => "bgeu",
        (0b0000011, 0b000, _) => "lb",
        (0b0000011, 0b001, _) => "lh",
        (0b0000011, 0b010, _) => "lw",
        (0b0000011, 0b011, _) => "ld",
        (0b0000011, 0b100, _) => "lbu",
        (0b0000011, 0b101, _) => "lhu",
        (0b0000011, 0b110, _) => "lwu",
        (0b0100011, 0b000, _) => "sb",
        (0b0100011, 0b001, _) => "sh",
        (0b0100011, 0b010, _) => "sw",
        (0b0100011, 0b011, _) => "sd",
        (0b0010011, 0b000, _) => "addi",
        (0b0010011, 0b010, _) => "slti",
        (0b0010011, 0b011, _) => "sltiu",
        (0b0010011, 0b100, _) => "xori",
        (0b0010011, 0b110, _) => "ori",
        (0b0010011, 0b111, _) => "andi",

        (0b0010011, 0b001, _) if f6 == 0b000000 => "slli",
        (0b0010011, 0b001, 0b0110000) => match rs2 {
            0 => "clz",
            1 => "ctz",
            2 => "cpop",
            4 => "sext.b",
            5 => "sext.h",
            _ => return None,
        },
        (0b0010011, 0b001, _) if f6 == 0b001010 => "bseti",
        (0b0010011, 0b001, _) if f6 == 0b010010 => "bclri",
        (0b0010011, 0b001, _) if f6 == 0b011010 => "binvi",
        (0b0010011, 0b101, 0b0000000 | 0b0000001) => "srli",
        (0b0010011, 0b101, 0b0100000 | 0b0100001) => "srai",

        (0b0010011, 0b101, 0b0110101) if rs2 == 0b11000 => "rev8",
        (0b0010011, 0b101, 0b0010100) if rs2 == 0b00111 => "orc.b",
        (0b0010011, 0b101, _) if f6 == 0b011000 => "rori",
        (0b0010011, 0b101, _) if f6 == 0b010010 => "bexti",
        (0b0011011, 0b000, _) => "addiw",
        (0b0011011, 0b001, 0b0000000) => "slliw",

        (0b0011011, 0b001, 0b0110000) => match rs2 {
            0 => "clzw",
            1 => "ctzw",
            2 => "cpopw",
            _ => return None,
        },
        (0b0011011, 0b001, _) if f6 == 0b000010 => "slli.uw",
        (0b0011011, 0b101, 0b0000000) => "srliw",
        (0b0011011, 0b101, 0b0100000) => "sraiw",
        (0b0011011, 0b101, 0b0110000) => "roriw",
        (0b0110011, 0b000, 0b0000000) => "add",
        (0b0110011, 0b001, 0b0000000) => "sll",
        (0b0110011, 0b010, 0b0000000) => "slt",
        (0b0110011, 0b011, 0b0000000) => "sltu",
        (0b0110011, 0b100, 0b0000000) => "xor",
        (0b0110011, 0b101, 0b0000000) => "srl",
        (0b0110011, 0b110, 0b0000000) => "or",
        (0b0110011, 0b111, 0b0000000) => "and",
        (0b0110011, 0b000, 0b0100000) => "sub",
        (0b0110011, 0b101, 0b0100000) => "sra",
        (0b0110011, 0b100, 0b0100000) => "xnor",
        (0b0110011, 0b110, 0b0100000) => "orn",
        (0b0110011, 0b111, 0b0100000) => "andn",
        (0b0110011, 0b100, 0b0000101) => "min",
        (0b0110011, 0b101, 0b0000101) => "minu",
        (0b0110011, 0b110, 0b0000101) => "max",
        (0b0110011, 0b111, 0b0000101) => "maxu",
        (0b0110011, f3, 0b0000001) => match f3 {
            0 => "mul",
            1 => "mulh",
            2 => "mulhsu",
            3 => "mulhu",
            4 => "div",
            5 => "divu",
            6 => "rem",
            _ => "remu",
        },
        (0b0110011, 0b010, 0b0010000) => "sh1add",
        (0b0110011, 0b100, 0b0010000) => "sh2add",
        (0b0110011, 0b110, 0b0010000) => "sh3add",
        (0b0110011, 0b001, 0b0110000) => "rol",
        (0b0110011, 0b101, 0b0110000) => "ror",
        (0b0111011, 0b000, 0b0000100) => "add.uw",
        (0b0110011, 0b001, 0b0000101) => "clmul",
        (0b0110011, 0b011, 0b0000101) => "clmulh",
        (0b0110011, 0b010, 0b0000101) => "clmulr",
        (0b0110011, 0b001, 0b0010100) => "bset",
        (0b0110011, 0b001, 0b0100100) => "bclr",
        (0b0110011, 0b001, 0b0110100) => "binv",
        (0b0110011, 0b101, 0b0100100) => "bext",
        (0b0111011, 0b000, 0b0000000) => "addw",
        (0b0111011, 0b001, 0b0000000) => "sllw",
        (0b0111011, 0b101, 0b0000000) => "srlw",
        (0b0111011, 0b000, 0b0100000) => "subw",
        (0b0111011, 0b101, 0b0100000) => "sraw",
        (0b0111011, f3, 0b0000001) => match f3 {
            0 => "mulw",
            4 => "divw",
            5 => "divuw",
            6 => "remw",
            7 => "remuw",
            _ => return None,
        },
        (0b0111011, 0b010, 0b0010000) => "sh1add.uw",
        (0b0111011, 0b100, 0b0010000) => "sh2add.uw",
        (0b0111011, 0b110, 0b0010000) => "sh3add.uw",
        (0b0111011, 0b001, 0b0110000) => "rolw",
        (0b0111011, 0b101, 0b0110000) => "rorw",
        (0b0111011, 0b100, 0b0000100) if rs2 == 0 => "zext.h",
        (0b0111011, 0b100, 0b0000100) => return None,
        (0b0001111, 0b000, _) => "fence",

        (0b1110011, _, _) => match w {
            0x00000073 => "ecall",
            0x00100073 => "ebreak",
            0xC0001073 => "unimp",
            _ => return None,
        },
        _ => {
            let _ = (sh5, f6);
            return None;
        }
    })
}

pub fn golden16(h: u16) -> Option<&'static str> {
    if h == 0 {
        return Some("c.unimp");
    }
    let q = h & 0b11;
    let f3 = (h >> 13) & 0b111;
    let rd = (h >> 7) & 0x1f;
    let rs2 = (h >> 2) & 0x1f;
    let b12 = (h >> 12) & 1;
    let f2q1 = (h >> 10) & 0b11;
    let f2 = (h >> 5) & 0b11;
    let nzuimm5 = (h >> 5) & 0xff;
    Some(match (q, f3) {
        (0, 0b000) => {
            if nzuimm5 != 0 {
                "c.addi4spn"
            } else {
                return None;
            }
        }
        (0, 0b010) => "c.lw",
        (0, 0b011) => "c.ld",
        (0, 0b110) => "c.sw",
        (0, 0b111) => "c.sd",

        (1, 0b000) => {
            if rd == 0 {
                "c.nop"
            } else {
                "c.addi"
            }
        }
        (1, 0b001) => {
            if rd != 0 {
                "c.addiw"
            } else {
                return None;
            }
        }
        (1, 0b010) => "c.li",
        (1, 0b011) => {
            if rd == 2 {
                "c.addi16sp"
            } else {
                "c.lui"
            }
        }
        (1, 0b100) => match f2q1 {
            0b00 => "c.srli",
            0b01 => "c.srai",
            0b10 => "c.andi",
            _ => match (b12, f2) {
                (0, 0b00) => "c.sub",
                (0, 0b01) => "c.xor",
                (0, 0b10) => "c.or",
                (0, 0b11) => "c.and",
                (1, 0b00) => "c.subw",
                (1, 0b01) => "c.addw",
                _ => return None,
            },
        },
        (1, 0b101) => "c.j",
        (1, 0b110) => "c.beqz",
        (1, 0b111) => "c.bnez",
        (2, 0b000) => "c.slli",
        (2, 0b010) => {
            if rd != 0 {
                "c.lwsp"
            } else {
                return None;
            }
        }
        (2, 0b011) => "c.ldsp",
        (2, 0b100) => {
            if b12 == 0 {
                if rs2 == 0 {
                    if rd == 0 { return None } else { "c.jr" }
                } else {
                    "c.mv"
                }
            } else if h == 0x9002 {
                "c.ebreak"
            } else if rs2 == 0 {
                if rd == 0 { return None } else { "c.jalr" }
            } else {
                "c.add"
            }
        }
        (2, 0b110) => "c.swsp",
        (2, 0b111) => "c.sdsp",
        _ => return None,
    })
}

pub enum DecodeKind16 {
    Form(&'static str),
    Trap,
    Invalid,
}

pub fn golden16_kind(h: u16) -> DecodeKind16 {
    match golden16(h) {
        Some("c.unimp") | Some("c.ebreak") => DecodeKind16::Trap,
        Some(n) => DecodeKind16::Form(n),
        None => DecodeKind16::Invalid,
    }
}
