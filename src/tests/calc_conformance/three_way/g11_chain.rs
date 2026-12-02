use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use vm::fitshc::Rv64imBodyMeta;

use super::census;
use super::harness::{self, Obs};
use crate::testing::registry::SimpleTestCase;
use crate::testing::types::{
    Assertion, ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};

static G11_CHAIN_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub(crate) fn g11_lock() -> MutexGuard<'static, ()> {
    static PORT_GUARD_DONE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if !PORT_GUARD_DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        wait_for_free_node_port();
    }
    G11_CHAIN_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn wait_for_free_node_port() {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(400))
        .build()
        .expect("probe client");
    let deadline = Instant::now() + Duration::from_secs(480);
    while Instant::now() < deadline {
        if client
            .get("http://127.0.0.1:18100/query/latest")
            .send()
            .is_err()
        {
            return;
        }
        eprintln!("g11_chain: port 18100 held by another suite's node; waiting");
        thread::sleep(Duration::from_secs(5));
    }
    panic!(
        "g11_chain: port 18100 (g11 worktree bumped from 18098, G10 uses 18099) still held; refusing to cross-contaminate"
    );
}

fn elf_fixture(name: &str) -> PathBuf {
    harness::workload_elf(name)
}

fn encoded_contract_size(source: &str) -> usize {
    let (contract, _, _) =
        vm::fitshc::compile_with_rv64im(source, &[]).expect("local contract compiles");
    field::Encode::size(&contract.into_sto())
}

fn deploy_ok(name: &str, source: &str) -> String {
    let r = run_case(
        &format!("TWG11.DEPLOY.{name}"),
        name,
        source,
        vec![
            TestStep::DeployContract {
                contract_name: name.to_string(),
                description: format!("deploy {name}"),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "mine g11 deploy tx".into(),
            },
        ],
    );
    assert!(r.success, "g11 deploy {name} failed: {:?}", r.error_message);
    r.contract_addresses
        .get(name)
        .expect("deploy recorded its address")
        .clone()
}

fn deploy_fail(name: &str, source: &str) -> String {
    let r = run_case(
        &format!("TWG11.DEPLOYFAIL.{name}"),
        name,
        source,
        vec![
            TestStep::DeployContract {
                contract_name: name.to_string(),
                description: format!("deploy {name} (expected reject)"),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "mine (expected empty pool)".into(),
            },
        ],
    );
    assert!(
        !r.success,
        "g11 deploy {name} unexpectedly succeeded (must be rejected)"
    );
    r.error_message.unwrap_or_default()
}

fn run_case(
    case_name: &str,
    contract_name: &str,
    source: &str,
    steps: Vec<TestStep>,
) -> crate::testing::types::TestResult {
    let case = SimpleTestCase {
        metadata: TestMetadata::new(
            case_name,
            &format!("g11 case {case_name}"),
            "g11 on-chain integration form",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps,
        contracts: vec![ContractSource::new(contract_name, source)],
    };
    crate::tests::calc_conformance::gate_b::chain_runner().run_single(&case)
}

fn rv64_wrapper(name: &str, container_hex: &str, shim_body: &str) -> String {
    rv64_wrapper_extra(name, container_hex, shim_body, "")
}

fn rv64_wrapper_extra(
    name: &str,
    container_hex: &str,
    shim_body: &str,
    extra_funcs: &str,
) -> String {
    format!(
        "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
         function rv64im go(data: bytes) -> bytes = 0x{container_hex}\n    \
         function external run(data: bytes) -> bytes {{\n{shim_body}\n    }}\n{extra_funcs}}}\n"
    )
}

const BODY_ARITH: &str = "var s = byte(data, 0) * 3 + byte(data, 1)\nreturn s as bytes";

const BODY_BRANCH: &str = "var s = byte(data, 0)\nif s == 0 { return 11 as bytes }\nif s == 1 { var t = byte(data, 1) * 2\n    return t as bytes }\nif s == 2 { return data ++ data }\nreturn s as bytes";

const BODY_LOOP: &str = "var acc = 0\nvar i = 0\nwhile i < size(data) {\n    acc = acc + byte(data, i)\n    i = i + 1\n}\nreturn acc as bytes";

