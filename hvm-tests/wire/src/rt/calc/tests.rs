use super::*;

#[test]
fn hash_cycles_max_len_does_not_overflow() {
    // `u64::MAX` bytes must round up to a block count without wrapping
    // the `len + 63` pre-addition.
    for kind in [
        HashKind::Sha2,
        HashKind::Sha3,
        HashKind::Ripemd160,
        HashKind::Keccak256,
        HashKind::Blake2s256,
        HashKind::Blake2b256,
    ] {
        let cycles = kind.cycles(u64::MAX);
        assert!(cycles > 0);
    }
    // u64::MAX bytes: pricing must saturate, not wrap or panic.
    for kind in [HashKind::Sha2, HashKind::Sha3, HashKind::Ripemd160] {
        assert_eq!(kind.cycles(u64::MAX), u64::MAX);
    }
    // Exact block rounding on a non-saturating length: 2^40 bytes.
    assert_eq!(HashKind::Sha2.cycles(1 << 40), 64 + 96 * (1u64 << 34));
    // RIPEMD-160 must never be cheaper than SHA-256 (real relative cost).
    for blocks in [0u64, 1, 100, 1 << 40] {
        assert!(HashKind::Ripemd160.cycles(blocks * 64) >= HashKind::Sha2.cycles(blocks * 64));
    }
}

/// Known-answer vectors: an oracle independent of the `run_hash`
/// implementation (the digests are published constants, not computed by
/// the code under test).
#[test]
#[cfg(feature = "hash-kernels")]
fn run_hash_known_answers() {
    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }
    let abc = b"abc";
    for (kind, want) in [
        (
            HashKind::Sha2,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            HashKind::Sha3,
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532",
        ),
        (
            HashKind::Ripemd160,
            "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc",
        ),
        (
            HashKind::Keccak256,
            "4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45",
        ),
        (
            HashKind::Blake2s256,
            "508c5e8c327c14e2e1a72ba34eeb452f37458b209ed63a294d999b4c86675982",
        ),
        (
            HashKind::Blake2b256,
            "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319",
        ),
    ] {
        let mut out = vec![0u8; kind.digest_len() as usize];
        run_hash(kind, abc, &mut out);
        assert_eq!(out, hex(want), "{kind:?}");
    }
}

#[test]
fn ceil_div_max_numerator_does_not_overflow() {
    assert_eq!(ceil_div(u64::MAX, 4), 1u64 << 62);
    assert_eq!(ceil_div(u64::MAX, 1), u64::MAX);
    assert_eq!(ceil_div(0, 16), 0);
    assert_eq!(ceil_div(16, 16), 1);
    assert_eq!(ceil_div(17, 16), 2);
}

fn halt_text() -> Vec<u8> {
    let mut c = Vec::new();
    for w in [0x0000_0513u32, 0x0000_0593, 0x0000_0893, 0x0000_0073] {
        c.extend_from_slice(&w.to_le_bytes());
    }
    c
}

