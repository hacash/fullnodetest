use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use rv64::{CalcFnObj, CalcHostConfig, CalcRunLimits, SpaceCap};
use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::lang::Tokenizer;

use crate::testing::registry::SimpleTestCase;
use crate::testing::runner::TestRunner;
use crate::testing::types::{
    ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};

use crate::tests::calc_conformance::gate_b;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obs {
    Ok(Vec<u8>),

    Trap(u32),
}

impl Obs {
    pub const GENERIC_TRAP: u32 = u32::MAX;

    pub fn repr(&self) -> String {
        match self {
            Obs::Ok(b) => format!("Ok(0x{})", hex::encode(b)),
            Obs::Trap(c) => format!("Trap({c})"),
        }
    }
}

/// The financial-workload ELF fixtures live in THIS repo
/// (`vm-tests/tests/fixtures/workloads/elf/`, moved out of the fullnode repo
/// together with the rest of the FN vm integration suite). The three-way
/// C-channel loads them by path, so the corpus stays self-contained.
pub fn workload_elf(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("vm-tests/tests/fixtures/workloads/elf")
        .join(name)
}

pub fn container_native_obs(container: &[u8], input: &[u8], cycles: u64) -> Obs {
    let cap = SpaceCap::new(0);
    let (c, _) = rv64::container::CalcContainer::decode(container).expect("container decodes");
    let fno = CalcFnObj::build(c, &cap, CalcHostConfig::new()).expect("verify+build");
    let ex = fno.run(
        input,
        CalcRunLimits {
            cycles,
            resource: -1,
            deadline: None,
        },
    );
    match ex.result {
        Ok(o) => Obs::Ok(o),
        Err(_) => Obs::Trap(ex.exit_code as u32),
    }
}

#[allow(unused_variables)]
pub fn rust_rv64_obs(
    elf: &Path,
    input: &[u8],
    mem_kib: u32,
    in_max: u16,
    out_max: u16,
    cycles: u64,
) -> Obs {
    let cap = SpaceCap::new(0);
    let elf_bytes = std::fs::read(elf)
        .unwrap_or_else(|e| panic!("elf fixture {} unreadable: {e}", elf.display()));
    let container = rv64::pack_elf_min_mem(&cap, &elf_bytes, 0, in_max, out_max).expect("pack elf");
    let fno = rv64::CalcFnObj::build(container, &cap, CalcHostConfig::new()).expect("verify+build");
    let ex = fno.run(
        input,
        CalcRunLimits {
            cycles,
            resource: -1,
            deadline: None,
        },
    );
    match ex.result {
        Ok(o) => Obs::Ok(o),
        Err(_) => Obs::Trap(ex.exit_code as u32),
    }
}

fn chain_runner() -> std::sync::MutexGuard<'static, TestRunner> {
    gate_b::chain_runner()
}

fn http_client() -> &'static reqwest::blocking::Client {
    static C: OnceLock<reqwest::blocking::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .expect("http client")
    })
}

fn http_get_with_retry(url: &str, transient: &[&str]) -> String {
    let read = || {
        http_client()
            .get(url)
            .send()
            .and_then(|r| r.text())
            .unwrap_or_else(|e| format!("__transport_error__ {e}"))
    };
    retry_sandbox_read(read, transient, chain_runner)
}

