use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use vm::calc::container::{CalcContainer, profile_has_bitmanip, profile_has_compressed};
use vm::calc::decode::{self, Inst};

use super::common;

pub(crate) fn form32_name(word: u32, inst: &Inst) -> &'static str {
    use vm::calc::decode::*;
    match inst {
        Inst::Lui { .. } => "lui",
        Inst::Auipc { .. } => "auipc",
        Inst::Jal { .. } => "jal",
        Inst::Jalr { .. } => "jalr",
        Inst::Branch { kind, .. } => match kind {
            BrKind::Eq => "beq",
            BrKind::Ne => "bne",
            BrKind::Lt => "blt",
            BrKind::Ge => "bge",
            BrKind::Ltu => "bltu",
            BrKind::Geu => "bgeu",
        },
        Inst::Load { op, .. } => match op {
            LoadOp::Lb => "lb",
            LoadOp::Lh => "lh",
            LoadOp::Lw => "lw",
            LoadOp::Ld => "ld",
            LoadOp::Lbu => "lbu",
            LoadOp::Lhu => "lhu",
            LoadOp::Lwu => "lwu",
        },
        Inst::Store { op, .. } => match op {
            StoreOp::Sb => "sb",
            StoreOp::Sh => "sh",
            StoreOp::Sw => "sw",
            StoreOp::Sd => "sd",
        },
        Inst::ImmAlu { op, .. } => match op {
            ImmAluOp::Addi => "addi",
            ImmAluOp::Slti => "slti",
            ImmAluOp::Sltiu => "sltiu",
            ImmAluOp::Xori => "xori",
            ImmAluOp::Ori => "ori",
            ImmAluOp::Andi => "andi",
            ImmAluOp::Addiw => "addiw",
        },
        Inst::ShiftImm { kind, word: w, .. } => match (kind, w) {
            (ShiftKind::Sll, false) => "slli",
            (ShiftKind::Srl, false) => "srli",
            (ShiftKind::Sra, false) => "srai",
            (ShiftKind::Sll, true) => "slliw",
            (ShiftKind::Srl, true) => "srliw",
            (ShiftKind::Sra, true) => "sraiw",
            (ShiftKind::Ror, false) => "rori",
            (ShiftKind::Ror, true) => "roriw",
        },
        Inst::RegAlu { op, .. } => match op {
            RegAluOp::Add => "add",
            RegAluOp::Sub => "sub",
            RegAluOp::Sll => "sll",
            RegAluOp::Slt => "slt",
            RegAluOp::Sltu => "sltu",
            RegAluOp::Xor => "xor",
            RegAluOp::Srl => "srl",
            RegAluOp::Sra => "sra",
            RegAluOp::Or => "or",
            RegAluOp::And => "and",
            RegAluOp::Mul => "mul",
            RegAluOp::Mulh => "mulh",
            RegAluOp::Mulhsu => "mulhsu",
            RegAluOp::Mulhu => "mulhu",
            RegAluOp::Div => "div",
            RegAluOp::Divu => "divu",
            RegAluOp::Rem => "rem",
            RegAluOp::Remu => "remu",
            RegAluOp::Addw => "addw",
            RegAluOp::Subw => "subw",
            RegAluOp::Sllw => "sllw",
            RegAluOp::Srlw => "srlw",
            RegAluOp::Sraw => "sraw",
            RegAluOp::Mulw => "mulw",
            RegAluOp::Divw => "divw",
            RegAluOp::Divuw => "divuw",
            RegAluOp::Remw => "remw",
            RegAluOp::Remuw => "remuw",
            RegAluOp::Adduw => "add.uw",
            RegAluOp::Sh1add => "sh1add",
            RegAluOp::Sh2add => "sh2add",
            RegAluOp::Sh3add => "sh3add",
            RegAluOp::Sh1adduw => "sh1add.uw",
            RegAluOp::Sh2adduw => "sh2add.uw",
            RegAluOp::Sh3adduw => "sh3add.uw",
            RegAluOp::Andn => "andn",
            RegAluOp::Orn => "orn",
            RegAluOp::Xnor => "xnor",
            RegAluOp::Rol => "rol",
            RegAluOp::Ror => "ror",
            RegAluOp::Rolw => "rolw",
            RegAluOp::Rorw => "rorw",
            RegAluOp::Min => "min",
            RegAluOp::Minu => "minu",
            RegAluOp::Max => "max",
            RegAluOp::Maxu => "maxu",
            RegAluOp::Bset => "bset",
            RegAluOp::Bclr => "bclr",
            RegAluOp::Binv => "binv",
            RegAluOp::Bext => "bext",
            RegAluOp::Clmul => "clmul",
            RegAluOp::Clmulh => "clmulh",
            RegAluOp::Clmulr => "clmulr",
        },
        Inst::UnAlu { op, .. } => match op {
            UnAluOp::Clz => "clz",
            UnAluOp::Ctz => "ctz",
            UnAluOp::Cpop => "cpop",
            UnAluOp::Sextb => "sext.b",
            UnAluOp::Sexth => "sext.h",
            UnAluOp::Zexth => "zext.h",
            UnAluOp::Orcb => "orc.b",
            UnAluOp::Rev8 => "rev8",
            UnAluOp::Clzw => "clzw",
            UnAluOp::Ctzw => "ctzw",
            UnAluOp::Cpopw => "cpopw",
        },
        Inst::BitImm { op, .. } => match op {
            BitImmOp::Set => "bseti",
            BitImmOp::Clr => "bclri",
            BitImmOp::Inv => "binvi",
            BitImmOp::Ext => "bexti",
        },
        Inst::Slliuw { .. } => "slli.uw",
        Inst::Fence => "fence",
        Inst::Ecall => "ecall",
        Inst::Trap => {
            if word == 0x0010_0073 {
                "ebreak"
            } else if word == 0xC000_1073 {
                "unimp"
            } else {
                "ebreak-like"
            }
        }
    }
}

