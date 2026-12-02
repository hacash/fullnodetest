// fitshc: profile = rv64im
// fitshc: input_max = 1024
// fitshc: output_max = 1024

//! Multi-function rust kernel demo: one entry (`checksum`, named after the
//! fitsh declaration) plus free helper functions. The file is a plain module
//! included by the generated wrapper via `#[path] mod user` — anything legal
//! in a `no_std` module is legal here. Demonstrated mechanisms:
//!
//! * `const fn`-computed table baked into `.rodata` (`static CRC_TABLE`)
//! * `macro_rules!` evaluated at compile time (`round_up_4!` → `DIGEST_LEN`)
//! * traits with static dispatch (`fold<T: Digest>`) + an enum carrying the
//!   strategy state (`Digestor`) — dynamic selection without fat pointers
//! * `#[inline]` helpers, doc comments, `#[cfg(test)]` unit tests (host-only;
//!   the kernel build strips them, they type-check under a host `cargo test`)
//! * safe-only code: the wrapper owns every `unsafe` boundary
//!
//! No `alloc` (no `Vec`/`String`/`Box`): the container has no allocator;
//! `core` only. Keep the image small — the chain caps it at deploy time.

const POLY: u32 = 0xEDB8_8320;
const FNV_OFFSET: u32 = 0x811C_9DC5;
const FNV_PRIME: u32 = 0x0100_0193;

/// Compile-time CRC32 (IEEE) lookup table — the classic `const fn` idiom:
/// the whole 256-entry table folds into `.rodata` and costs no init code.
const fn crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc32_table();

/// Macro demo: expanded during type check, constant-folded at compile time —
/// `DIGEST_LEN` below is literally `4` to the optimizer.
macro_rules! round_up_4 {
    ($n:expr) => {
        ($n + 3) & !3usize
    };
}

const DIGEST_LEN: usize = round_up_4!(4);

trait Digest {
    fn update(&mut self, byte: u8);
    fn finish(&self) -> u32;
}

struct Crc32 {
    state: u32,
}

impl Digest for Crc32 {
    #[inline]
    fn update(&mut self, byte: u8) {
        self.state = CRC_TABLE[((self.state ^ byte as u32) & 0xFF) as usize] ^ (self.state >> 8);
    }
    fn finish(&self) -> u32 {
        !self.state
    }
}

struct Fnv1a {
    state: u32,
}

impl Digest for Fnv1a {
    #[inline]
    fn update(&mut self, byte: u8) {
        self.state = self.state.wrapping_mul(FNV_PRIME) ^ byte as u32;
    }
    fn finish(&self) -> u32 {
        self.state
    }
}

/// Enum-as-strategy: the selected algorithm and its state live in one word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Strategy {
    Crc32,
    Fnv1a,
}

enum Digestor {
    Crc32(Crc32),
    Fnv1a(Fnv1a),
}

impl Digestor {
    fn new(strategy: Strategy) -> Digestor {
        match strategy {
            Strategy::Crc32 => Digestor::Crc32(Crc32 { state: !0 }),
            Strategy::Fnv1a => Digestor::Fnv1a(Fnv1a { state: FNV_OFFSET }),
        }
    }
}

impl Digest for Digestor {
    fn update(&mut self, byte: u8) {
        match self {
            Digestor::Crc32(d) => d.update(byte),
            Digestor::Fnv1a(d) => d.update(byte),
        }
    }
    fn finish(&self) -> u32 {
        match self {
            Digestor::Crc32(d) => d.finish(),
            Digestor::Fnv1a(d) => d.finish(),
        }
    }
}

/// Generic static dispatch: one monomorphized copy per call-site type.
fn digest_with<T: Digest>(mut d: T, data: &[u8]) -> u32 {
    for &b in data {
        d.update(b);
    }
    d.finish()
}

/// Generic free-function helper (the "multiple functions" part): a strategy
/// byte-pair digest over `input`, written little-endian into `out`.
fn digest_pair(input: &[u8]) -> [u32; 2] {
    let crc = digest_with(Digestor::new(Strategy::Crc32), input);
    let fnv = digest_with(Digestor::new(Strategy::Fnv1a), input);
    [crc, fnv]
}

#[inline]
fn put_u32_le(out: &mut [u8], offset: usize, v: u32) {
    out[offset] = v as u8;
    out[offset + 1] = (v >> 8) as u8;
    out[offset + 2] = (v >> 16) as u8;
    out[offset + 3] = (v >> 24) as u8;
}

/// Kernel entry (name must match the fitsh declaration / file stem).
/// Output layout: `[0..4]` CRC32 (IEEE, little-endian), `[4..8]` FNV-1a.
pub fn checksum(input: &[u8], out: &mut [u8]) -> usize {
    if out.len() < 2 * DIGEST_LEN {
        return 0;
    }
    let pair = digest_pair(input);
    put_u32_le(out, 0, pair[0]);
    put_u32_le(out, 4, pair[1]);
    2 * DIGEST_LEN
}

#[cfg(test)]
mod host_tests {
    // Host-side unit tests: stripped from the kernel build (no test harness
    // in the container), but they compile under `cargo test` in a normal
    // host crate so kernel logic can be developed with `cargo test` first.
    #[test]
    fn crc_table_known_entries() {
        assert_eq!(super::CRC_TABLE[0], 0x0000_0000);
        assert_eq!(super::CRC_TABLE[1], 0x7707_3096);
    }

    #[test]
    fn digest_len_is_four() {
        assert_eq!(super::DIGEST_LEN, 4);
    }
}