fn retry_sandbox_read<G>(
    mut read: impl FnMut() -> String,
    transient: &[&str],
    pause_publication: impl Fn() -> G,
) -> String {
    // Gate B and the deployment helpers publish blocks through the shared
    // runner. After a publication race, keep the original URL and height,
    // and exclude those writers for just the next HTTP request.
    let mut raced = false;
    for attempt in 1..=15 {
        let body = {
            let _guard = raced.then(&pause_publication);
            read()
        };
        let transient_hit =
            body.starts_with("__transport_error__") || transient.iter().any(|m| body.contains(m));
        let publication_race = PUBLICATION_RACES.iter().any(|m| body.contains(m));
        let max_attempts = if publication_race { 15 } else { 5 };
        if (!transient_hit && !publication_race) || attempt >= max_attempts {
            return body;
        }
        raced = publication_race;
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    unreachable!("retry loop always returns");
}

#[test]
fn publication_retry_excludes_writers_and_preserves_vm_failures() {
    let writer = Mutex::new(());
    let mut replies = [
        (false, "canonical head changed during read"),
        (true, "sandbox busy"),
        (false, "ThrowAbort(652)"),
    ]
    .into_iter();
    let result = retry_sandbox_read(
        || {
            let (locked, response) = replies.next().expect("unexpected retry");
            assert_eq!(writer.try_lock().is_err(), locked);
            response.into()
        },
        SANDBOX_TRANSIENT,
        || writer.lock().unwrap(),
    );
    assert_eq!(result, "ThrowAbort(652)");
    assert!(writer.try_lock().is_ok());
}

const PUBLICATION_RACES: &[&str] = &[
    "state changed during sandbox call",
    "canonical head changed during read",
    "stable root changed during read",
    "stable publication is in progress",
];

/// Sandbox responses that mean "the node is busy / this call must be re-issued",
/// not "the VM produced a different result". Retried, and still an infra
/// failure (never a fake three-way divergence) if they outlast the budget.
const SANDBOX_TRANSIENT: &[&str] = &[
    "sandbox busy",
    "server busy",
    "sandbox_per_ip_concurrency_exceeded",
    "sandbox_global_concurrency_exceeded",
    "sandbox_wall_clock_timeout",
];

/// Process-local throttle on in-flight sandbox HTTP calls, sized to the
/// server's per-IP cap in base/api/src/http/sandbox.rs. The parallel
/// cargo-test threads all share the 127.0.0.1 identity, so without this they
/// trip `sandbox_per_ip_concurrency_exceeded` and masquerade as divergences.
struct SandboxThrottle {
    free: Mutex<usize>,
    cv: std::sync::Condvar,
}

struct SandboxSlot {
    throttle: &'static SandboxThrottle,
}

impl Drop for SandboxSlot {
    fn drop(&mut self) {
        *self
            .throttle
            .free
            .lock()
            .expect("sandbox throttle poisoned") += 1;
        self.throttle.cv.notify_one();
    }
}

impl SandboxThrottle {
    fn acquire(&'static self) -> SandboxSlot {
        let mut g = self.free.lock().expect("sandbox throttle poisoned");
        while *g == 0 {
            g = self.cv.wait(g).expect("sandbox throttle poisoned");
        }
        *g -= 1;
        SandboxSlot { throttle: self }
    }
}

fn sandbox_throttle() -> &'static SandboxThrottle {
    static T: OnceLock<SandboxThrottle> = OnceLock::new();
    T.get_or_init(|| SandboxThrottle {
        free: Mutex::new(2),
        cv: std::sync::Condvar::new(),
    })
}

fn parse_height(body: &str) -> Option<u64> {
    let start = body.find("\"height\":")?;
    let after = &body[start + "\"height\":".len()..];
    let end = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    after[..end].trim().parse().ok()
}

