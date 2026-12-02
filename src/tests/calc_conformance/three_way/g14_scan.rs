use std::collections::{BTreeSet, HashSet};

use super::census;
use super::coverage_matrix;
use vm::ValueTy;
use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::{self, Rv64Mode};
use vm::lang::Tokenizer;

const MODES: [Rv64Mode; 3] = [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap];

fn mode_name(m: Rv64Mode) -> &'static str {
    match m {
        Rv64Mode::Im => "Im",
        Rv64Mode::Imc => "Imc",
        Rv64Mode::ImcRemap => "ImcRemap",
    }
}

fn meta(m: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode: m,
        ..Default::default()
    }
}

fn frontend(body: &str) -> Result<vm::ir::IRNodeArray, String> {
    let tokens = Tokenizer::new(body.as_bytes())
        .parse()
        .map_err(|e| format!("frontend(tokenize): {e}"))?;
    let (ir, _, _) = vm::fitshc::compile_body(
        tokens,
        vec![("data".to_string(), ValueTy::Bytes)],
        &[],
        &[],
        false,
    )
    .map_err(|e| format!("frontend(compile): {e}"))?;
    Ok(ir)
}

fn children(node: &dyn vm::ir::IRNode) -> Vec<&dyn vm::ir::IRNode> {
    fn push<'a>(out: &mut Vec<&'a dyn vm::ir::IRNode>, b: &'a Box<dyn vm::ir::IRNode>) {
        out.push(&**b);
    }
    let any = node.as_any();
    let mut out = Vec::new();
    if let Some(n) = any.downcast_ref::<vm::ir::IRNodeWrapOne>() {
        push(&mut out, &n.node);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeSingle>() {
        push(&mut out, &n.subx);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeDouble>() {
        push(&mut out, &n.subx);
        push(&mut out, &n.suby);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeTriple>() {
        push(&mut out, &n.subx);
        push(&mut out, &n.suby);
        push(&mut out, &n.subz);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeQuad>() {
        push(&mut out, &n.subx);
        push(&mut out, &n.suby);
        push(&mut out, &n.subz);
        push(&mut out, &n.subw);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeQuint>() {
        push(&mut out, &n.suba);
        push(&mut out, &n.subb);
        push(&mut out, &n.subc);
        push(&mut out, &n.subd);
        push(&mut out, &n.sube);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeParamsSingle>() {
        push(&mut out, &n.subx);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeParam1Single>() {
        push(&mut out, &n.subx);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeParam2Single>() {
        push(&mut out, &n.subx);
    } else if let Some(n) = any.downcast_ref::<vm::ir::IRNodeArray>() {
        for s in &n.subs {
            push(&mut out, s);
        }
    }
    out
}

#[derive(Default)]
struct IrFacts {
    ops: BTreeSet<String>,
    has_irifr: bool,
    has_choose: bool,
    has_xop: bool,

    has_pair: bool,
}

fn ir_facts(body: &str) -> Result<IrFacts, String> {
    let ir = frontend(body)?;
    let mut f = IrFacts::default();
    fn walk(node: &dyn vm::ir::IRNode, f: &mut IrFacts) {
        let name = match vm::Bytecode::try_from_u8(node.bytecode()) {
            Ok(b) => format!("{b:?}"),
            Err(_) => return,
        };
        match name.as_str() {
            "IRIFR" => f.has_irifr = true,
            "CHOOSE" => f.has_choose = true,
            "XOP" => f.has_xop = true,
            _ => {}
        }
        if let Some(arr) = node.as_any().downcast_ref::<vm::ir::IRNodeArray>() {
            for w in arr.subs.windows(2) {
                let a = vm::Bytecode::try_from_u8(w[0].bytecode()).ok();
                let b = vm::Bytecode::try_from_u8(w[1].bytecode()).ok();
                use vm::Bytecode as B;
                if a == Some(B::REMOVE) && b == Some(B::INSERT) {
                    f.has_pair = true;
                }
            }
        }
        f.ops.insert(name);
        for c in children(node) {
            walk(c, f);
        }
    }
    walk(&ir, &mut f);
    Ok(f)
}

fn lower_dbg(
    body: &str,
    m: Rv64Mode,
) -> Result<(vm::ir::rv64::Rv64Lowered, vm::ir::rv64::LowerDbg), String> {
    let ir = frontend(body)?;
    vm::ir::rv64::lower_body_mode_arena_dbg(&ir, true, m, vm::ir::rv64::ARENA_SIZE_MAX)
        .map_err(|e| format!("lower {m:?}: {e}"))
}

fn listing_facts(
    code: &[u8],
    m: Rv64Mode,
    pool_base: Option<u8>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    use vm::calc::decode::{ImmAluOp, Inst, LoadOp, RegAluOp, decode_at};
    let profile = meta(m).profile_byte();
    let mn = mode_name(m);
    let mut off = 0usize;
    let mut offs = Vec::new();
    let mut insts = Vec::new();
    while off < code.len() {
        let (inst, len) = match decode_at(code, off, profile) {
            Ok(x) => x,
            Err(_) => return (BTreeSet::new(), BTreeSet::new()),
        };
        offs.push(off);
        insts.push(inst);
        off += len as usize;
    }
    let mut tiers = BTreeSet::new();
    let mut sites = BTreeSet::new();
    let mut add_tier = |t: &str| {
        tiers.insert(format!("{t}:{mn}"));
    };
    for (i, inst) in insts.iter().enumerate() {
        match inst {
            Inst::Branch { .. } => {
                let len = if offs.get(i + 1).is_some() {
                    offs[i + 1] - offs[i]
                } else {
                    code.len() - offs[i]
                };
                if len == 2 {
                    add_tier("t:cbranch2");
                } else {
                    add_tier("t:branch4");
                }
            }
            Inst::Jal { target, .. } => {
                let len = if offs.get(i + 1).is_some() {
                    offs[i + 1] - offs[i]
                } else {
                    code.len() - offs[i]
                };
                if len == 2 {
                    add_tier("t:cjump2");
                } else {
                    add_tier("t:jal");
                }
                if target.abs() > 4096 {
                    add_tier("t:trampoline");
                }
            }
            Inst::Lui { .. } => add_tier("t:li"),

            Inst::Load {
                op: LoadOp::Lhu, ..
            } => {
                sites.insert("s:byte-fuse-wide".into());
            }
            Inst::Load { .. } | Inst::Store { .. } => {
                let len = if offs.get(i + 1).is_some() {
                    offs[i + 1] - offs[i]
                } else {
                    code.len() - offs[i]
                };
                if len == 2 {
                    add_tier("t:cldsd");
                }
                if let Some(pb) = pool_base {
                    if matches!(inst, Inst::Load { op: LoadOp::Ld, rs1, .. } if rs1 == &pb) {
                        add_tier("t:poolld");
                    }
                }
            }
            Inst::RegAlu {
                op: RegAluOp::Add,
                rs1: 0,
                rd: 10,
                rs2,
            } => {
                if let Some(Inst::Jal { target, .. }) = insts.get(i + 1) {
                    if *target > 0 && *rs2 != 0 {
                        sites.insert("s:thunk-user".into());
                    }
                }
            }
            Inst::ImmAlu { op, rd, rs1, imm } => {
                if matches!(op, ImmAluOp::Addi) && *rs1 == 0 && *imm != 0 {
                    add_tier("t:li");
                }
                if matches!(op, ImmAluOp::Addi) && *imm != 0 {
                    if let Some(pb) = pool_base {
                        if rs1 == &pb {
                            add_tier("t:pooloff");
                        }
                    }
                }

                if *rd == 10 {
                    if let Some(Inst::Jal { target, .. }) = insts.get(i + 1) {
                        if *target > 0 {
                            if *rs1 == 0 && *imm > 0 {
                                match *imm {
                                    90 => {
                                        sites.insert("s:thunk-90".into());
                                    }
                                    71 => {
                                        sites.insert("s:thunk-71".into());
                                    }
                                    91 => {
                                        sites.insert("s:thunk-91".into());
                                    }
                                    72 => {
                                        sites.insert("s:thunk-72".into());
                                    }
                                    76 => {
                                        sites.insert("s:thunk-76".into());
                                    }
                                    _ => {
                                        sites.insert("s:thunk-user".into());
                                    }
                                }
                            } else if *imm == 0 && *rs1 != 0 {
                                sites.insert("s:thunk-user".into());
                            }
                        }
                    }
                }

                if matches!(op, ImmAluOp::Addi) && i > 0 {
                    if let Inst::Auipc { rd: prd, .. } = &insts[i - 1] {
                        if prd == rd {
                            add_tier("t:pcrhi");
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (tiers, sites)
}

fn scan_body_mode(body: &str, m: Rv64Mode, facts: &IrFacts, denom: &HashSet<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let mn = mode_name(m);

    for op in &facts.ops {
        let tag = format!("op:{op}:{mn}");
        if denom.contains(tag.as_str()) && op != "POP" {
            out.push(tag);
        }
    }
    let (_lo, dbg) = lower_dbg(body, m).expect("lower for scan");

    if dbg.banked.iter().any(|&b| b == rv64::BANK_KIND_INT) {
        out.push("s:bank-int:ImcRemap".into());
    }
    if dbg.frame_off.iter().any(|&o| o >= 0) {
        out.push(format!("s:frame-slot:{mn}"));
    }
    if dbg.pool_base_reg.is_some() {
        out.push(format!("s:pool-active:{mn}"));
    }
    if facts.has_xop {
        if dbg.frame_off.iter().any(|&o| o >= 0) {
            out.push(format!("s:xop-frame:{mn}"));
        }
        if m == Rv64Mode::ImcRemap && !dbg.banked.iter().all(|&b| b == rv64::BANK_KIND_NONE) {
            out.push("s:xop-bank:ImcRemap".into());
        }
    }

    let lo =
        rv64::lower_body_mode_arena(&frontend(body).expect("ir"), true, m, rv64::ARENA_SIZE_MAX)
            .expect("production lower for listing");
    let (tiers, sites) = listing_facts(&lo.code, m, dbg.pool_base_reg);
    for t in tiers {
        if denom.contains(t.as_str()) {
            out.push(t);
        }
    }
    for s in sites {
        if denom.contains(s.as_str()) {
            out.push(s);
        }
    }

    if m == Rv64Mode::ImcRemap && !dbg.bank_regs.is_empty() {
        use vm::calc::decode::{ImmAluOp, Inst, RegAluOp, decode_at};
        let profile = meta(m).profile_byte();
        let mut off = 0usize;
        while off < lo.code.len() {
            let (inst, len) = decode_at(&lo.code, off, profile).expect("decode");
            let is_mv_from_bank = match &inst {
                Inst::ImmAlu {
                    op: ImmAluOp::Addi,
                    imm: 0,
                    rs1,
                    rd,
                } => *rs1 != 0 && rd != rs1 && dbg.bank_regs.contains(rs1),
                Inst::RegAlu {
                    op: RegAluOp::Add,
                    rs1: 0,
                    rs2,
                    ..
                } => dbg.bank_regs.contains(rs2),
                _ => false,
            };
            if is_mv_from_bank {
                out.push("s:ref-mv:ImcRemap".into());
            }
            off += len as usize;
        }
    }

    if facts.has_pair {
        out.push("s:pair-fuse-sd".into());
    }
    if facts.has_irifr {
        out.push(format!("s:join-u64:{mn}"));
    }
    if facts.has_choose {
        out.push(format!("s:choose-eager-int:{mn}"));
    }
    out.into_iter()
        .filter(|t| denom.contains(t.as_str()))
        .collect()
}

fn scan_and_record(body: &str, case: &str, denom: &HashSet<&str>) -> Vec<BTreeSet<String>> {
    let facts = ir_facts(body).expect("ir facts");
    let mut per_mode = Vec::new();
    for m in MODES {
        let tags = scan_body_mode(body, m, &facts, denom);
        let set: BTreeSet<String> = tags.into_iter().collect();
        for t in &set {
            census::record_case(t, case);
        }
        per_mode.push(set);
    }
    per_mode
}

#[test]
fn g14_unreachable_registry_import() {
    for (tag, reason) in coverage_matrix::UNREACHABLE {
        census::mark_unreachable(tag, reason);
    }
}

const OP_BODIES: &[(&str, &str)] = &[
    (
        "P0",
        "var a = 0u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "P1",
        "var a = 1u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "P2",
        "var a = 2u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "P3",
        "var a = 3u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "PU8",
        "var a = 200u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "PU16",
        "var a = 1000u64\nvar b = (byte(data,0) as u64)\nreturn (a + b) as bytes",
    ),
    (
        "PTRUE",
        "var r = ((true) as u64)\nvar t = ((false) as u64)\nreturn (r + t) as bytes",
    ),
    (
        "REQ",
        "var a = (byte(data,0) as u64)\nrequire 42u64, (a < 200u64)\nreturn (a) as bytes",
    ),
    (
        "AST",
        "var a = (byte(data,0) as u64)\nassert (a < 200u64)\nreturn (a) as bytes",
    ),
    (
        "ERR",
        "var a = (byte(data,0) as u64)\nif (a > 200u64) { throw 7u64 }\nreturn (a) as bytes",
    ),
    (
        "ABT",
        "var a = (byte(data,0) as u64)\nif (a > 200u64) { abort }\nreturn (a) as bytes",
    ),
    ("RET", "return 5u64 as bytes"),
    ("END", ""),
    (
        "NOP",
        "var q = 0u64\nif (q == 1u64) { q = 2u64 }\nreturn (q) as bytes",
    ),
    (
        "ALLOC",
        "var a = (byte(data,0) as u64)\nvar b = (byte(data,1) as u64)\na += 1u64\nb += a\nreturn ((a + b)) as bytes",
    ),
];

#[test]
fn g14_op_push_framework_scan() {
    let denom: HashSet<&str> = coverage_matrix::coverage_tags().into_iter().collect();

    for (op, body) in OP_BODIES {
        let sets = scan_and_record(body, &format!("g14.op.{op}"), &denom);

        for (i, m) in MODES.iter().enumerate() {
            let tag = format!("op:{op}:{}", mode_name(*m));
            assert!(
                sets[i].contains(&tag),
                "op:{op} not detected in {} (tags: {:?})",
                mode_name(*m),
                sets[i]
            );
        }
    }
}

const POOL_BODY: &str = "var a = (byte(data,0) as u64)\nvar s = \"ABCDEFGH\"\nvar x = (a + 1099511627776u64)\nvar y = (a + 8589934592u64)\nvar z = (a + 2199023255552u64)\nvar t = (size(s) as u64)\nreturn ((x + y + z + t)) as bytes";

const LOOP_BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nvar s = 0u64\nwhile (i < n) {\nif (i == 4u64) {\nbreak\n}\ns += i\ni += 1u64\n}\nreturn (s as u64) as bytes";

fn frame_body(nv: usize) -> String {
    let mut body = String::new();
    for k in 0..nv {
        body.push_str(&format!("var v{k} = (byte(data,{}) as u64)\n", k % 16));
    }
    body.push_str("var i = 0u64\nvar s = 0u64\nwhile i < 4 { i += 1\n");
    for k in 0..nv {
        body.push_str(&format!("v{k} = v{k} + v{}\n", (k + 1) % nv));
    }
    body.push_str("s = ");
    for k in 0..nv {
        if k > 0 {
            body.push_str(" + ");
        }
        body.push_str(&format!("v{k}"));
    }
    body.push_str(" }\nreturn (s) as bytes");
    body
}

const XOP_BODY: &str = "var c0 = (byte(data, 0) as u64)\nvar c1 = (byte(data, 1) as u64)\nvar c2 = (byte(data, 2) as u64)\nvar c3 = (byte(data, 3) as u64)\nvar c4 = (byte(data, 4) as u64)\nc0 += c0\nc1 *= c2\nc3 -= 1u64\nc4 /= (c4 | 1u64)\nreturn ((c0 + c1 + c3 + c4)) as bytes";

fn xop_frame_body(nv: usize) -> String {
    let mut body = String::new();
    for k in 0..nv {
        body.push_str(&format!("var v{k} = (byte(data,{}) as u64)\n", k % 16));
    }
    body.push_str("var i = 0u64\nvar s = 0u64\nwhile i < 4 { i += 1\n");
    for k in 0..nv {
        body.push_str(&format!("v{k} += v{k}\n"));
        body.push_str(&format!("v{k} = v{k} + v{}\n", (k + 1) % nv));
    }
    body.push_str("s = ");
    for k in 0..nv {
        if k > 0 {
            body.push_str(" + ");
        }
        body.push_str(&format!("v{k}"));
    }
    body.push_str(" }\nreturn (s) as bytes");
    body
}

const JOIN_BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = if (a > 10u64) { a * 2u64 } else { a + 1u64 }\nreturn (r as u64) as bytes";

const CHOOSE_BODY: &str =
    "var a = (byte(data,0) as u64)\nvar r = (a != 0u64) ? (a + 1u64) : 7u64\nreturn (r) as bytes";

const FUSE_BODY: &str =
    "var w = ((byte(data, 0u64) * 256u64) + byte(data, 1u64)) as u64\nreturn (w) as bytes";

const PAIR_BODY: &str = "var l = [1u64, 2u64, 3u64]\nvar i = ((byte(data, 0) as u64) % 3u64)\nremove(l, i)\ninsert(l, i, ((byte(data, 1) as u64) + 9u64))\nreturn (((l[0] + l[1]) + (l[2] + (length(l) as u64)))) as bytes";

fn jal_body(arm_stmts: usize) -> String {
    let mut b = String::from("var a = (byte(data, 0) as u64)\nvar s = 0u64\nif (a != 255u64) {\n");
    for _ in 0..arm_stmts {
        b.push_str("s += 999999999u64\n");
    }
    b.push_str("} else {\n");
    for _ in 0..arm_stmts {
        b.push_str("s += 1234567u64\n");
    }
    b.push_str("}\nreturn (s) as bytes");
    b
}

#[test]
fn g14_tier_and_site_scan() {
    let denom: HashSet<&str> = coverage_matrix::coverage_tags().into_iter().collect();

    let pool_sets = scan_and_record(POOL_BODY, "g14.tier.pool", &denom);
    for (i, m) in MODES.iter().enumerate() {
        let mn = mode_name(*m);
        assert!(
            pool_sets[i].contains(&format!("t:pcrhi:{mn}")),
            "pcrhi missing in {mn}: {:?}",
            pool_sets[i]
        );
        assert!(
            pool_sets[i].contains(&format!("t:li:{mn}")),
            "li missing in {mn}"
        );
    }

    assert!(
        pool_sets[2].contains("s:pool-active:ImcRemap"),
        "pool-active missing in ImcRemap"
    );
    assert!(
        pool_sets[2].contains("t:poolld:ImcRemap"),
        "poolld missing in ImcRemap: {:?}",
        pool_sets[2]
    );
    assert!(
        pool_sets[2].contains("t:pooloff:ImcRemap"),
        "pooloff missing in ImcRemap"
    );

    let loop_sets = scan_and_record(LOOP_BODY, "g14.tier.loop", &denom);
    assert!(
        loop_sets[1].contains("t:cldsd:Imc"),
        "cldsd missing in Imc: {:?}",
        loop_sets[1]
    );
    assert!(
        loop_sets[0].contains("t:jal:Im"),
        "jal missing in Im: {:?}",
        loop_sets[0]
    );

    let frame_sets = scan_and_record(&frame_body(22), "g14.site.frame", &denom);
    for (i, m) in MODES.iter().enumerate() {
        assert!(
            frame_sets[i].contains(&format!("s:frame-slot:{}", mode_name(*m))),
            "frame-slot missing in {}",
            mode_name(*m)
        );
    }
    assert!(
        frame_sets[2].contains("t:cldsd:ImcRemap"),
        "cldsd missing in ImcRemap: {:?}",
        frame_sets[2]
    );

    let xop_sets = scan_and_record(XOP_BODY, "g14.site.xop", &denom);
    assert!(
        xop_sets[2].contains("s:xop-bank:ImcRemap"),
        "xop-bank missing: {:?}",
        xop_sets[2]
    );

    let xopf_sets = scan_and_record(&xop_frame_body(22), "g14.site.xopframe", &denom);
    for (i, m) in MODES.iter().enumerate() {
        assert!(
            xopf_sets[i].contains(&format!("s:xop-frame:{}", mode_name(*m))),
            "xop-frame missing in {}: {:?}",
            mode_name(*m),
            xopf_sets[i]
        );
    }
    assert!(
        xop_sets[2].contains("s:ref-mv:ImcRemap"),
        "ref-mv missing: {:?}",
        xop_sets[2]
    );
    assert!(
        xop_sets[2].contains("s:bank-int:ImcRemap"),
        "bank-int missing: {:?}",
        xop_sets[2]
    );

    let join_sets = scan_and_record(JOIN_BODY, "g14.site.join", &denom);
    for (i, m) in MODES.iter().enumerate() {
        assert!(
            join_sets[i].iter().any(|t| t.starts_with("s:join-u64")),
            "join-u64 missing in {}: {:?}",
            mode_name(*m),
            join_sets[i]
        );
    }
    let choose_sets = scan_and_record(CHOOSE_BODY, "g14.site.choose", &denom);
    for (i, m) in MODES.iter().enumerate() {
        assert!(
            choose_sets[i]
                .iter()
                .any(|t| t.starts_with("s:choose-eager-int")),
            "choose-eager-int missing in {}: {:?}",
            mode_name(*m),
            choose_sets[i]
        );
    }

    let fuse_sets = scan_and_record(FUSE_BODY, "g14.site.fuse", &denom);
    for s in &fuse_sets {
        assert!(
            s.contains("s:byte-fuse-wide"),
            "byte-fuse-wide missing: {s:?}"
        );
    }

    let pair_sets = scan_and_record(PAIR_BODY, "g14.site.pair", &denom);
    for s in &pair_sets {
        assert!(
            s.iter().any(|t| t.starts_with("s:pair-fuse-sd")),
            "pair-fuse-sd missing: {s:?}"
        );
    }

    const BYTES_NIL_BODY: &str = "var q = 0u64\nvar s1 $2\nif (q == 1u64) { s1 = buf_left(2, data) }\nvar r = (byte(s1, 0) as u64)\nreturn (r) as bytes";
    let bn_sets = scan_and_record(BYTES_NIL_BODY, "g14.site.thunk91", &denom);
    for s in &bn_sets {
        assert!(
            s.iter().any(|t| t.starts_with("s:thunk-91")),
            "thunk-91 missing: {s:?}"
        );
    }
    const REQ_NIL_BODY: &str = "var q = 0u64\nvar n $2\nif (q == 1u64) { n = 5u64 }\nrequire n, (q == 0u64)\nreturn (q) as bytes";
    let rn_sets = scan_and_record(REQ_NIL_BODY, "g14.site.thunk76", &denom);
    for s in &rn_sets {
        assert!(
            s.iter().any(|t| t.starts_with("s:thunk-76")),
            "thunk-76 missing: {s:?}"
        );
    }

    let jal_small = scan_and_record(&jal_body(120), "g14.tier.jal.small", &denom);
    assert!(
        jal_small[0].contains("t:jal:Im"),
        "jal missing in Im: {:?}",
        jal_small[0]
    );
    assert!(
        jal_small[1].contains("t:jal:Imc"),
        "jal missing in Imc: {:?}",
        jal_small[1]
    );
    // The 4-byte `jal` tier needs the jump to stay beyond the c.j range
    // (±2048 B). The codegen minimization shrank each arm to just under
    // that bound at 200 statements, so the jump compressed to a 2-byte
    // c.j (an encoding-tier win, not a loss: 200-stmt arms still exercise
    // `t:cjump2`). 400 statements put the arm back over the range and keep
    // the wide-jal tier covered.
    let jal_big = scan_and_record(&jal_body(400), "g14.tier.jal.big", &denom);
    assert!(
        jal_big[2].contains("t:jal:ImcRemap"),
        "jal missing in ImcRemap: {:?}",
        jal_big[2]
    );
    let jal_mid = scan_and_record(&jal_body(200), "g14.tier.jal.mid", &denom);
    assert!(
        jal_mid[2].contains("t:cjump2:ImcRemap") || jal_mid[2].contains("t:jal:ImcRemap"),
        "the shrunken if/else must still emit a jump in ImcRemap: {:?}",
        jal_mid[2]
    );
}