/// Minimal ELF64 LE RISC-V with PT_LOAD for `.text` and optional `.bss`.
fn synth_elf(bss_addr: u64, bss_size: u64, symbol: bool) -> Vec<u8> {
    let text = halt_text();
    let shstr = b"\0.text\0.bss\0.symtab\0.strtab\0.shstrtab\0";
    let strtab = if symbol {
        b"\0calc_entry\0".to_vec()
    } else {
        b"\0other\0".to_vec()
    };
    let mut sym = vec![0u8; 24];
    sym.extend_from_slice(&1u32.to_le_bytes());
    sym.extend_from_slice(&[0x12, 0]);
    sym.extend_from_slice(&1u16.to_le_bytes());
    sym.extend_from_slice(&container::CODE_BASE.to_le_bytes());
    sym.extend_from_slice(&0u64.to_le_bytes());

    let phnum: u16 = if bss_size > 0 { 2 } else { 1 };
    let mut body = vec![0u8; 64 + 56 * phnum as usize];
    let text_off = body.len() as u64;
    body.extend_from_slice(&text);
    let str_off = body.len() as u64;
    body.extend_from_slice(&strtab);
    let sym_off = body.len() as u64;
    body.extend_from_slice(&sym);
    let shstr_off = body.len() as u64;
    body.extend_from_slice(shstr);
    let shoff = body.len() as u64;

    let mut ph = |i: usize, typ: u32, flags: u32, off: u64, vaddr: u64, filesz: u64, memsz: u64| {
        let at = 64 + i * 56;
        body[at..at + 4].copy_from_slice(&typ.to_le_bytes());
        body[at + 4..at + 8].copy_from_slice(&flags.to_le_bytes());
        body[at + 8..at + 16].copy_from_slice(&off.to_le_bytes());
        body[at + 16..at + 24].copy_from_slice(&vaddr.to_le_bytes());
        body[at + 24..at + 32].copy_from_slice(&vaddr.to_le_bytes());
        body[at + 32..at + 40].copy_from_slice(&filesz.to_le_bytes());
        body[at + 40..at + 48].copy_from_slice(&memsz.to_le_bytes());
        body[at + 48..at + 56].copy_from_slice(&1u64.to_le_bytes());
    };
    ph(
        0,
        1,
        5,
        text_off,
        container::CODE_BASE,
        text.len() as u64,
        text.len() as u64,
    );
    if bss_size > 0 {
        ph(1, 1, 6, 0, bss_addr, 0, bss_size);
    }

    let mut sh = |name: u32,
                  typ: u32,
                  flags: u64,
                  addr: u64,
                  off: u64,
                  size: u64,
                  link: u32,
                  entsize: u64| {
        let mut h = Vec::new();
        h.extend_from_slice(&name.to_le_bytes());
        h.extend_from_slice(&typ.to_le_bytes());
        h.extend_from_slice(&flags.to_le_bytes());
        h.extend_from_slice(&addr.to_le_bytes());
        h.extend_from_slice(&off.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&link.to_le_bytes());
        h.extend_from_slice(&0u32.to_le_bytes());
        h.extend_from_slice(&4u64.to_le_bytes());
        h.extend_from_slice(&entsize.to_le_bytes());
        body.extend_from_slice(&h);
    };
    sh(0, 0, 0, 0, 0, 0, 0, 0);
    sh(
        1,
        1,
        6,
        container::CODE_BASE,
        text_off,
        text.len() as u64,
        0,
        0,
    );
    sh(7, 8, 3, bss_addr, 0, bss_size, 0, 0);
    sh(12, 2, 0, 0, sym_off, sym.len() as u64, 4, 24);
    sh(20, 3, 0, 0, str_off, strtab.len() as u64, 0, 0);
    sh(28, 3, 0, 0, shstr_off, shstr.len() as u64, 0, 0);

    body[0..4].copy_from_slice(b"\x7fELF");
    body[4] = 2;
    body[5] = 1;
    body[6] = 1;
    body[16..18].copy_from_slice(&2u16.to_le_bytes());
    body[18..20].copy_from_slice(&243u16.to_le_bytes());
    body[20..24].copy_from_slice(&1u32.to_le_bytes());
    let entry = if symbol { 0 } else { container::CODE_BASE };
    body[24..32].copy_from_slice(&entry.to_le_bytes());
    body[32..40].copy_from_slice(&64u64.to_le_bytes());
    body[40..48].copy_from_slice(&shoff.to_le_bytes());
    body[52..54].copy_from_slice(&64u16.to_le_bytes());
    body[54..56].copy_from_slice(&56u16.to_le_bytes());
    body[56..58].copy_from_slice(&phnum.to_le_bytes());
    body[58..60].copy_from_slice(&64u16.to_le_bytes());
    body[60..62].copy_from_slice(&6u16.to_le_bytes());
    body[62..64].copy_from_slice(&5u16.to_le_bytes());
    body
}

#[test]
fn layout_leaves_min_stack_above_guest_end() {
    let c = pack_code(
        &SpaceCap::new(0),
        container::CALC_PROFILE_RV64IM,
        5,
        container::CODE_BASE as u32,
        64,
        64,
        halt_text(),
    )
    .unwrap();
    let lay = c.layout();
    assert!(lay.fits());
    assert_eq!(lay.stack_top, lay.output_base);
    // The guard band [guest_end, guest_end + CALC_STACK_GUARD) sits
    // between the image and the stack.
    assert_eq!(lay.stack_bottom, c.guest_end() + CALC_STACK_GUARD);
    assert!(lay.stack_bottom + CALC_STACK_SIZE <= lay.stack_top);
}