fn median_body() -> String {
    let mut src = String::new();
    for i in 0..16u64 {
        let v = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let r = v.rotate_left(7);
        src.push_str(&format!("var m{i} = {r}u64\n"));
    }
    let net: [(usize, usize); 60] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (8, 9),
        (10, 11),
        (12, 13),
        (14, 15),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (8, 10),
        (9, 11),
        (12, 14),
        (13, 15),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
        (8, 12),
        (9, 13),
        (10, 14),
        (11, 15),
        (0, 8),
        (1, 9),
        (2, 10),
        (3, 11),
        (4, 12),
        (5, 13),
        (6, 14),
        (7, 15),
        (5, 10),
        (6, 9),
        (3, 12),
        (13, 14),
        (1, 2),
        (4, 8),
        (7, 11),
        (11, 14),
        (2, 4),
        (5, 8),
        (9, 12),
        (13, 15),
        (3, 8),
        (7, 12),
        (1, 4),
        (9, 13),
        (3, 5),
        (7, 9),
        (11, 13),
        (2, 3),
        (6, 7),
        (10, 11),
        (12, 13),
        (5, 6),
        (9, 10),
        (3, 4),
        (7, 8),
        (11, 12),
    ];
    for (n, (a, b)) in net.iter().enumerate() {
        src.push_str(&format!(
            "if m{a} > m{b} {{ var t{n} = m{a}\nm{a} = m{b}\nm{b} = t{n} }}\n"
        ));
    }
    src.push_str("return m8 as bytes");
    src
}

#[test]
fn g11_multi_function_hvm_contract_ab_aligned() {
    let _g = g11_lock();
    let median = median_body();
    let bodies = [
        ("f0", BODY_ARITH),
        ("f1", BODY_BRANCH),
        ("f2", BODY_LOOP),
        ("f3", median.as_str()),
    ];
    let mut src = String::from("pragma fitsh 1.0.0\n\ncontract TwMultiFn {\n");
    for (fname, body) in &bodies {
        src.push_str(&format!(
            "    function external {fname}(data: bytes) -> bytes {{\n{body}\n    }}\n"
        ));
    }
    src.push_str("}\n");

    let addr = deploy_ok("TwMultiFn", &src);

    let a = harness::chain_call_obs(&addr, "f0", &[7u8, 9]);
    let b = harness::fitsh_rv64_obs(BODY_ARITH, &[7u8, 9]);
    assert_eq!(a, Obs::Ok(vec![30]), "f0 A drifted: {}", a.repr());
    assert_eq!(a, b, "f0 A/B divergence");

    for input in [&[0u8][..], &[1u8, 5][..], &[3u8][..]] {
        let a = harness::chain_call_obs(&addr, "f1", input);
        let b = harness::fitsh_rv64_obs(BODY_BRANCH, input);
        assert_eq!(
            a,
            b,
            "f1 A/B divergence at {}: A={} B={}",
            hex::encode(input),
            a.repr(),
            b.repr()
        );
    }
    let a = harness::chain_call_obs(&addr, "f1", &[2u8, 7]);
    assert_eq!(
        a,
        Obs::Ok(vec![2, 7, 2, 7]),
        "f1 CAT branch drifted: {}",
        a.repr()
    );

    let a = harness::chain_call_obs(&addr, "f2", &[1u8, 2, 3, 45]);
    let b = harness::fitsh_rv64_obs(BODY_LOOP, &[1u8, 2, 3, 45]);
    assert_eq!(a, Obs::Ok(vec![51]), "f2 sum drifted: {}", a.repr());
    assert_eq!(a, b, "f2 A/B divergence");

    let input = [0u8];
    let a = harness::chain_call_obs(&addr, "f3", &input);
    let b = harness::fitsh_rv64_obs(&median, &input);
    let c = harness::rust_rv64_obs(&elf_fixture("median.elf"), &input, 0, 8, 8, 50_000_000);
    assert_eq!(
        a,
        Obs::Ok(hex_bytes("6ef372fe94f82a3c")),
        "f3 median pin drifted: {}",
        a.repr()
    );
    assert_eq!(a, b, "f3 A/B divergence");
    assert_eq!(a, c, "f3 A/C divergence");

    for t in [
        "op:BYTE:ImcRemap",
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g11.multifn");
    }
}

