// fitshc: profile = rv64im
// fitshc: input_max = 1024
// fitshc: output_max = 1024

//! Multi-function rust kernel demo: one entry (`double`, named after the
//! fitsh declaration) plus free helper functions. The file is a plain module
//! included by the generated wrapper via `#[path] mod user` — anything legal
//! in a `no_std` module is legal here. Demonstrated here:
//!
//! * multiple functions in one kernel file (entry + `#[inline]` helper)
//! * safe-only code — every `unsafe` boundary lives in the generated wrapper
//! * `#[cfg(test)]` unit tests (host-only; the kernel build strips them)
//!
//! No `alloc` (no `Vec`/`String`/`Box`): the container has no allocator;
//! `core` only.

/// Output expansion factor: each input byte becomes `PAIR` consecutive bytes.
const PAIR: usize = 2;

#[inline]
fn widen_pair(byte: u8) -> [u8; PAIR] {
    [byte, byte]
}

/// Kernel entry (name must match the fitsh declaration / file stem).
/// Semantics pinned by `kernel.test.fitsh`: `double(0x..N)` → each byte
/// written twice, length `2 * min(N, out.len() / 2)`.
pub fn double(input: &[u8], out: &mut [u8]) -> usize {
    let n = input.len().min(out.len() / PAIR);
    for i in 0..n {
        let pair = widen_pair(input[i]);
        out[PAIR * i] = pair[0];
        out[PAIR * i + 1] = pair[1];
    }
    PAIR * n
}

#[cfg(test)]
mod host_tests {
    // Host-side unit tests: stripped from the kernel build (no test harness
    // in the container), but they compile under `cargo test` in a normal
    // host crate so kernel logic can be developed with `cargo test` first.
    #[test]
    fn pair_widening() {
        assert_eq!(super::widen_pair(0xAB), [0xAB, 0xAB]);
    }
}
