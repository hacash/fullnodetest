#[cfg(test)]
mod elf_sections_tests {
    use super::*;

    /// Build a minimal ELF64: 64-byte header plus one raw 64-byte section
    /// header per entry of `shs`, with `shstrndx` stored as e_shstrndx.
    fn elf64(shstrndx: u16, shs: &[[u8; 64]]) -> Vec<u8> {
        let mut b = vec![0u8; 64 + 64 * shs.len()];
        b[0..8].copy_from_slice(b"\x7fELF\x02\x01\x01\x00");
        b[16..18].copy_from_slice(&2u16.to_le_bytes()); // e_type = EXEC
        b[18..20].copy_from_slice(&243u16.to_le_bytes()); // e_machine = RISC-V
        b[40..48].copy_from_slice(&64u64.to_le_bytes()); // e_shoff
        b[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
        b[60..62].copy_from_slice(&(shs.len() as u16).to_le_bytes()); // e_shnum
        b[62..64].copy_from_slice(&shstrndx.to_le_bytes()); // e_shstrndx
        for (i, sh) in shs.iter().enumerate() {
            let at = 64 + i * 64;
            b[at..at + 64].copy_from_slice(sh);
        }
        b
    }

    fn shdr(name_off: u32, stype: u32, offset: u64, size: u64) -> [u8; 64] {
        let mut s = [0u8; 64];
        s[0..4].copy_from_slice(&name_off.to_le_bytes());
        s[4..8].copy_from_slice(&stype.to_le_bytes());
        s[24..32].copy_from_slice(&offset.to_le_bytes());
        s[32..40].copy_from_slice(&size.to_le_bytes());
        s
    }

    #[test]
    fn section_names_read_from_a_wellformed_strtab() {
        // header + 2 section headers, then the string table "\0name\0"
        let mut bytes = elf64(0, &[shdr(0, 3, 192, 6), shdr(1, 1, 0, 0)]);
        bytes.extend_from_slice(b"\0name\0");
        let elf = parse_elf64(&bytes).unwrap();
        assert_eq!(elf_section_name(&bytes, &elf, 0), ""); // offset 0 -> empty
        assert_eq!(elf_section_name(&bytes, &elf, 1), "name");
    }

    /// Regression: a malformed ELF whose shstrtab offset (or a section's
    /// name offset) points past the end of the file used to panic on the
    /// bare slice (`range start index ... out of range`) in the sections
    /// view. Out-of-range names now render as empty strings, matching the
    /// missing-shstrtab fallback in the same function.
    #[test]
    fn section_names_past_the_file_are_empty_not_a_panic() {
        // strtab offset 0x1000 lies beyond the 192-byte file (the D1 probe).
        let bytes = elf64(0, &[shdr(0, 3, 0x1000, 16), shdr(0, 1, 0, 0)]);
        let elf = parse_elf64(&bytes).unwrap();
        assert_eq!(elf_section_name(&bytes, &elf, 0), "");
        assert_eq!(elf_section_name(&bytes, &elf, 1), "");

        // Same failure via a huge name_off inside an in-range strtab.
        let bytes = elf64(0, &[shdr(0, 3, 0, 16), shdr(0xFFFFFFF0, 1, 0, 0)]);
        let elf = parse_elf64(&bytes).unwrap();
        assert_eq!(elf_section_name(&bytes, &elf, 1), "");
    }

    /// `fitshc show <file> --as sections` (the CLI surface of the probe)
    /// survives the malformed ELF instead of panicking with exit 101.
    #[test]
    fn show_elf_sections_survives_malformed_strtab() {
        let dir = std::env::temp_dir().join(format!("fitshc_badelf_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("badelf.elf");
        std::fs::write(&path, elf64(0, &[shdr(0, 3, 0x1000, 16), shdr(0, 1, 0, 0)])).unwrap();
        show_elf(&path, "badelf.elf", "sections", false, false)
            .expect("sections view must not panic");
        std::fs::remove_dir_all(&dir).ok();
    }
}