#[test]
fn g11_kernel_first_byte_branch_three_way() {
    let _g = g11_lock();
    for input in [&[0u8][..], &[1u8, 5][..], &[2u8, 7][..], &[3u8][..]] {
        let out = harness::assert3(BODY_BRANCH, input, None);
        match input[0] {
            0 => assert_eq!(out, Obs::Ok(vec![11]), "branch0 drifted: {}", out.repr()),
            1 => assert_eq!(out, Obs::Ok(vec![10]), "branch1 drifted: {}", out.repr()),
            2 => assert_eq!(
                out,
                Obs::Ok(vec![2, 7, 2, 7]),
                "branch2 drifted: {}",
                out.repr()
            ),
            _ => assert_eq!(
                out,
                Obs::Ok(vec![3]),
                "default branch drifted: {}",
                out.repr()
            ),
        }
    }
    census::record_case("t:branch4:ImcRemap", "g11.branch_kernel");
}

#[test]
fn g11_rv64im_wrapper_multi_shim_coexist() {
    let _g = g11_lock();
    let container = harness::compile_body_container(BODY_BRANCH, &Rv64imBodyMeta::default());
    let chex = hex::encode(&container);

    let src = format!(
        "pragma fitsh 1.0.0\n\ncontract TwMultiShim {{\n    \
         function rv64im go(data: bytes) -> bytes = 0x{chex}\n    \
         function external run(data: bytes) -> bytes {{\n        return self::go(data)\n    }}\n    \
         function external run2(data: bytes) -> bytes {{\n        var out = self::go(data)\n        var f = byte(out, 0)\n        return f as bytes\n    }}\n}}\n"
    );
    let addr = deploy_ok("TwMultiShim", &src);
    let native = |input: &[u8]| harness::container_native_obs(&container, input, 50_000_000);

    for input in [&[0u8][..], &[2u8, 7][..]] {
        let a = harness::chain_call_obs(&addr, "run", input);
        assert_eq!(
            a,
            native(input),
            "run shim vs native divergence at {}",
            hex::encode(input)
        );

        let full = match native(input) {
            Obs::Ok(v) => v,
            other => panic!("native trap unexpectedly: {}", other.repr()),
        };
        let a2 = harness::chain_call_obs(&addr, "run2", input);
        assert_eq!(
            a2,
            Obs::Ok(vec![full[0]]),
            "run2 first-byte shim drifted: {}",
            a2.repr()
        );
    }

    let addr2 = deploy_ok(
        "TwMultiShimRe",
        &src.replace("TwMultiShim {", "TwMultiShimRe {"),
    );
    assert_ne!(addr, addr2, "redeploy must derive a fresh address");
    let a = harness::chain_call_obs(&addr2, "run", &[0u8]);
    assert_eq!(
        a,
        native(&[0u8]),
        "redeployed container behavior drifted: {}",
        a.repr()
    );

    census::record_case("op:BYTE:ImcRemap", "g11.multishim");
}

