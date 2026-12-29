use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::lang::Tokenizer;

use super::harness::{self, DEFAULT_RUST_OBS, Obs};

static G12_FUZZ_LOCK: Mutex<()> = Mutex::new(());

fn fuzz_lock() -> MutexGuard<'static, ()> {
    match G12_FUZZ_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

const SEED_R1: u64 = 0x600D_12F0_0D6E_0001;
const SEED_R2: u64 = 0x600D_12F0_0D6E_0002;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len() as u64) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Arith,

    Bytes,

    Trap,
}

const WIDTHS: [&str; 5] = ["u8", "u16", "u32", "u64", "u128"];

const INPUT_LEN: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Bytes,
}

enum BExpr {
    Val(String, usize),
    Int(String),
}

impl BExpr {
    fn as_int(self, g: &mut Gen) -> String {
        match self {
            BExpr::Int(s) => s,
            BExpr::Val(s, _) => {
                let _ = g;
                format!("(((byte(({s}), 0)) as u64) + ((size(({s}))) as u64))")
            }
        }
    }
}

struct Gen {
    rng: Lcg,
    family: Family,

    vars: Vec<(String, Ty)>,
    next_var: usize,
    /// Slot-pin cursor for the branch-local `if { var .. }` declarations. The
    /// rv64 kernel subset keeps ONE static width per local slot: a
    /// branch-local binding is rolled back at block exit, so without a pin the
    /// next top-level local reuses the same slot at a different width and the
    /// kernel reads it at the joined (wider) width while the interpreter uses
    /// the value's own tag. Pinning each dead branch local to its own slot
    /// keeps the generated corpus width-clean.
    dead_slot: usize,

    list_w: Option<&'static str>,
}

impl Gen {
    fn new(rng: Lcg, family: Family) -> Self {
        Gen {
            rng,
            family,
            vars: Vec::new(),
            next_var: 0,
            dead_slot: 40,
            list_w: None,
        }
    }

    fn new_var(&mut self, ty: Ty) -> String {
        let name = format!("t{}", self.next_var);
        self.next_var += 1;
        self.vars.push((name.clone(), ty));
        name
    }

    fn has_runtime(&self, s: &str) -> bool {
        s.contains("data") || self.vars.iter().any(|(n, _)| s.contains(n.as_str()))
    }

    fn int_var(&mut self) -> Option<String> {
        let ints: Vec<&String> = self
            .vars
            .iter()
            .filter(|(_, t)| *t == Ty::Int)
            .map(|(n, _)| n)
            .collect();
        if ints.is_empty() {
            None
        } else {
            Some(ints[self.rng.below(ints.len() as u64) as usize].clone())
        }
    }

    fn zero_expr(&mut self) -> Option<String> {
        self.int_var().map(|v| format!("(({v}) - ({v}))"))
    }