fn latest_height() -> u64 {
    let url = format!("{}latest", gate_b::launch_node());
    for _attempt in 0..15u32 {
        let body = http_client()
            .get(&url)
            .send()
            .and_then(|r| r.text())
            .unwrap_or_default();
        if let Some(h) = parse_height(&body) {
            return h;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    panic!(
        "three_way harness: latest carried no height after 15 attempts (node API unresponsive?)"
    );
}

fn extract_main_call_error_code(err: &str) -> Option<u32> {
    const PREFIX: &str = "main call return error code ";
    if let Some(idx) = err.find(PREFIX) {
        let after = &err[idx + PREFIX.len()..];
        let num_end = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        if let Ok(n) = after[..num_end].trim().parse::<u32>() {
            return Some(n);
        }
    }

    // Oversize parameters fail while constructing the synthetic call, before
    // execution can render a numeric VM error.
    if err.starts_with("ItrErr(InstParamsErr, ") {
        return Some(25);
    }
    let open = err.find('(')?;
    if !err[..open]
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let close = err[open..].find(')')? + open;
    // The HVM API uses namespaced VM faults. The compiled RV64 kernels
    // still report the compact exit codes, as do the reference ELF images.
    // Map only VM faults, never explicit return values from the contract.
    let code: u32 = err[open + 1..close].trim().parse().ok()?;
    Some(match code {
        107 => 7,                            // CompileError
        225 => 25,                           // InstParamsErr
        401..=411 => code - 370,             // execution limits
        421..=427 => code - 380,             // stack / memory errors
        501..=509 => code - 430,             // value conversions
        511..=516 | 521..=523 => code - 431, // compound and scalar operations
        651 => 150,                          // UserAbort
        652 => 151,                          // ThrowAbort
        801 => 155,                          // CalcTrap
        _ => code,
    })
}

fn ret_val_to_bytes(v: &serde_json::Value) -> Vec<u8> {
    if let Some(hexs) = v.get("$bytes_hex").and_then(|x| x.as_str()) {
        return hex::decode(hexs).expect("bytes_hex decodes");
    }
    if let Some(s) = v.as_str() {
        let mut out = Vec::with_capacity(s.len());
        let mut esc = false;
        for c in s.chars() {
            if esc {
                match c {
                    '"' => out.push(b'"'),
                    '\\' => out.push(b'\\'),
                    other => panic!("unexpected escape \\{other} in readable ret_val"),
                }
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else {
                let b = c as u32;
                assert!(
                    (32..=126).contains(&b),
                    "readable ret_val carried non-printable char U+{b:04X} (parser drift)"
                );
                out.push(b as u8);
            }
        }
        assert!(!esc, "dangling escape in readable ret_val");
        return out;
    }
    if let Some(n) = v.as_u64() {
        return n.to_be_bytes().to_vec();
    }
    if v.is_null() {
        return Vec::new();
    }
    panic!("unhandled ret_val shape: {v} (extend ret_val_to_bytes)");
}

pub fn chain_call_obs(contract_addr: &str, function: &str, input: &[u8]) -> Obs {
    let params = if input.is_empty() {
        "0x:bytes".to_string()
    } else {
        format!("0x{}:bytes", hex::encode(input))
    };
    let url = format!(
        "{}contract/call?address={}&function={}&params={}&height={}",
        gate_b::launch_node(),
        urlencoding::encode(contract_addr),
        urlencoding::encode(function),
        urlencoding::encode(&params),
        latest_height(),
    );
    let _slot = sandbox_throttle().acquire();
    let body = http_get_with_retry(&url, SANDBOX_TRANSIENT);
    if let Some(hit) = SANDBOX_TRANSIENT
        .iter()
        .chain(PUBLICATION_RACES)
        .find(|m| body.contains(*m))
    {
        panic!(
            "three_way harness: sandbox call still throttled after retries ({hit}); infra limit, not a VM divergence"
        );
    }
    if body.starts_with("__transport_error__") {
        panic!("three_way harness: sandbox call transport error after retries: {body}");
    }
    parse_sandbox_obs(&body)
}

fn parse_sandbox_obs(body: &str) -> Obs {
    let v: serde_json::Value = serde_json::from_str(body).expect("sandbox json");
    if v["ret"].as_i64() == Some(0) {
        if let Some(ret) = v.get("return_value") {
            assert_eq!(ret["type"], "bytes", "expected bytes from sandbox: {v}");
            return Obs::Ok(
                hex::decode(ret["value"].as_str().expect("hex bytes")).expect("valid hex"),
            );
        }
        let ret = v.get("ret_val").expect("missing sandbox result");
        Obs::Ok(ret_val_to_bytes(ret))
    } else {
        let err = v["err"].as_str().unwrap_or("sandbox call failed");
        match extract_main_call_error_code(err) {
            Some(code) => Obs::Trap(code),
            None => {
                eprintln!("three_way harness: sandbox error without a consensus code: {err}");
                Obs::Trap(Obs::GENERIC_TRAP)
            }
        }
    }
}

static CONTRACT_SEQ: AtomicU32 = AtomicU32::new(0);

fn deploy_on_chain(name: &str, source: &str) -> String {
    let case = SimpleTestCase {
        metadata: TestMetadata::new(
            &format!("THREEWAY.DEPLOY.{name}"),
            &format!("three-way deploy {name}"),
            "three_way harness: one-shot contract deploy + mine",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps: vec![
            TestStep::DeployContract {
                contract_name: name.to_string(),
                description: format!("deploy {name}"),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "mine three_way deploy tx".into(),
            },
        ],
        contracts: vec![ContractSource::new(name, source)],
    };
    let result = chain_runner().run_single(&case);
    assert!(
        result.success,
        "three_way deploy {name} failed: {:?}",
        result.error_message
    );
    result
        .contract_addresses
        .get(name)
        .expect("deploy recorded its address")
        .clone()
}

fn deploy_cache() -> &'static Mutex<HashMap<(u8, u64), String>> {
    static M: OnceLock<Mutex<HashMap<(u8, u64), String>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn cached_deploy(kind: u8, key: &str, build_src: impl FnOnce(&str) -> String) -> String {
    let k = (kind, fnv1a(key));
    if let Some(addr) = deploy_cache().lock().unwrap().get(&k) {
        return addr.clone();
    }
    let seq = CONTRACT_SEQ.fetch_add(1, Ordering::SeqCst);
    let name = format!("Tw{}{seq:04}", if kind == 0 { "Hvm" } else { "Rv" });
    let src = build_src(&name);
    let addr = deploy_on_chain(&name, &src);
    deploy_cache().lock().unwrap().insert(k, addr.clone());
    addr
}

pub fn fitsh_hvm_obs(body: &str, fname: &str, input: &[u8]) -> Obs {
    let addr = cached_deploy(0, &format!("{fname}\u{0}{body}"), |name| {
        hvm_contract_src(name, body, fname)
    });
    chain_call_obs(&addr, fname, input)
}

fn hvm_contract_src(name: &str, body: &str, fname: &str) -> String {
    format!(
        "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
         function external {fname}(data: bytes) -> bytes {{\n\
         {body}\n    }}\n}}\n"
    )
}

pub fn fitsh_rv64_obs(body: &str, input: &[u8]) -> Obs {
    fitsh_rv64_obs_with_meta(body, input, &Rv64imBodyMeta::default())
}

pub fn fitsh_rv64_obs_with_meta(body: &str, input: &[u8], meta: &Rv64imBodyMeta) -> Obs {
    let container = compile_body_container(body, meta);
    let addr = cached_deploy(1, &hex::encode(&container), |name| {
        rv64_wrapper_src(name, &hex::encode(&container))
    });
    chain_call_obs(&addr, "run", input)
}

pub fn compile_body_container(body: &str, meta: &Rv64imBodyMeta) -> Vec<u8> {
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let cap = SpaceCap::new(0);
    compile_rv64im_body_kernel(
        "tw_kernel",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        meta,
        &cap,
        &mainnet::params::address_policy(),
    )
    .expect("fitsh body compiles to rv64im container")
}

fn rv64_wrapper_src(name: &str, container_hex: &str) -> String {
    format!(
        "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
         function rv64im go(data: bytes) -> bytes = 0x{container_hex}\n    \
         function external run(data: bytes) -> bytes {{\n        \
         return self::go(data)\n    }}\n}}\n"
    )
}