#[test]
fn g11_trap_code_chain_visibility() {
    let _g = g11_lock();

    let divzero =
        "var d = byte(data, 1) - byte(data, 1)\nvar z = byte(data, 0) / d\nreturn z as bytes";
    harness::assert3(divzero, &[5u8, 9], None);
    let a = harness::fitsh_hvm_obs(divzero, "run", &[5u8, 9]);
    let b = harness::fitsh_rv64_obs(divzero, &[5u8, 9]);
    assert_eq!(
        a,
        Obs::Trap(90),
        "A div-zero consensus code drifted: {}",
        a.repr()
    );
    assert_eq!(
        b,
        Obs::Trap(155),
        "B chain surface must fold to CalcTrap(155): {}",
        b.repr()
    );

    let nilbody = "var q = 0u64\nvar t $2\nif q == 1u64 { t = \"ab\" }\nbuf_set(t, 0u64, 5u8)\nreturn 0u64 as bytes";
    harness::assert3(nilbody, &[1, 2, 3, 4], None);
    let a = harness::fitsh_hvm_obs(nilbody, "run", &[1, 2, 3, 4]);
    let b = harness::fitsh_rv64_obs(nilbody, &[1, 2, 3, 4]);
    assert_eq!(
        a,
        Obs::Trap(91),
        "A nil-receiver consensus code drifted: {}",
        a.repr()
    );
    assert_eq!(
        b,
        Obs::Trap(155),
        "B chain surface must fold to CalcTrap(155): {}",
        b.repr()
    );

    let a = harness::fitsh_hvm_obs(BODY_ARITH, "run", &[7u8, 9]);
    let b = harness::fitsh_rv64_obs(BODY_ARITH, &[7u8, 9]);
    assert_eq!(a, Obs::Ok(vec![30]));
    assert_eq!(a, b, "Ok surface A/B drifted");

    census::record_case("g:div-zero-90", "g11.trap.visible");
    census::record_case("g:bytes-nil-91", "g11.trap.visible");
}

const BODY_OUT_1280: &str =
    "var s = 0x5a5a5a5a5a\nvar i = 0\nwhile i < 8 {\n    s = s ++ s\n    i = i + 1\n}\nreturn s";
const BODY_OUT_1281: &str = "var s = 0x5a5a5a5a5a\nvar i = 0\nwhile i < 8 {\n    s = s ++ s\n    i = i + 1\n}\nreturn s ++ byte(data, 0) as bytes";