    fn max_lit(w: &str) -> &'static str {
        match w {
            "u8" => "255",
            "u16" => "65535",
            "u32" => "4294967295",
            "u64" => "18446744073709551615",
            _ => "340282366920938463463374607431768211455",
        }
    }

    fn leaf_int(&mut self, w: &str) -> String {
        match self.rng.below(10) {
            0..=2 => format!("(byte(data, {}) as {w})", self.rng.below(8)),
            3..=5 if self.int_var().is_some() => self.int_var().unwrap(),
            _ => {
                let v = if self.family == Family::Trap && self.rng.chance(33) {
                    Self::max_lit(w).to_string()
                } else {
                    (1 + self.rng.below(250)).to_string()
                };
                format!("{v}{w}")
            }
        }
    }

    fn cond_expr(&mut self, depth: u64) -> String {
        if depth == 0 || self.rng.chance(40) {
            let a = self.leaf_int("u64");
            let b = self.leaf_int("u64");
            let op = self.rng.pick(&["<", ">", "<=", ">=", "==", "!="]);
            return format!("({a}) {op} ({b})");
        }
        let op = if self.rng.chance(50) { "&&" } else { "||" };
        let a = self.cond_expr(depth - 1);
        let b = self.cond_expr(depth - 1);
        format!("(({a}) {op} ({b}))")
    }

    fn int_expr(&mut self, depth: u64, w: &str) -> String {
        if depth == 0 {
            return self.leaf_int(w);
        }

        if self.family == Family::Trap && self.rng.chance(18) {
            if let Some(z) = self.zero_expr() {
                let x = self.leaf_int(w);
                let op = self.rng.pick(&["/", "%"]);
                return format!("(({x}) {op} ({z}))");
            }
        }
        match self.rng.below(15) {
            0..=4 => {
                let op = self.rng.pick(&["+", "-", "*"]);
                let a = self.int_expr(depth - 1, w);
                let mut b = self.int_expr(depth - 1, w);
                if !self.has_runtime(&a) && !self.has_runtime(&b) {
                    b = self.leaf_int(w);
                }
                format!("(({a}) {op} ({b}))")
            }
            5 => {
                let op = self.rng.pick(&["/", "%"]);
                let a = self.int_expr(depth - 1, w);
                let b = if self.family == Family::Trap && self.rng.chance(35) {
                    self.int_expr(depth - 1, w)
                } else {
                    let v = self.int_expr(depth - 1, w);
                    format!("(({v}) | 1{w})")
                };
                format!("(({a}) {op} ({b}))")
            }
            6 => {
                let bits: u64 = match w {
                    "u8" => 8,
                    "u16" => 16,
                    "u32" => 32,
                    "u64" => 64,
                    _ => 128,
                };
                let a = self.int_expr(depth - 1, w);
                let amt = if self.family == Family::Trap && self.rng.chance(40) {
                    bits + self.rng.below(8)
                } else {
                    self.rng.below(bits)
                };
                let op = self.rng.pick(&["<<", ">>"]);
                format!("(({a}) {op} {amt}{w})")
            }
            7 => {
                let op = self.rng.pick(&["&", "|", "^"]);
                let a = self.int_expr(depth - 1, w);
                let b = self.int_expr(depth - 1, w);
                format!("(({a}) {op} ({b}))")
            }
            8 => {
                let op = self.rng.pick(&["<", ">", "<=", ">=", "==", "!="]);
                let a = self.int_expr(depth - 1, w);
                let b = self.int_expr(depth - 1, w);
                format!("((({a}) {op} ({b})) as u64)")
            }
            9 => {
                let op = if self.rng.chance(50) { "&&" } else { "||" };
                let a = self.cond_expr((depth / 2).max(1));
                let b = self.cond_expr((depth / 2).max(1));
                format!("((({a}) {op} ({b})) as u64)")
            }
            10 => {
                let a = self.cond_expr((depth / 2).max(1));
                format!("(((!({a}))) as u64)")
            }
            11 => {
                let c = self.cond_expr((depth / 2).max(1));
                let a = self.int_expr(depth - 1, "u64");
                let b = self.int_expr(depth - 1, "u64");
                format!("(({c}) ? (({a}) as u64) : (({b}) as u64))")
            }
            12 if w == "u64" => match self.rng.below(5) {
                0 => {
                    let a = self.int_expr(depth - 1, w);
                    let b = self.int_expr(depth - 1, w);
                    format!("max(({a}), ({b}))")
                }
                1 => {
                    let a = self.int_expr(depth - 1, w);
                    let b = self.int_expr(depth - 1, w);
                    format!("min(({a}), ({b}))")
                }
                2 => {
                    let x = self.int_expr(depth - 1, w);
                    let lo = self.int_expr(depth - 1, w);
                    let hi = self.int_expr(depth - 1, w);

                    format!("clamp(({x}), ({lo}), ({hi}))")
                }
                3 => {
                    let a = self.int_expr(depth - 1, w);
                    let b = self.int_expr(depth - 1, w);
                    format!("abs_diff(({a}), ({b}))")
                }
                _ => {
                    let a = self.int_expr(depth - 1, w);
                    let b = if self.family == Family::Trap && self.rng.chance(35) {
                        self.int_expr(depth - 1, w)
                    } else {
                        let v = self.int_expr(depth - 1, w);
                        format!("(({v}) | 1u64)")
                    };
                    format!("div_up(({a}), ({b}))")
                }
            },
            13 => {
                let a = self.int_expr(depth - 1, w);
                let e = self.rng.below(65);
                format!("(({a}) ** {e}{w})")
            }
            _ => self.leaf_int(w),
        }
    }

    fn leaf_bytes(&mut self) -> BExpr {
        let bytes_var = self
            .vars
            .iter()
            .next_back()
            .filter(|(_, t)| *t == Ty::Bytes)
            .map(|(n, _)| n.clone());
        if let Some(name) = bytes_var {
            if self.rng.chance(30) {
                return BExpr::Val(name, usize::MAX);
            }
        }
        match self.rng.below(3) {
            0 => {
                let off = self.rng.below(8) as usize;
                let len = 1 + self.rng.below((8 - off) as u64) as usize;
                BExpr::Val(format!("buf_cut(data, {off}, {len})"), len)
            }
            1 => {
                let n = 1 + self.rng.below(8) as usize;
                BExpr::Val(format!("buf_left({n}, data)"), n)
            }
            _ => {
                let n = 1 + self.rng.below(8) as usize;
                BExpr::Val(format!("buf_right({n}, data)"), n)
            }
        }
    }

    fn bytes_expr(&mut self, depth: u64) -> BExpr {
        if depth == 0 {
            return self.leaf_bytes();
        }
        match self.rng.below(5) {
            0..=1 => {
                let a = self.bytes_expr(depth - 1);
                let b = self.bytes_expr(depth - 1);
                match (a, b) {
                    (BExpr::Val(x, sx), BExpr::Val(y, sy)) => {
                        let cap = sx.saturating_add(sy).min(32);
                        BExpr::Val(format!("(({x}) ++ ({y}))"), cap)
                    }
                    (x, y) => {
                        let xi = x.as_int(self);
                        let yi = y.as_int(self);
                        BExpr::Int(format!("(({xi}) + ({yi}))"))
                    }
                }
            }
            2 | 3 => match self.bytes_expr(depth - 1) {
                BExpr::Val(b, usize::MAX) => BExpr::Int(format!(
                    "byte(({b}), (({} as u64) % (size(({b})) as u64)))",
                    self.rng.below(8)
                )),
                BExpr::Val(b, n) => {
                    BExpr::Int(format!("byte(({b}), {})", self.rng.below(n as u64)))
                }
                x => BExpr::Int(format!("(({}) | 1u64)", x.as_int(self))),
            },
            _ => {
                let a = self.bytes_expr(depth - 1);
                let b = self.bytes_expr(depth - 1);
                match (a, b) {
                    (BExpr::Val(x, _), BExpr::Val(y, _)) => {
                        let op = self.rng.pick(&["==", "!="]);
                        BExpr::Int(format!("((({x}) {op} ({y})) as u64)"))
                    }
                    (x, y) => {
                        let xi = x.as_int(self);
                        let yi = y.as_int(self);
                        BExpr::Int(format!("(({xi}) ^ ({yi}))"))
                    }
                }
            }
        }
    }

    fn list_block(&mut self, s: &mut String) {
        let w = self.rng.pick(&WIDTHS[..4]);
        self.list_w = Some(w);
        let mk = |rng: &mut Lcg, name: &str, w: &str| -> String {
            let n = 1 + rng.below(4);
            let mut text = format!("var {name} = [");
            for i in 0..n {
                if i > 0 {
                    text.push_str(", ");
                }
                text.push_str(&format!("{}{}", 1 + rng.below(99), w));
            }
            text.push_str("]\n");
            text
        };
        let l0 = "l0".to_string();
        let l1 = "l1".to_string();
        s.push_str(&mk(&mut self.rng, &l0, w));
        if self.rng.chance(60) {
            s.push_str(&mk(&mut self.rng, &l1, w));
        }
        let n_ops = 1 + self.rng.below(4);
        for _ in 0..n_ops {
            let roll = self
                .rng
                .below(if self.family == Family::Trap { 10 } else { 9 });
            match roll {
                0 => s.push_str(&format!("append({l0}, {}{w})\n", 1 + self.rng.below(99))),
                1 => s.push_str(&format!(
                    "insert({l0}, {}u64, {}{w})\n",
                    self.rng.below(6),
                    1 + self.rng.below(99)
                )),
                2 => s.push_str(&format!("remove({l0}, {}u64)\n", self.rng.below(6))),
                3 if self.vars.iter().any(|(n, _)| n == &l1) => {
                    s.push_str(&format!("merge({l0}, {l1})\n"))
                }
                4 => {
                    let name = self.new_var(Ty::Int);
                    s.push_str(&format!("var {name} = (take_first({l0}) as u64)\n"))
                }
                5 => {
                    let name = self.new_var(Ty::Int);
                    s.push_str(&format!("var {name} = (take_last({l0}) as u64)\n"))
                }
                6 if self.vars.iter().any(|(n, _)| n == &l1) => {
                    s.push_str(&format!("clear({l1})\n"))
                }
                7 => s.push_str(&format!(
                    "{l0}[{}u64] = {}{w}\n",
                    self.rng.below(5),
                    1 + self.rng.below(99)
                )),
                8 => {
                    let name = self.new_var(Ty::Int);
                    s.push_str(&format!(
                        "var {name} = ({l0}[{}u64] as u64)\n",
                        self.rng.below(5)
                    ))
                }
                _ => {
                    let name = self.new_var(Ty::Int);
                    if self.rng.chance(50) {
                        s.push_str(&format!(
                            "var {name} = ({l0}[((length({l0}) as u64) + 2u64)] as u64)\n"
                        ));
                    } else {
                        s.push_str(&format!(
                            "var {name} = ({l0}[({} as u64) * 4294967296u64] as u64)\n",
                            1 + self.rng.below(3)
                        ));
                    }
                }
            }
        }
    }

    fn gen_body(&mut self) -> String {
        let mut s = String::new();

        let list_pct = match self.family {
            Family::Arith => 6,
            _ => 15,
        };
        if self.rng.chance(list_pct) {
            self.list_block(&mut s);
        }
        let n_stmts = 3 + self.rng.below(4) as usize;
        for i in 0..n_stmts {
            let depth = if self.rng.chance(8) {
                6
            } else if self.rng.chance(15) {
                5
            } else {
                1 + self.rng.below(4)
            };

            if self.rng.chance(20) {
                let cond = self.cond_expr(2);
                let name = format!("t{}", self.next_var);
                self.next_var += 1;
                let w = self.rng.pick(&WIDTHS[..]);
                let e = self.int_expr(depth, w);
                let slot = self.dead_slot;
                self.dead_slot += 1;
                s.push_str(&format!("if {cond} {{ var {name} ${slot} = {e} }}\n"));
                continue;
            }

            let bytes_pct = if self.family == Family::Bytes { 55 } else { 15 };
            if self.rng.chance(bytes_pct) {
                let be = self.bytes_expr(depth.min(2));
                match be {
                    BExpr::Int(text) => {
                        let name = self.new_var(Ty::Int);
                        s.push_str(&format!("var {name} = {text}\n"));
                    }
                    BExpr::Val(text, _) => {
                        let name = self.new_var(Ty::Bytes);
                        s.push_str(&format!("var {name} = {text}\n"));
                    }
                }
            } else {
                let w = self.rng.pick(&WIDTHS[..]);
                let e = self.int_expr(depth, w);
                let name = self.new_var(Ty::Int);
                s.push_str(&format!("var {name} = {e}\n"));
            }
            let _ = i;
        }

        if !self.vars.iter().any(|(_, t)| *t == Ty::Int) {
            let w = self.rng.pick(&WIDTHS[..]);
            let e = self.int_expr(2, w);
            let name = self.new_var(Ty::Int);
            s.push_str(&format!("var {name} = {e}\n"));
        }

        let last = self.vars.last().expect("at least one var").clone();
        if last.1 == Ty::Bytes {
            s.push_str(&format!("return {}", last.0));
        } else {
            s.push_str(&format!("return ({}) as bytes", last.0));
        }
        s
    }
}

