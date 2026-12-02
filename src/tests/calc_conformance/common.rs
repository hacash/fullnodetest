use std::fs;
use std::path::{Path, PathBuf};

use vm::calc::container::CalcContainer;
use vm::calc::{
    CALC_PROFILE_RV64IM, CALC_PROFILE_RV64IM_B, CALC_PROFILE_RV64IMC, CALC_PROFILE_RV64IMC_B,
    SpaceCap,
};

pub fn profile_byte(p: u8) -> u8 {
    match p {
        0 => CALC_PROFILE_RV64IM,
        1 => CALC_PROFILE_RV64IM_B,
        2 => CALC_PROFILE_RV64IMC,
        3 => CALC_PROFILE_RV64IMC_B,
        _ => panic!("profile {p} out of range"),
    }
}

pub fn conformance_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CALC_CONFORMANCE_DIR") {
        return PathBuf::from(d);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("conformance")
}

pub fn production_cap() -> SpaceCap {
    SpaceCap::new(0)
}

pub fn engine_cap() -> SpaceCap {
    SpaceCap {
        calc_mem_kib_max: vm::calc::container::CALC_MEM_KIB_ENGINE_MAX,
        calc_image_max: u16::MAX as usize * 8,
        ..SpaceCap::new(0)
    }
}

#[derive(Debug, Clone)]
pub struct OfficialImage {
    pub profile: u8,

    pub suite: String,

    pub name: String,
    pub elf: PathBuf,

    pub sig: Option<PathBuf>,

    pub expect_trap: bool,
}

impl OfficialImage {
    pub fn io_window(&self) -> (u16, u16) {
        if self.suite == "act" {
            (0, 4096)
        } else {
            (1024, 1024)
        }
    }

    pub fn pack(&self, cap: &SpaceCap) -> Result<CalcContainer, String> {
        let bytes = fs::read(&self.elf).map_err(|e| format!("read {}: {e}", self.elf.display()))?;
        let (input_max, output_max) = self.io_window();
        vm::calc::pack_elf_min_mem(
            cap,
            &bytes,
            profile_byte(self.profile),
            input_max,
            output_max,
        )
        .map_err(|e| format!("pack {}: {e:?}", self.elf.display()))
    }

    pub fn pack_direct_engine(&self) -> Result<CalcContainer, String> {
        let bytes = fs::read(&self.elf).map_err(|e| format!("read {}: {e}", self.elf.display()))?;
        let info = parse_elf(&bytes)?;
        let elf_off = |seg: &Segment| -> usize { seg.vaddr as usize };
        let _ = elf_off;

        let phoff = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
        let phentsize = u16::from_le_bytes(bytes[54..56].try_into().unwrap()) as usize;
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as usize;
        let mut segs = Vec::new();
        let mut guest_end: u64 = vm::calc::CALC_CODE_BASE;
        for i in 0..phnum {
            let o = phoff + i * phentsize;
            let p_type = u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
            if p_type != 1 {
                continue;
            }
            let flags = u32::from_le_bytes(bytes[o + 4..o + 8].try_into().unwrap());
            let p_offset = u64::from_le_bytes(bytes[o + 8..o + 16].try_into().unwrap()) as usize;
            let vaddr = u64::from_le_bytes(bytes[o + 16..o + 24].try_into().unwrap());
            let filesz = u64::from_le_bytes(bytes[o + 32..o + 40].try_into().unwrap()) as usize;
            let memsz = u64::from_le_bytes(bytes[o + 40..o + 48].try_into().unwrap());
            let data = &bytes[p_offset..p_offset + filesz];
            let exec = flags & 1 != 0;
            let write = flags & 2 != 0;
            use vm::calc::container::CalcSegment;
            let seg = if exec {
                CalcSegment::rx(vaddr as u32, data.to_vec())
            } else if write {
                CalcSegment::rw(vaddr as u32, data.to_vec(), memsz as u32)
            } else {
                CalcSegment::ro(vaddr as u32, data.to_vec())
            };
            guest_end = guest_end.max(vaddr + memsz);
            segs.push(seg);
        }
        segs.sort_by_key(|s| s.vaddr);
        let (input_max, output_max) = self.io_window();
        let mem_kib =
            vm::calc::container::min_mem_kib_for(guest_end, input_max as u64, output_max as u64)
                .ok_or_else(|| {
                    format!(
                        "{}: image cannot fit even under the engine memory ceiling",
                        self.elf.display()
                    )
                })?;
        let c = CalcContainer {
            profile: profile_byte(self.profile),
            mem_kib,
            entry: info.entry as u32,
            segs,
            input_max,
            output_max,
        };
        vm::calc::verify::verify_container_with_cap(&c, &engine_cap())
            .map_err(|e| format!("verify {}: {e:?}", self.elf.display()))?;
        Ok(c)
    }
}

