#[inline(never)]
pub fn guest_exit(code: u64) -> ! {
    unsafe {
        core::arch::asm!(
            "li a7, 0",
            "li a1, 0",
            "ecall",
            in("a0") code,
            options(noreturn)
        );
    }
}

#[inline]
pub fn be_u64(b: &[u8]) -> u64 {
    let mut v = [0u8; 8];
    v.copy_from_slice(&b[..8]);
    u64::from_be_bytes(v)
}

#[inline]
pub fn zero_out(out: &mut [u8], n: usize) -> usize {
    for i in 0..n {
        out[i] = 0;
    }
    n
}

#[inline]
pub fn muldiv_u64(x: u64, y: u64, z: u64) -> Option<u64> {
    if z == 0 {
        guest_exit(90);
    }
    let q = (x as u128 * y as u128) / z as u128;
    if q > u64::MAX as u128 {
        None
    } else {
        Some(q as u64)
    }
}

#[inline]
pub fn muldiv_ceil_u64(x: u64, y: u64, z: u64) -> Option<u64> {
    if z == 0 {
        guest_exit(90);
    }
    let p = x as u128 * y as u128;
    let q = (p + (z as u128 - 1)) / z as u128;
    if q > u64::MAX as u128 {
        None
    } else {
        Some(q as u64)
    }
}