#[test]
fn min_mem_kib_is_the_smallest_fitting_value() {
    let guest_end = container::CODE_BASE + halt_text().len() as u64;
    let kib = container::min_mem_kib_for(guest_end, 64, 64).expect("fits");
    assert!(kib >= container::CALC_MEM_KIB_MIN);
    let lay = container::compute_layout(guest_end, 64, 64, kib as u64 * 1024);
    assert!(lay.fits());
    if kib > container::CALC_MEM_KIB_MIN {
        let smaller = container::compute_layout(guest_end, 64, 64, (kib as u64 - 1) * 1024);
        assert!(!smaller.fits(), "kib-1 must not fit");
    }
}

#[test]
fn wide_mem_roundtrip_up_to_the_engine_ceiling() {
    let cap = SpaceCap {
        calc_mem_kib_max: 70_000,
        ..SpaceCap::new(0)
    };
    let c = pack_code(
        &cap,
        container::CALC_PROFILE_RV64IM,
        70_000,
        container::CODE_BASE as u32,
        16,
        16,
        halt_text(),
    )
    .unwrap();
    assert_eq!(c.mem_kib, 70_000);
    assert_eq!(c.layout().usable_len, 70_000 * 1024);
    let (decoded, used) = container::CalcContainer::decode(&c.encode().unwrap()).unwrap();
    assert_eq!(
        used,
        container::HEADER_LEN + container::SEG_HDR_LEN + halt_text().len()
    );
    assert_eq!(decoded.mem_kib, 70_000);
    let mut over = c.clone();
    over.mem_kib = container::CALC_MEM_KIB_ENGINE_MAX + 1;
    assert!(container::CalcContainer::decode(&over.encode().unwrap()).is_err());
}

fn with_extra_section(mut elf: Vec<u8>, typ: u32, flags: u64, size: u64) -> Vec<u8> {
    let shnum = u16::from_le_bytes(elf[60..62].try_into().unwrap());
    let mut hdr = vec![0u8; 64];
    hdr[4..8].copy_from_slice(&typ.to_le_bytes());
    hdr[8..16].copy_from_slice(&flags.to_le_bytes());
    hdr[32..40].copy_from_slice(&size.to_le_bytes());
    elf.extend_from_slice(&hdr);
    elf[60..62].copy_from_slice(&(shnum + 1).to_le_bytes());
    elf
}

#[test]
fn pack_elf_rejects_rela() {
    let data_base = container::CODE_BASE + halt_text().len() as u64;
    let base = synth_elf(data_base, 16, true);
    let rela = with_extra_section(base.clone(), 4, 0, 24);
    let err = pack_elf(&SpaceCap::new(0), &rela, 0, 4, 64, 64).unwrap_err();
    assert!(
        err.to_string().contains("relocation section not allowed"),
        "{err}"
    );
    let rel = with_extra_section(base, 9, 0, 16);
    let err = pack_elf(&SpaceCap::new(0), &rel, 0, 4, 64, 64).unwrap_err();
    assert!(
        err.to_string().contains("relocation section not allowed"),
        "{err}"
    );
}

#[test]
fn pack_reasons_preserve_vm_code_and_message() {
    let cap = SpaceCap::new(0);
    let elf = synth_elf(container::CODE_BASE + halt_text().len() as u64, 16, true);
    let edit = |offset: usize, byte: u8| {
        let mut changed = elf.clone();
        changed[offset] = byte;
        changed
    };
    let reject = |cap: &SpaceCap, bytes: &[u8], memory, output, expected| {
        let detail = pack_elf_detailed(cap, bytes, 0, Some(memory), 64, output).unwrap_err();
        let vm = pack_elf(cap, bytes, 0, memory, 64, output).unwrap_err();
        assert_eq!(detail.reason, expected, "{detail}");
        assert_eq!(detail.error.0, vm.0);
        assert_eq!(detail.error.1, vm.1);
        assert_eq!(detail.to_string(), vm.to_string());
    };
    use PackReason::*;
    reject(&cap, b"", 5, 64, MalformedElf);
    reject(&cap, &edit(16, 3), 5, 64, Linkage);
    reject(
        &cap,
        &with_extra_section(elf.clone(), 9, 0, 24),
        5,
        64,
        Relocation,
    );
    reject(&cap, &edit(64 + 4, 7), 5, 64, SegmentLayout);
    reject(&cap, &edit(48, 1), 5, 64, IsaProfile);
    reject(&cap, &edit(64 + 56 * 2, 0), 5, 64, Instruction);
    reject(&cap, &elf, 0, 64, Memory);
    reject(&cap, &elf, cap.calc_mem_kib_max + 1, 64, Memory);
    reject(&cap, &elf, 5, 0, Container);
    let tiny = SpaceCap {
        calc_image_max: 1,
        ..SpaceCap::new(0)
    };
    reject(&tiny, &elf, 5, 64, ImageSize);

    for memory in [Some(5), None] {
        let (image, wire) = pack_elf_detailed(&cap, &elf, 0, memory, 64, 64).unwrap();
        assert_eq!(image.encode().unwrap(), wire);
    }
}