fn input_patterns(seed: u64, n: usize) -> Vec<Vec<u8>> {
    let mut rng = Lcg(seed ^ 0xA5A5_5EED_1234_5678);
    let fixed: [Vec<u8>; 4] = [
        (0..INPUT_LEN as u8).collect(),
        vec![0xFF; INPUT_LEN],
        vec![0u8; INPUT_LEN],
        (0..INPUT_LEN)
            .map(|i| if i % 2 == 0 { 0xF0 } else { 0x0F })
            .collect(),
    ];
    let mut out = Vec::new();
    for i in 0..n {
        if i < fixed.len() {
            out.push(fixed[i].clone());
        } else {
            out.push((0..INPUT_LEN).map(|_| (rng.below(256)) as u8).collect());
        }
    }
    out
}

fn classify_reject(err: &str) -> &'static str {
    let e = err.to_lowercase();
    if e.contains("nesting")
        || e.contains("value stack")
        || e.contains("register")
        || e.contains("vstack")
    {
        "depth/regpool"
    } else if e.contains("unsupported symbol")
        || e.contains("parse")
        || e.contains("syntax")
        || e.contains("expect")
    {
        "frontend-syntax"
    } else if e.contains("choose")
        || e.contains("type")
        || e.contains("mismatch")
        || e.contains("match")
    {
        "frontend-type"
    } else if e.contains("overflow") || e.contains("exceeds") || e.contains("too ") {
        "limit"
    } else {
        "other"
    }
}