pub fn discover(profile: u8) -> Vec<OfficialImage> {
    let mut out = Vec::new();
    let root = conformance_dir();
    let work = root
        .join("work")
        .join(format!("calc-p{profile}"))
        .join(format!("calc-p{profile}"));
    if work.is_dir() {
        let elfs = work.join("elfs");
        let build = work.join("build");
        for elf in walk(&elfs, "elf") {
            let name = elf.file_stem().unwrap().to_string_lossy().into_owned();
            let rel = elf.strip_prefix(&elfs).unwrap().parent().unwrap();
            let sig = walk_named(&build.join(rel), &format!("{name}.sig"));
            out.push(OfficialImage {
                profile,
                suite: "act".into(),
                name,
                elf,
                sig,
                expect_trap: false,
            });
        }
    }
    let rt = root.join("riscv-tests");
    if rt.is_dir() {
        for group_dir in sorted_entries(&rt) {
            let gname = group_dir
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if !gname.ends_with(&format!("-p{profile}")) {
                continue;
            }
            for elf in walk(&group_dir, "elf") {
                let name = elf.file_stem().unwrap().to_string_lossy().into_owned();
                let sig = elf.with_extension("sig");
                let sig = if sig.exists() { Some(sig) } else { None };
                let expect_trap = name.starts_with("rvc_ebreak") || name.starts_with("rvc_unimp");
                out.push(OfficialImage {
                    profile,

                    suite: format!("riscv-tests/{}", &gname[..gname.len() - 3]),
                    name,
                    elf,
                    sig,
                    expect_trap,
                });
            }
        }
    }
    out.sort_by(|a, b| (&a.suite, &a.name).cmp(&(&b.suite, &b.name)));
    out
}

fn sorted_entries(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match fs::read_dir(d) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

fn walk(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in sorted_entries(&d) {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|s| s.to_str()) == Some(ext) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn walk_named(dir: &Path, file: &str) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in sorted_entries(&d) {
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().and_then(|s| s.to_str()) == Some(file) {
                return Some(p);
            }
        }
    }
    None
}

fn rd_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
fn rd_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn rd_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