pub(crate) fn c_name(half: u16) -> &'static str {
    let q = half & 0b11;
    let f3 = (half >> 13) & 0b111;
    let b12 = (half >> 12) & 1;
    let b1110 = (half >> 10) & 0b11;
    let f2 = (half >> 5) & 0b11;
    let rd = (half >> 7) & 0x1f;
    let rs2 = (half >> 2) & 0x1f;
    match (q, f3) {
        (0, 0) => {
            if half == 0 {
                "c.unimp"
            } else {
                "c.addi4spn"
            }
        }
        (0, 0b010) => "c.lw",
        (0, 0b011) => "c.ld",

        (0, 0b110) => "c.sw",
        (0, 0b111) => "c.sd",
        (1, 0) => {
            if rd == 0 {
                "c.nop"
            } else {
                "c.addi"
            }
        }
        (1, 0b001) => "c.addiw",
        (1, 0b010) => "c.li",
        (1, 0b011) => {
            if rd == 2 {
                "c.addi16sp"
            } else {
                "c.lui"
            }
        }
        (1, 0b100) => {
            if b1110 != 0b11 {
                match b1110 {
                    0b00 => "c.srli",
                    0b01 => "c.srai",
                    0b10 => "c.andi",
                    _ => "c.reserved",
                }
            } else if b12 == 0 {
                match f2 {
                    0b00 => "c.sub",
                    0b01 => "c.xor",
                    0b10 => "c.or",
                    _ => "c.and",
                }
            } else {
                match f2 {
                    0b00 => "c.subw",
                    0b01 => "c.addw",
                    _ => "c.reserved",
                }
            }
        }
        (1, 0b101) => "c.j",
        (1, 0b110) => "c.beqz",
        (1, 0b111) => "c.bnez",
        (2, 0) => "c.slli",
        (2, 0b010) => "c.lwsp",
        (2, 0b011) => "c.ldsp",
        (2, 0b100) => {
            if b12 == 0 {
                if rs2 == 0 { "c.jr" } else { "c.mv" }
            } else if half == 0x9002 {
                "c.ebreak"
            } else if rs2 == 0 {
                "c.jalr"
            } else {
                "c.add"
            }
        }
        (2, 0b110) => "c.swsp",
        (2, 0b111) => "c.sdsp",
        _ => "c.reserved",
    }
}

const BASE_FORMS: &[&str] = &[
    "lui", "auipc", "jal", "jalr", "beq", "bne", "blt", "bge", "bltu", "bgeu", "lb", "lh", "lw",
    "ld", "lbu", "lhu", "lwu", "sb", "sh", "sw", "sd", "addi", "slti", "sltiu", "xori", "ori",
    "andi", "slli", "srli", "srai", "slliw", "srliw", "sraiw", "add", "sub", "sll", "slt", "sltu",
    "xor", "srl", "sra", "or", "and", "addiw", "addw", "subw", "sllw", "srlw", "sraw", "mul",
    "mulh", "mulhsu", "mulhu", "div", "divu", "rem", "remu", "mulw", "divw", "divuw", "remw",
    "remuw", "fence", "ecall", "ebreak", "unimp",
];