pub const DEFAULT_RUST_OBS: (u32, u16, u16, u64) = (0, 8, 8, 50_000_000);

pub fn assert3(body: &str, input: &[u8], rust: Option<&Path>) -> Obs {
    assert3_full(
        body,
        input,
        rust,
        &Rv64imBodyMeta::default(),
        DEFAULT_RUST_OBS,
    )
}

pub fn assert3_full(
    body: &str,
    input: &[u8],
    rust: Option<&Path>,
    meta: &Rv64imBodyMeta,
    rust_obs: (u32, u16, u16, u64),
) -> Obs {
    let container = compile_body_container(body, meta);
    let b_native = container_native_obs(&container, input, rust_obs.3);
    let a = fitsh_hvm_obs(body, "run", input);
    let b = fitsh_rv64_obs_with_meta(body, input, meta);
    let c = rust.map(|elf| {
        let (mem_kib, in_max, out_max, cycles) = rust_obs;
        rust_rv64_obs(elf, input, mem_kib, in_max, out_max, cycles)
    });

    let fail = |detail: &str| -> ! {
        panic!(
            "three-way divergence ({detail}):\n  A(fitsh→HVM)        = {}\n  B(fitsh→RV64IM on-chain) = {}\n  B(RV64IM native)    = {}\n  C(rust→RV64IM)       = {}\n  input = 0x{}\n  body =\n{body}",
            a.repr(),
            b.repr(),
            b_native.repr(),
            c.as_ref()
                .map(Obs::repr)
                .unwrap_or_else(|| "<skipped>".into()),
            hex::encode(input),
        );
    };

    match (&a, &b_native) {
        (Obs::Ok(x), Obs::Ok(_)) => {
            let b_native_bytes = match &b_native {
                Obs::Ok(y) => y.clone(),
                _ => unreachable!(),
            };
            if x != &b_native_bytes {
                fail("A vs B-native bytes");
            }
            if let Some(Obs::Ok(z)) = &c {
                if x != z {
                    fail("A vs C bytes");
                }
            }
            if !matches!(b, Obs::Ok(_)) {
                fail("A/B-native Ok but B chain trapped (budget or channel)");
            }
        }

        (Obs::Trap(x), Obs::Trap(n)) => {
            if x != n {
                fail("A vs B-native trap code");
            }
            if let Some(Obs::Trap(z)) = &c {
                if x != z {
                    fail("A vs C trap code");
                }
            }
            if let Some(Obs::Ok(_)) = &c {
                fail("A/B trap but C Ok");
            }
            if !matches!(b, Obs::Trap(_)) {
                fail("A/B-native trap but B chain Ok");
            }
        }

        (Obs::Ok(_), Obs::Trap(_)) | (Obs::Trap(_), Obs::Ok(_)) => {
            fail("Ok/Trap class disagreement between A and B-native");
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_obs_parsing_roundtrip() {
        assert_eq!(
            parse_sandbox_obs(r#"{"ret":0,"return_value":{"type":"bytes","value":"deadbeef"}}"#),
            Obs::Ok(vec![0xde, 0xad, 0xbe, 0xef])
        );
        assert_eq!(
            extract_main_call_error_code("Arithmetic(521): overflow"),
            Some(90)
        );
        assert_eq!(
            extract_main_call_error_code(r#"ItrErr(InstParamsErr, "PBUFL size 1281 too large")"#),
            Some(25)
        );
        assert_eq!(
            extract_main_call_error_code("main call return error code 521"),
            Some(521)
        );
        assert_eq!(
            parse_sandbox_obs(r#"{"ret":0,"ret_val":{"$bytes_hex":"deadbeef"}}"#),
            Obs::Ok(vec![0xde, 0xad, 0xbe, 0xef])
        );

        assert_eq!(
            parse_sandbox_obs(r#"{"ret":0,"ret_val":"aabbcc"}"#),
            Obs::Ok(b"aabbcc".to_vec())
        );
        assert_eq!(
            parse_sandbox_obs(r#"{"ret":0,"ret_val":7}"#),
            Obs::Ok(7u64.to_be_bytes().to_vec())
        );
        assert_eq!(
            parse_sandbox_obs(r#"{"ret":1,"err":"main call return error code 90"}"#),
            Obs::Trap(90)
        );
        assert_eq!(
            parse_sandbox_obs(r#"{"ret":1,"err":"something else"}"#),
            Obs::Trap(Obs::GENERIC_TRAP)
        );
        assert_eq!(ret_val_to_bytes(&serde_json::json!(null)), Vec::<u8>::new());
    }
}