struct FuzzStats {
    attempts: usize,
    b_compiled: usize,
    execs: usize,
    exec_ok: usize,
    exec_trap: usize,
    aligned: usize,
    a_compile_rejects: usize,
    divergences: Vec<(String, Vec<u8>, String)>,
    rejects: std::collections::BTreeMap<&'static str, (usize, Vec<(String, String)>)>,
}

impl FuzzStats {
    fn new() -> Self {
        FuzzStats {
            attempts: 0,
            b_compiled: 0,
            execs: 0,
            exec_ok: 0,
            exec_trap: 0,
            aligned: 0,
            a_compile_rejects: 0,
            divergences: Vec::new(),
            rejects: std::collections::BTreeMap::new(),
        }
    }

    fn record_reject(&mut self, class: &'static str, body: &str, err: &str) {
        let e = self.rejects.entry(class).or_insert((0, Vec::new()));
        e.0 += 1;
        if e.1.len() < 2 {
            e.1.push((body.to_string(), err.to_string()));
        }
    }
}

fn run_round(seed: u64, attempts_cap: usize, compiled_target: usize, n_inputs: usize) -> FuzzStats {
    // The generated expressions can be as deep as those accepted by the CLI.
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run_round_inner(seed, attempts_cap, compiled_target, n_inputs))
        .expect("spawn compiler worker")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn run_round_inner(
    seed: u64,
    attempts_cap: usize,
    compiled_target: usize,
    n_inputs: usize,
) -> FuzzStats {
    let t0 = Instant::now();
    let mut st = FuzzStats::new();
    let mut rng = Lcg(seed);
    let meta = Rv64imBodyMeta::default();
    let inputs = input_patterns(seed, n_inputs);

    while st.attempts < attempts_cap && st.b_compiled < compiled_target {
        st.attempts += 1;
        let family = [Family::Arith, Family::Bytes, Family::Trap][st.attempts % 3];
        let mut g12g = Gen::new(Lcg(rng.next()), family);
        let body = g12g.gen_body();

        let toks = match Tokenizer::new(body.as_bytes(), mainnet::params::address_policy()).parse()
        {
            Ok(t) => t,
            Err(e) => {
                st.record_reject("frontend-tokenize", &body, &e.to_string());
                continue;
            }
        };
        let cap = rv64::SpaceCap::new(0);
        let container = match compile_rv64im_body_kernel(
            "g12_kernel",
            toks,
            Some("data"),
            &[],
            &[],
            &[],
            &meta,
            &cap,
            &mainnet::params::address_policy(),
        ) {
            Ok(c) => c,
            Err(e) => {
                let es = e.to_string();
                st.record_reject(classify_reject(&es), &body, &es);
                continue;
            }
        };
        st.b_compiled += 1;

        for input in &inputs {
            st.execs += 1;

            match harness::container_native_obs(&container, input, DEFAULT_RUST_OBS.3) {
                Obs::Ok(_) => st.exec_ok += 1,
                Obs::Trap(_) => st.exec_trap += 1,
            }
            let r = catch_unwind(AssertUnwindSafe(|| {
                harness::assert3_full(&body, input, None, &meta, DEFAULT_RUST_OBS)
            }));
            match r {
                Ok(_) => st.aligned += 1,
                Err(p) => {
                    let msg = p
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_else(|| "<non-string panic>".into());
                    if msg.contains("three_way deploy") || msg.contains("THREEWAY.DEPLOY") {
                        st.a_compile_rejects += 1;
                    } else {
                        eprintln!(
                            "G12 FUZZ DIVERGENCE (seed {seed:#x} attempt {}):\ninput=0x{}\nbody=\n{body}\n{msg}",
                            st.attempts,
                            hex::encode(input)
                        );
                        if st.divergences.len() < 5 {
                            st.divergences.push((body.clone(), input.clone(), msg));
                        }
                    }
                }
            }
        }
    }

    let secs = t0.elapsed().as_secs_f32();
    let reject_total: usize = st.rejects.values().map(|(c, _)| *c).sum();
    println!("================ G12 FUZZ round seed={seed:#x} ================");
    println!(
        "generated(attempts)={}  B-compiled={}  B-compile-rejects={}  A-compile-rejects={}",
        st.attempts, st.b_compiled, reject_total, st.a_compile_rejects
    );
    for (class, (cnt, reps)) in &st.rejects {
        println!("  reject[{class}] = {cnt}");
        for (b, e) in reps {
            println!("    rep body: {}", b.lines().next().unwrap_or(""));
            println!("    rep err : {e}");
        }
    }
    println!(
        "execs={} (Ok={} Trap={})  three-way-aligned={}",
        st.execs, st.exec_ok, st.exec_trap, st.aligned
    );
    println!("DIVERGENCES={}  elapsed={secs:.1}s", st.divergences.len());
    for (b, i, m) in &st.divergences {
        println!(
            "--- divergence input=0x{} body:\n{b}\n  msg: {}",
            hex::encode(i),
            m.lines().next().unwrap_or("")
        );
    }
    println!("=============================================================");
    st
}