#[test]
fn g11_output_window_boundary() {
    let _g = g11_lock();

    let out = harness::assert3("return 0x", &[1u8], None);
    assert_eq!(
        out,
        Obs::Ok(Vec::new()),
        "empty output drifted: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs("return 0x", "run", &[1u8]);
    assert_eq!(
        a,
        Obs::Ok(Vec::new()),
        "A empty output drifted: {}",
        a.repr()
    );

    let out = harness::assert3(BODY_OUT_1280, &[1u8], None);
    let expected = vec![0x5au8; 1280];
    assert_eq!(
        out,
        Obs::Ok(expected.clone()),
        "1280 output drifted: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(BODY_OUT_1280, "run", &[1u8]);
    assert_eq!(a, Obs::Ok(expected), "A 1280 output drifted: {}", a.repr());

    let a = harness::fitsh_hvm_obs(BODY_OUT_1281, "run", &[1u8]);
    let b_native = harness::container_native_obs(
        &harness::compile_body_container(BODY_OUT_1281, &Rv64imBodyMeta::default()),
        &[1u8],
        50_000_000,
    );
    let b_chain = harness::fitsh_rv64_obs(BODY_OUT_1281, &[1u8]);
    assert_eq!(
        a,
        Obs::Trap(39),
        "A output-overflow layer code drifted: {}",
        a.repr()
    );
    assert_eq!(
        b_native,
        Obs::Trap(71),
        "B native output-overflow fault code drifted: {}",
        b_native.repr()
    );
    assert_eq!(
        b_chain,
        Obs::Trap(155),
        "B chain output-overflow channel code drifted: {}",
        b_chain.repr()
    );

    for t in ["op:CAT:ImcRemap", "op:IRWHILE:ImcRemap"] {
        census::record_case(t, "g11.output_window");
    }
}

const BODY_ID_BYTE: &str = "return byte(data, 0) as bytes";

#[test]
fn g11_input_max_boundary() {
    let _g = g11_lock();

    let meta1280 = Rv64imBodyMeta {
        input_max: 1280,
        ..Default::default()
    };
    let input_eq = vec![9u8; 1280];
    let out = harness::assert3_full(
        BODY_ID_BYTE,
        &input_eq,
        None,
        &meta1280,
        harness::DEFAULT_RUST_OBS,
    );
    assert_eq!(
        out,
        Obs::Ok(vec![9]),
        "==1280 boundary drifted: {}",
        out.repr()
    );

    let input_over = vec![9u8; 1281];
    let a = harness::fitsh_hvm_obs(BODY_ID_BYTE, "run", &input_over);
    let b_chain = harness::fitsh_rv64_obs_with_meta(BODY_ID_BYTE, &input_over, &meta1280);
    assert_eq!(
        a,
        Obs::Trap(25),
        "A sandbox input-window code drifted: {}",
        a.repr()
    );
    assert_eq!(
        b_chain,
        Obs::Trap(25),
        "B chain input-window code drifted: {}",
        b_chain.repr()
    );
    let b_native = harness::container_native_obs(
        &harness::compile_body_container(BODY_ID_BYTE, &meta1280),
        &input_over,
        50_000_000,
    );
    let c = harness::rust_rv64_obs(
        &elf_fixture("median.elf"),
        &input_over,
        0,
        1280,
        1280,
        50_000_000,
    );
    assert_eq!(
        b_native,
        Obs::Trap(0),
        "B native input-window fault drifted: {}",
        b_native.repr()
    );
    assert_eq!(c, b_native, "C container input-window must match B native");

    let meta16 = Rv64imBodyMeta {
        input_max: 16,
        ..Default::default()
    };
    let input16 = vec![7u8; 16];
    let out = harness::assert3_full(
        BODY_ID_BYTE,
        &input16,
        None,
        &meta16,
        harness::DEFAULT_RUST_OBS,
    );
    assert_eq!(
        out,
        Obs::Ok(vec![7]),
        "==16 boundary drifted: {}",
        out.repr()
    );

    let input17 = vec![7u8; 17];
    let a = harness::fitsh_hvm_obs(BODY_ID_BYTE, "run", &input17);
    assert_eq!(
        a,
        Obs::Ok(vec![7]),
        "A has no container input_max declaration (interface): {}",
        a.repr()
    );
    let b_native = harness::container_native_obs(
        &harness::compile_body_container(BODY_ID_BYTE, &meta16),
        &input17,
        50_000_000,
    );
    let c = harness::rust_rv64_obs(
        &elf_fixture("median.elf"),
        &input17,
        0,
        16,
        1280,
        50_000_000,
    );
    let b_chain = harness::fitsh_rv64_obs_with_meta(BODY_ID_BYTE, &input17, &meta16);
    assert_eq!(
        b_native,
        Obs::Trap(0),
        "B native declared-window fault drifted: {}",
        b_native.repr()
    );
    assert_eq!(c, b_native, "C declared-window must match B native");
    assert_eq!(
        b_chain,
        Obs::Trap(155),
        "B chain declared-window fold drifted: {}",
        b_chain.repr()
    );

    census::record_case("op:BYTE:ImcRemap", "g11.input_window");
}

#[test]
fn g11_maincall_tx_vs_sandbox_parity() {
    let _g = g11_lock();

    let body = "var d = byte(data, 0) % 2\nvar z = 1 / d\nreturn 0x";
    let container = harness::compile_body_container(body, &Rv64imBodyMeta::default());
    let chex = hex::encode(&container);
    let src = rv64_wrapper(
        "TwMainParity",
        &chex,
        "        var t = self::go(data)\n        return 0x",
    );
    let key = "TwMainParity";

    let steps = vec![
        TestStep::DeployContract {
            contract_name: key.to_string(),
            description: "deploy parity wrapper".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "mine deploy".into(),
        },
        TestStep::SandboxCall {
            description: "sandbox odd input".into(),
            contract_key: key.to_string(),
            function: "run".into(),
            params: "0x03:bytes".to_string(),
        },
        TestStep::Verify {
            description: "sandbox Ok(empty)".into(),
            assertion: Assertion::ReturnEquals {
                expected: String::new(),
            },
        },
        TestStep::CallContractFitsh {
            description: "maincall tx odd input".into(),
            password: "123457".to_string(),
            fee: "1:248".to_string(),
            gas_max: 255,
            lib_bindings: vec![(key.to_string(), key.to_string())],
            fit_body: format!("var out = {key}::run(0x03)\nreturn out"),
        },
        TestStep::MintBlock {
            description: "mine ok tx".into(),
        },
        TestStep::Verify {
            description: "tx success on Ok input".into(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::ExpectStepFailure {
            description: "sandbox even input traps (runner channel, CalcTrap(155))".into(),
            error_contains: Some("CalcTrap(155)".to_string()),
            step: Box::new(TestStep::SandboxCall {
                description: "sandbox even input".into(),
                contract_key: key.to_string(),
                function: "run".into(),
                params: "0x02:bytes".to_string(),
            }),
        },
        TestStep::ExpectStepFailure {
            description: "maincall tx on trap input reverts at submit".into(),
            error_contains: Some("CalcTrap(155)".to_string()),
            step: Box::new(TestStep::CallContractFitsh {
                description: "maincall tx even input".into(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                lib_bindings: vec![(key.to_string(), key.to_string())],
                fit_body: format!("var out = {key}::run(0x02)\nreturn out"),
            }),
        },
        TestStep::CallContractFitsh {
            description: "maincall tx go direct".into(),
            password: "123457".to_string(),
            fee: "1:248".to_string(),
            gas_max: 255,
            lib_bindings: vec![(key.to_string(), key.to_string())],
            fit_body: format!("var out = {key}::go(0x03)\nreturn out"),
        },
        TestStep::MintBlock {
            description: "mine direct tx".into(),
        },
        TestStep::Verify {
            description: "go-direct tx success".into(),
            assertion: Assertion::TxSuccess,
        },
    ];
    let r = run_case("TWG11.MAINCALL", key, &src, steps);
    if !r.success {
        for st in &r.steps {
            eprintln!(
                "  step [{}] {} -> success={} output={:?}",
                st.step_type, st.description, st.success, st.output
            );
        }
    }
    assert!(
        r.success,
        "maincall parity case failed: {:?}",
        r.error_message
    );

    let addr = r.contract_addresses.get(key).expect("parity addr").clone();

    let s_ok = harness::chain_call_obs(&addr, "run", &[3u8]);
    assert_eq!(
        s_ok,
        Obs::Ok(Vec::new()),
        "sandbox Ok face drifted: {}",
        s_ok.repr()
    );
    let s_trap = harness::chain_call_obs(&addr, "run", &[2u8]);
    assert_eq!(
        s_trap,
        Obs::Trap(155),
        "sandbox trap face drifted: {}",
        s_trap.repr()
    );

    let b_native = harness::container_native_obs(&container, &[2u8], 50_000_000);
    assert_eq!(
        b_native,
        Obs::Trap(90),
        "B native div-zero code drifted: {}",
        b_native.repr()
    );

    census::record_case("g:div-zero-90", "g11.maincall");
}

const BODY_OUT_A: &str = "return 65 as bytes";
const BODY_OUT_B: &str = "return 66 as bytes";

#[test]
fn g11_update_contract_same_container_behavior() {
    let _g = g11_lock();
    let container_a = harness::compile_body_container(BODY_OUT_A, &Rv64imBodyMeta::default());
    let container_b = harness::compile_body_container(BODY_OUT_B, &Rv64imBodyMeta::default());

    let change_hook = "    abstract Change() { return 0 }\n";
    let src_v1 = rv64_wrapper_extra(
        "TwUpV1",
        &hex::encode(&container_a),
        "        return self::go(data)",
        change_hook,
    );

    let src_v2 = rv64_wrapper_extra(
        "TwUpV2",
        &hex::encode(&container_a),
        "        var t = self::go(data)\n        return t",
        change_hook,
    );
    let src_v3 = rv64_wrapper_extra(
        "TwUpV3",
        &hex::encode(&container_b),
        "        var u = self::go(data)\n        return u",
        change_hook,
    );
    assert_ne!(
        encoded_contract_size(&src_v1),
        encoded_contract_size(&src_v2),
        "v1/v2 sources must compile to different contracts"
    );

    let steps = vec![
        TestStep::DeployContract {
            contract_name: "TwUpV1".to_string(),
            description: "deploy v1".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "mine v1".into(),
        },
        TestStep::SandboxCall {
            description: "v1 behavior".into(),
            contract_key: "TwUpV1".into(),
            function: "run".into(),
            params: "0x:bytes".to_string(),
        },
        TestStep::Verify {
            description: "v1 outputs A".into(),
            assertion: Assertion::ReturnEquals {
                expected: "A".to_string(),
            },
        },
        TestStep::UpdateContract {
            description: "update v1 -> v2 (same container)".into(),
            contract_key: "TwUpV1".into(),
            new_contract_name: "TwUpV2".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "mine update v2".into(),
        },
        TestStep::SandboxCall {
            description: "v2 behavior (same container)".into(),
            contract_key: "TwUpV1".into(),
            function: "run".into(),
            params: "0x:bytes".to_string(),
        },
        TestStep::Verify {
            description: "v2 still outputs A".into(),
            assertion: Assertion::ReturnEquals {
                expected: "A".to_string(),
            },
        },
        TestStep::UpdateContract {
            description: "update v2 -> v3 (new container B)".into(),
            contract_key: "TwUpV1".into(),
            new_contract_name: "TwUpV3".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "mine update v3".into(),
        },
        TestStep::SandboxCall {
            description: "v3 behavior (container B active)".into(),
            contract_key: "TwUpV1".into(),
            function: "run".into(),
            params: "0x:bytes".to_string(),
        },
        TestStep::Verify {
            description: "v3 outputs B".into(),
            assertion: Assertion::ReturnEquals {
                expected: "B".to_string(),
            },
        },
    ];

    let case = SimpleTestCase {
        metadata: TestMetadata::new(
            "TWG11.UPDATE",
            "g11 update-contract behavior",
            "g11 update/redeploy form",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps,
        contracts: vec![
            ContractSource::new("TwUpV1", &src_v1),
            ContractSource::new("TwUpV2", &src_v2),
            ContractSource::new("TwUpV3", &src_v3),
        ],
    };
    let r = crate::tests::calc_conformance::gate_b::chain_runner().run_single(&case);
    assert!(r.success, "update case failed: {:?}", r.error_message);

    let addr = r
        .contract_addresses
        .get("TwUpV1")
        .expect("update addr")
        .clone();
    let a = harness::chain_call_obs(&addr, "run", &[]);
    assert_eq!(
        a,
        Obs::Ok(vec![0x42]),
        "post-update HTTP behavior drifted: {}",
        a.repr()
    );
    assert_eq!(
        a,
        harness::fitsh_rv64_obs(BODY_OUT_B, &[]),
        "post-update A/B divergence"
    );

    let addr2 = deploy_ok("TwUpRe", &src_v1.replace("TwUpV1 {", "TwUpRe {"));
    let a = harness::chain_call_obs(&addr2, "run", &[]);
    assert_eq!(
        a,
        Obs::Ok(vec![0x41]),
        "redeployed container behavior drifted: {}",
        a.repr()
    );
    assert_eq!(
        a,
        harness::fitsh_rv64_obs(BODY_OUT_A, &[]),
        "redeploy A/B divergence"
    );

    census::record_case("op:CU8:ImcRemap", "g11.update");
}

#[test]
fn g11_contract_size_boundary() {
    let _g = g11_lock();

    let mk_hvm = |n: usize, name: &str| -> String {
        let mut s = format!("pragma fitsh 1.0.0\n\ncontract {name} {{\n");
        for i in 0..n {
            let k = (i * 37 + 5) % 256;
            s.push_str(&format!(
                "    function external f{i}(data: bytes) -> bytes {{\n        return byte(data, {k}) as bytes\n    }}\n"
            ));
        }
        s.push_str("}\n");
        s
    };
    let deploys = |n: usize| -> bool {
        let name = format!("TwSzH{n}");
        let src = mk_hvm(n, &name);
        let r = run_case(
            &format!("TWG11.SZH{n}"),
            &name,
            &src,
            vec![
                TestStep::DeployContract {
                    contract_name: name.clone(),
                    description: "d".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "m".into(),
                },
            ],
        );
        r.success
    };

    assert!(
        deploys(650),
        "n=650 (encoded {} B) must deploy",
        encoded_contract_size(&mk_hvm(650, "x"))
    );
    assert!(
        !deploys(680),
        "n=680 (encoded {} B) must be rejected",
        encoded_contract_size(&mk_hvm(680, "x"))
    );
    let mut lo = 650usize;
    let mut hi = 680usize;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if deploys(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let hvm_size = encoded_contract_size(&mk_hvm(lo, "x"));
    let hvm_over_size = encoded_contract_size(&mk_hvm(hi, "x"));
    eprintln!(
        "g11 size boundary (HVM multi-function): max deployable n={lo} (encoded {hvm_size} B); \
         n={hi} rejected (encoded {hvm_over_size} B > max_tx_size 16384)"
    );
    assert!(hvm_over_size > hvm_size, "encoded size must grow with n");

    let src_max = mk_hvm(lo, "TwSzHMax");
    let addr = deploy_ok("TwSzHMax", &src_max);
    for i in [0usize, lo / 2, lo - 1] {
        let k = (i * 37 + 5) % 256;
        let body = format!("return byte(data, {k}) as bytes");

        let mut input = vec![0u8; 256];
        input[k] = k as u8;
        let a = harness::chain_call_obs(&addr, &format!("f{i}"), &input);
        let b = harness::fitsh_rv64_obs(&body, &input);
        assert_eq!(a, Obs::Ok(vec![k as u8]), "f{i} drifted: {}", a.repr());
        assert_eq!(a, b, "f{i} A/B divergence");
    }

    let err = deploy_fail("TwSzHOver", &mk_hvm(hi, "TwSzHOver"));
    assert!(
        err.contains("tx size") || err.contains("size"),
        "over-cap deploy must cite tx size, got: {err}"
    );

    let container = harness::compile_body_container(BODY_BRANCH, &Rv64imBodyMeta::default());
    let chex = hex::encode(&container);
    let mk_wrap = |n: usize, name: &str| -> String {
        let mut s = format!(
            "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
             function rv64im go(data: bytes) -> bytes = 0x{chex}\n"
        );
        for i in 0..n {
            s.push_str(&format!(
                "    function external h{i}(data: bytes) -> bytes {{\n        var t = self::go(data)\n        return t\n    }}\n"
            ));
        }
        s.push_str("}\n");
        s
    };
    let deploys_w = |n: usize| -> bool {
        let name = format!("TwSzW{n}");
        let src = mk_wrap(n, &name);
        let r = run_case(
            &format!("TWG11.SZW{n}"),
            &name,
            &src,
            vec![
                TestStep::DeployContract {
                    contract_name: name.clone(),
                    description: "d".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "m".into(),
                },
            ],
        );
        r.success
    };

    let mut lo_w = 300usize;
    let mut hi_w = 900usize;
    assert!(deploys_w(lo_w), "wrapper n=300 must deploy");
    if deploys_w(hi_w) {
        hi_w *= 2;
        while hi_w < 8000 && deploys_w(hi_w) {
            hi_w *= 2;
        }
    }
    while hi_w - lo_w > 1 {
        let mid = (lo_w + hi_w) / 2;
        if deploys_w(mid) {
            lo_w = mid;
        } else {
            hi_w = mid;
        }
    }
    let wrap_size = encoded_contract_size(&mk_wrap(lo_w, "x"));
    eprintln!(
        "g11 size boundary (rv64im wrapper): max deployable shims n={lo_w} (encoded {wrap_size} B); \
         n={hi_w} rejected"
    );
    assert!(wrap_size <= 16384);

    let src_wmax = mk_wrap(lo_w, "TwSzWMax");
    let addr_w = deploy_ok("TwSzWMax", &src_wmax);
    let native = harness::container_native_obs(&container, &[0u8], 50_000_000);
    let a0 = harness::chain_call_obs(&addr_w, "h0", &[0u8]);
    let al = harness::chain_call_obs(&addr_w, &format!("h{}", lo_w - 1), &[0u8]);
    assert_eq!(a0, native, "wrapper h0 vs native divergence: {}", a0.repr());
    assert_eq!(
        al,
        native,
        "wrapper h-last vs native divergence: {}",
        al.repr()
    );
    let err = deploy_fail("TwSzWOver", &mk_wrap(hi_w, "TwSzWOver"));
    assert!(
        err.contains("tx size") || err.contains("size"),
        "over-cap wrapper deploy must cite tx size, got: {err}"
    );

    census::record_case("op:BYTE:ImcRemap", "g11.size_boundary");
}

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