const BITMANIP_FORMS: &[&str] = &[
    "add.uw",
    "sh1add",
    "sh2add",
    "sh3add",
    "sh1add.uw",
    "sh2add.uw",
    "sh3add.uw",
    "slli.uw",
    "andn",
    "orn",
    "xnor",
    "rol",
    "ror",
    "rolw",
    "rorw",
    "min",
    "minu",
    "max",
    "maxu",
    "clz",
    "ctz",
    "cpop",
    "sext.b",
    "sext.h",
    "zext.h",
    "orc.b",
    "rev8",
    "clzw",
    "ctzw",
    "cpopw",
    "rori",
    "roriw",
    "bset",
    "bclr",
    "binv",
    "bext",
    "bseti",
    "bclri",
    "binvi",
    "bexti",
    "clmul",
    "clmulh",
    "clmulr",
];

const C_FORMS: &[&str] = &[
    "c.addi4spn",
    "c.lw",
    "c.ld",
    "c.sw",
    "c.sd",
    "c.addi",
    "c.nop",
    "c.addiw",
    "c.li",
    "c.addi16sp",
    "c.lui",
    "c.srli",
    "c.srai",
    "c.andi",
    "c.sub",
    "c.xor",
    "c.or",
    "c.and",
    "c.subw",
    "c.addw",
    "c.j",
    "c.beqz",
    "c.bnez",
    "c.slli",
    "c.lwsp",
    "c.ldsp",
    "c.jr",
    "c.mv",
    "c.jalr",
    "c.add",
    "c.swsp",
    "c.sdsp",
    "c.ebreak",
    "c.unimp",
];

fn whitelist_for(profile: u8) -> Vec<&'static str> {
    let mut v: Vec<&str> = BASE_FORMS.to_vec();
    if profile_has_bitmanip(profile) {
        v.extend(BITMANIP_FORMS);
    }
    if profile_has_compressed(profile) {
        v.extend(C_FORMS);
    }
    v
}

fn executed_forms(c: &CalcContainer, trace: &[u64]) -> BTreeSet<String> {
    let rx: Vec<(u64, Vec<u8>)> = c
        .segs
        .iter()
        .filter(|s| s.flags & 1 != 0)
        .map(|s| (s.vaddr as u64, s.data.clone()))
        .collect();
    let profile = c.profile;
    let mut forms = BTreeSet::new();
    for &pc in trace {
        for (va, data) in &rx {
            if pc >= *va && pc < va + data.len() as u64 {
                let off = (pc - va) as usize;
                if let Ok((inst, len)) = decode::decode_at(data, off, profile) {
                    let name = if len == 2 {
                        let half = u16::from_le_bytes([data[off], data[off + 1]]);
                        c_name(half).to_string()
                    } else {
                        let w = u32::from_le_bytes([
                            data[off],
                            data[off + 1],
                            data[off + 2],
                            data[off + 3],
                        ]);
                        form32_name(w, &inst).to_string()
                    };
                    forms.insert(name);
                }
                break;
            }
        }
    }
    forms
}

fn matrix_forms(profile: u8) -> BTreeSet<String> {
    let mut f = BTreeSet::new();
    f.insert("ecall".to_string());
    f.insert("ebreak".to_string());

    f.insert("unimp".to_string());
    if profile_has_compressed(profile) {
        f.insert("c.unimp".to_string());
    }
    f
}

#[derive(Default)]
struct FormRow {
    covered_prod: BTreeSet<String>,
    covered_overcap: bool,
    matrix: bool,
}