#[derive(Debug, Clone, Copy)]
pub struct Segment {
    pub vaddr: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct ElfInfo {
    pub entry: u64,
    pub segments: Vec<Segment>,
    pub begin_signature: Option<u64>,
    pub end_signature: Option<u64>,
}

pub fn parse_elf(bytes: &[u8]) -> Result<ElfInfo, String> {
    if bytes.len() < 64 || &bytes[0..4] != b"\x7fELF" {
        return Err("not an ELF".into());
    }
    if bytes[4] != 2 || bytes[5] != 1 || rd_u16(bytes, 18) != 243 {
        return Err("need ELF64LE RISC-V".into());
    }
    let entry = rd_u64(bytes, 24);
    let phoff = rd_u64(bytes, 32) as usize;
    let phentsize = rd_u16(bytes, 54) as usize;
    let phnum = rd_u16(bytes, 56) as usize;
    let mut segments = Vec::new();
    for i in 0..phnum {
        let o = phoff + i * phentsize;
        if o + 56 > bytes.len() {
            return Err("truncated phdr".into());
        }
        if rd_u32(bytes, o) != 1 {
            continue;
        }
        segments.push(Segment {
            vaddr: rd_u64(bytes, o + 16),
            filesz: rd_u64(bytes, o + 32),
            memsz: rd_u64(bytes, o + 40),
            flags: rd_u32(bytes, o + 4),
        });
    }
    let sym = elf_symbol(bytes, "begin_signature");
    let end = elf_symbol(bytes, "end_signature");
    Ok(ElfInfo {
        entry,
        segments,
        begin_signature: sym,
        end_signature: end,
    })
}

fn elf_symbol(bytes: &[u8], want: &str) -> Option<u64> {
    if bytes.len() < 64 {
        return None;
    }
    let e_shoff = rd_u64(bytes, 40) as usize;
    let e_shentsize = rd_u16(bytes, 58) as usize;
    let e_shnum = rd_u16(bytes, 60) as usize;
    if e_shentsize < 64 || e_shoff == 0 {
        return None;
    }
    let mut symtab = None;
    for i in 0..e_shnum {
        let o = e_shoff.checked_add(i * e_shentsize)?;
        if o + 64 > bytes.len() {
            return None;
        }
        if rd_u32(bytes, o + 4) == 2 {
            symtab = Some((
                rd_u64(bytes, o + 24) as usize,
                rd_u64(bytes, o + 32) as usize,
                rd_u64(bytes, o + 56) as usize,
                rd_u32(bytes, o + 40) as usize,
            ));
            break;
        }
    }
    let (sym_off, sym_size, ent, link) = symtab?;
    if ent < 24 {
        return None;
    }
    let stro = e_shoff.checked_add(link * e_shentsize)?;
    if stro + 40 > bytes.len() {
        return None;
    }
    let str_off = rd_u64(bytes, stro + 24) as usize;
    let str_size = rd_u64(bytes, stro + 32) as usize;
    if str_off + str_size > bytes.len() {
        return None;
    }
    let strs = &bytes[str_off..str_off + str_size];
    let mut p = 0;
    while p + ent <= sym_size {
        let so = sym_off + p;
        if so + 24 > bytes.len() {
            break;
        }
        let st_name = rd_u32(bytes, so) as usize;
        let st_value = rd_u64(bytes, so + 8);
        if st_name < strs.len() {
            let end = strs[st_name..]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(strs.len() - st_name);
            if let Ok(n) = std::str::from_utf8(&strs[st_name..st_name + end]) {
                if n == want {
                    return Some(st_value);
                }
            }
        }
        p += ent;
    }
    None
}

pub fn parse_sig(raw: &[u8]) -> Result<Vec<u8>, String> {
    let text = String::from_utf8_lossy(raw);
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let h = t.trim_start_matches("0x").trim_start_matches("0X");
        match h.len() {
            8 => out.extend_from_slice(
                &u32::from_str_radix(h, 16)
                    .map_err(|e| format!("sig line {i}: {e}"))?
                    .to_le_bytes(),
            ),
            16 => out.extend_from_slice(
                &u64::from_str_radix(h, 16)
                    .map_err(|e| format!("sig line {i}: {e}"))?
                    .to_le_bytes(),
            ),
            _ => return Err(format!("sig line {i}: bad width {}", h.len())),
        }
    }
    Ok(out)
}

pub fn load_sig(img: &OfficialImage) -> Result<Option<Vec<u8>>, String> {
    match &img.sig {
        None => Ok(None),
        Some(p) => {
            let raw = fs::read(p).map_err(|e| format!("read {}: {e}", p.display()))?;
            parse_sig(&raw).map(Some)
        }
    }
}