#[test]
fn g12_fuzz_round1_small() {
    let _g = fuzz_lock();
    let st = run_round(SEED_R1, 60, 60, 3);
    assert_eq!(st.attempts, 60, "round1 must generate exactly 60 bodies");
    assert!(
        st.b_compiled >= 20,
        "round1 compiled too few: {}",
        st.b_compiled
    );
    assert!(
        st.aligned >= 40,
        "round1 aligned execs too few: {}",
        st.aligned
    );
    assert!(
        st.divergences.is_empty(),
        "round1 found {} three-way divergences (minimize + pin #[ignore] + report)",
        st.divergences.len()
    );
}

#[test]
fn g12_fuzz_round2_bombard() {
    let _g = fuzz_lock();
    let attempts = std::env::var("G12_FUZZ_ATTEMPTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(280);
    let compiled = std::env::var("G12_FUZZ_COMPILED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(110);
    let inputs = std::env::var("G12_FUZZ_INPUTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let st = run_round(SEED_R2, attempts, compiled, inputs);
    assert!(
        st.b_compiled >= 100,
        "round2 compiled bodies {} < 100 target",
        st.b_compiled
    );
    assert!(st.execs >= 500, "round2 execs {} < 500 target", st.execs);
    assert!(
        st.divergences.is_empty(),
        "round2 found {} three-way divergences (minimize + pin #[ignore] + report)",
        st.divergences.len()
    );
}