fn run() -> (BTreeMap<String, FormRow>, BTreeMap<u8, BTreeSet<String>>) {
    let mut table: BTreeMap<String, FormRow> = BTreeMap::new();
    let mut per_profile: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    let mut mixed_streams_p3: Vec<String> = Vec::new();

    for profile in 0u8..=3 {
        let mut prof_forms = BTreeSet::new();
        for img in common::discover(profile) {
            let c = match img.pack(&common::production_cap()) {
                Ok(c) => c,
                Err(_) => {
                    let c = match img.pack_direct_engine() {
                        Ok(c) => c,
                        Err(_) => continue,
                    };
                    let cap = common::engine_cap();
                    let module = match vm::calc::verify::verify_container_with_cap(&c, &cap) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let (r, _, _, trace) =
                        vm::calc::interp::run_with_state(&module, &c, &[], 50_000_000);
                    if trace.is_empty() {
                        continue;
                    }
                    for f in executed_forms(&c, &trace) {
                        table.entry(f).or_default().covered_overcap = true;
                    }
                    continue;
                }
            };
            let cap = common::production_cap();
            let module = match vm::calc::verify::verify_container_with_cap(&c, &cap) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let (_, _, _, trace) = vm::calc::interp::run_with_state(&module, &c, &[], 50_000_000);
            let forms = executed_forms(&c, &trace);
            let has_c = forms.iter().any(|f| f.starts_with("c."));
            let has_b = forms.iter().any(|f| BITMANIP_FORMS.contains(&f.as_str()));
            if profile == 3 && has_c && has_b {
                mixed_streams_p3.push(format!("{}/{}", img.suite, img.name));
            }
            for f in forms.iter().cloned() {
                table
                    .entry(f)
                    .or_default()
                    .covered_prod
                    .insert(format!("{}/{}#p{}", img.suite, img.name, profile));
            }
            prof_forms.extend(forms);
        }

        for f in matrix_forms(profile) {
            table.entry(f.clone()).or_default().matrix = true;
            prof_forms.insert(f);
        }
        per_profile.insert(profile, prof_forms);
    }

    let mut report = String::new();
    let mut uncovered: Vec<&str> = Vec::new();
    let mut only_overcap: Vec<&str> = Vec::new();
    let mut covered = 0usize;
    let all_forms: Vec<&str> = whitelist_for(0)
        .into_iter()
        .chain(BITMANIP_FORMS.iter().copied())
        .chain(C_FORMS.iter().copied())
        .collect();
    for f in &all_forms {
        let admitted_somewhere = true;
        let row = table.get(*f);
        match row {
            Some(r) if !r.covered_prod.is_empty() || r.matrix => covered += 1,
            Some(r) if r.covered_overcap && r.covered_prod.is_empty() && !r.matrix => {
                only_overcap.push(f)
            }
            _ => uncovered.push(f),
        }
        let _ = admitted_somewhere;
    }
    report.push_str(&format!(
        "whitelist forms: {} total, {} executed by production-capacity images (+matrix), {} only over-cap, {} uncovered\n",
        all_forms.len(),
        covered,
        only_overcap.len(),
        uncovered.len()
    ));
    if !only_overcap.is_empty() {
        report.push_str(&format!("only-overcap: {}\n", only_overcap.join(", ")));
    }
    if !uncovered.is_empty() {
        report.push_str(&format!("UNCOVERED: {}\n", uncovered.join(", ")));
    }
    for p in 0u8..=3 {
        let wl = whitelist_for(p);
        let got = per_profile
            .get(&p)
            .map(|s| s.iter().filter(|f| wl.contains(&f.as_str())).count())
            .unwrap_or(0);
        report.push_str(&format!(
            "profile {p}: {got}/{} admitted whitelist forms executed\n",
            wl.len()
        ));
    }
    report.push_str(&format!(
        "profile 3 mixed compressed+bitmanip streams: {} images\n",
        mixed_streams_p3.len()
    ));
    if !mixed_streams_p3.is_empty() {
        report.push_str(&format!("  e.g. {}\n", mixed_streams_p3[0]));
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/calc-conformance");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("ledger.txt"), &report).expect("ledger write");
    eprintln!("{report}");

    (table, per_profile)
}

#[test]
fn coverage_ledger() {
    let (table, _per_profile) = run();
    let mut missing: Vec<String> = Vec::new();
    for (f, row) in &table {
        let _ = row;
        let _ = f;
    }

    let all_forms: Vec<&str> = whitelist_for(0)
        .into_iter()
        .chain(BITMANIP_FORMS.iter().copied())
        .chain(C_FORMS.iter().copied())
        .collect();
    let mut uncovered: Vec<&str> = Vec::new();
    for f in &all_forms {
        let row = table.get(*f);
        let ok = matches!(row, Some(r) if !r.covered_prod.is_empty() || r.matrix);
        if !ok {
            uncovered.push(f);
        }
    }
    assert!(
        uncovered.is_empty(),
        "coverage ledger is short by {} form(s): {}",
        uncovered.len(),
        uncovered.join(", ")
    );
}