#[test]
fn offline_elf_respects_verification_and_memory_limits() {
    let data_base = container::CODE_BASE + halt_text().len() as u64;
    let elf = synth_elf(data_base, 16, true);
    let cap = SpaceCap::new(0);
    let packed = pack_elf_min_mem(&cap, &elf, 0, 64, 64).unwrap();
    let direct = load_elf_direct(&cap, &elf, 0, None, 64, 64).unwrap();
    assert_eq!(direct.encode().unwrap(), packed.encode().unwrap());
    let oversized = cap.calc_mem_kib_max + 1;
    assert!(load_elf_direct(&cap, &elf, 0, Some(oversized), 64, 64).is_err());
    let relocated = with_extra_section(elf, 4, 0, 24);
    assert!(load_elf_direct(&cap, &relocated, 0, None, 64, 64).is_err());
}

#[test]
fn pack_elf_keeps_bss_off_chain_and_uses_calc_entry() {
    let data_base = container::CODE_BASE + halt_text().len() as u64;
    let ok = pack_elf(
        &SpaceCap::new(0),
        &synth_elf(data_base, 16, true),
        0,
        5,
        64,
        64,
    )
    .unwrap();
    assert_eq!(ok.entry, container::CODE_BASE as u32);
    assert_eq!(ok.first_rx_data(), halt_text());
    assert_eq!(ok.rw_filesz(), 0);
    assert_eq!(ok.layout().stack_bottom, data_base + 16 + CALC_STACK_GUARD);
    let min = pack_elf_min_mem(
        &SpaceCap::new(0),
        &synth_elf(data_base, 16, true),
        0,
        64,
        64,
    )
    .unwrap();
    assert!(min.layout().fits());
    assert!(min.mem_kib <= 8);
    let err = pack_elf(
        &SpaceCap::new(0),
        &synth_elf(data_base, 0x800, true),
        0,
        5,
        64,
        64,
    )
    .unwrap_err();
    assert!(err.to_string().contains("memory overflows"), "{err}");
    let from_ehdr = pack_elf(
        &SpaceCap::new(0),
        &synth_elf(data_base, 16, false),
        0,
        5,
        64,
        64,
    )
    .unwrap();
    assert_eq!(from_ehdr.entry, container::CODE_BASE as u32);
}

#[test]
fn pack_elf_accepts_phdr_only_and_rejects_et_dyn() {
    let data_base = container::CODE_BASE + halt_text().len() as u64;
    let mut stripped = synth_elf(data_base, 16, false);
    stripped[40..48].copy_from_slice(&0u64.to_le_bytes());
    stripped[60..62].copy_from_slice(&0u16.to_le_bytes());
    stripped[62..64].copy_from_slice(&0u16.to_le_bytes());
    let ok = pack_elf(&SpaceCap::new(0), &stripped, 0, 5, 64, 64).unwrap();
    assert_eq!(ok.entry, container::CODE_BASE as u32);
    let mut dyn_elf = synth_elf(data_base, 16, false);
    dyn_elf[16..18].copy_from_slice(&3u16.to_le_bytes());
    let err = pack_elf(&SpaceCap::new(0), &dyn_elf, 0, 4, 64, 64).unwrap_err();
    assert!(err.to_string().contains("ET_EXEC"), "{err}");
}
