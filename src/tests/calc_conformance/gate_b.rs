use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::common::{self, OfficialImage};

use crate::testing::registry::SimpleTestCase;
use crate::testing::types::{
    Assertion, ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};

const API_PORT: u16 = 18098;
const P2P_PORT: u16 = 13031;

fn node_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/calc-conformance")
}

fn write_node_config() -> PathBuf {
    let dir = node_dir();
    let data = dir.join("data");
    let _ = fs::remove_dir_all(&data);
    fs::create_dir_all(&data).expect("data dir");
    let ini = dir.join("test.ini");
    fs::write(
        &ini,
        format!(
            "[engine]\ndata_dir = {data}\nfast_sync = false\n\n\
             [p2p]\nlisten_ip = 127.0.0.1\nlisten_port = {p2p}\nfind_nodes = false\naccept_nodes = false\n\n\
             [mint]\nchain_id = 1\ndiamond_form = true\n\n\
             [vm]\nlog_enable = false\n\n\
             [server]\nenable = true\nlisten_ip = 127.0.0.1\nlisten_port = {api}\n\n\
             [miner]\nenable = true\nreward = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\nmessage = calc_conformance\n",
            data = data.display(),
            p2p = P2P_PORT,
            api = API_PORT,
        ),
    )
    .expect("write ini");
    ini
}

static NODE_STARTED: AtomicBool = AtomicBool::new(false);

fn api_ready(api: &str) -> bool {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    client
        .get(format!("{api}query/latest"))
        .send()
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

pub fn chain_runner() -> std::sync::MutexGuard<'static, crate::testing::runner::TestRunner> {
    static R: std::sync::OnceLock<std::sync::Mutex<crate::testing::runner::TestRunner>> =
        std::sync::OnceLock::new();
    // A panicking test poisons the shared runner; recovering the guard keeps
    // one genuine failure from cascading into "PoisonError" for every later
    // case (the runner itself is only borrowed per `run_single`).
    R.get_or_init(|| std::sync::Mutex::new(crate::testing::runner::TestRunner::new(&launch_node())))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn launch_node() -> String {
    let api = format!("http://127.0.0.1:{API_PORT}/");
    if NODE_STARTED.swap(true, Ordering::SeqCst) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            if api_ready(&api) {
                return api;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("in-process fullnode never became ready on {api}");
    }
    let ini = write_node_config();
    let ini_str = ini.to_string_lossy().into_owned();
    thread::spawn(move || {
        crate::fullnode(&ini_str);
    });
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let start = Instant::now();
    let mut ok = false;
    while start.elapsed() < Duration::from_secs(120) {
        if let Ok(resp) = client.get(format!("{api}query/latest")).send()
            && resp.status().is_success()
        {
            ok = true;
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(ok, "in-process fullnode did not come up on {api}");
    api
}

fn wrapper_contract(image: &OfficialImage, container_hex: &str) -> ContractSource {
    let name = format!(
        "CalcConf{}{}",
        sanitize(&image.suite),
        sanitize(&image.name)
    );
    let src = format!(
        "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
         function rv64im go(data: bytes) -> bytes = 0x{container_hex}\n    \
         function external run(data: bytes) -> bytes {{\n        \
         return self::go(data)\n    }}\n}}\n"
    );
    ContractSource::new(&name, &src)
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub fn production_images(profile: u8) -> Vec<(OfficialImage, String)> {
    let mut out = Vec::new();
    for img in common::discover(profile) {
        if let Ok(c) = img.pack(&common::production_cap()) {
            if let Ok(e) = c.encode() {
                out.push((img, hex::encode(&e)));
            }
        }
    }
    out
}

fn image_case(idx: usize, image: &OfficialImage, container_hex: &str, gas: u8) -> SimpleTestCase {
    let key = wrapper_contract(image, container_hex).name;
    let mut steps = vec![
        TestStep::DeployContract {
            contract_name: key.clone(),
            description: format!("deploy {} (p{})", image.name, image.profile),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "mine deploy tx".into(),
        },
    ];
    if image.expect_trap {
        steps.extend([TestStep::ExpectStepFailure {
            description: "trap probe errors on chain".into(),
            error_contains: None,
            step: Box::new(TestStep::SandboxCall {
                description: format!("sandbox pure call {}", image.name),
                contract_key: key.clone(),
                function: "run".into(),
                params: "0x:bytes".to_string(),
            }),
        }]);
    } else {
        steps.extend([
            TestStep::SandboxCall {
                description: format!("sandbox pure call {}", image.name),
                contract_key: key.clone(),
                function: "run".into(),
                params: "0x:bytes".to_string(),
            },
            TestStep::Verify {
                description: "sandbox outcome matches Gate A (exit 0, empty output)".into(),
                assertion: Assertion::ReturnEquals {
                    expected: String::new(),
                },
            },
            TestStep::CallContractFitsh {
                description: format!("tx call self::go for {}", image.name),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: gas,
                lib_bindings: vec![(key.clone(), key.clone())],
                fit_body: format!("var out = {key}::run(0x00)\nreturn out"),
            },
            TestStep::MintBlock {
                description: "mine call tx".into(),
            },
            TestStep::Verify {
                description: "call tx succeeded on chain".into(),
                assertion: Assertion::TxSuccess,
            },
        ]);
    }
    let steps = steps;
    SimpleTestCase {
        metadata: TestMetadata::new(
            &format!("CALC.CHAIN.{idx:04}"),
            &format!("calc chain {} p{}", image.name, image.profile),
            &format!(
                "gate B chain path for {} [{}] profile {}",
                image.suite, image.name, image.profile
            ),
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps,
        contracts: vec![wrapper_contract(image, container_hex)],
    }
}

fn call_gas(mem_kib: u32, cycles: u64) -> u8 {
    let need = (64 + mem_kib as u64 * 16 + cycles) / 56 + 32;
    need.min(255) as u8
}

fn measure_cycles(image: &OfficialImage) -> u64 {
    let c = match image.pack(&common::production_cap()) {
        Ok(c) => c,
        Err(_) => return 10_000,
    };
    let cap = common::production_cap();
    let module = match vm::calc::verify::verify_container_with_cap(&c, &cap) {
        Ok(m) => m,
        Err(_) => return 10_000,
    };
    let (r, _, _, _) = vm::calc::interp::run_with_state(&module, &c, &[], 50_000_000);
    match r {
        Ok(run) => run.cycles_used,
        Err((_, used)) => used,
    }
}

fn run_chain_campaign(profiles: &[u8]) {
    let mut runner = chain_runner();

    let mut total = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for &p in profiles {
        let images = production_images(p);
        eprintln!("gate B: profile {p}: {} production images", images.len());
        for (idx, (image, hex)) in images.iter().enumerate() {
            let (cycles, mem_kib) = match image.pack(&common::production_cap()) {
                Ok(c) => {
                    let m = c.mem_kib;
                    (measure_cycles(image), m)
                }
                Err(_) => (10_000, 64),
            };
            let gas = call_gas(mem_kib, cycles);
            let case = image_case(idx, image, hex, gas);
            let result = runner.run_single(&case);
            total += 1;
            if !result.success {
                failed.push(format!(
                    "FAIL {} p{}: {}",
                    image.name,
                    image.profile,
                    result.error_message.unwrap_or_default()
                ));
            }
        }
    }
    eprintln!(
        "gate B: {}/{} chain cases passed",
        total - failed.len(),
        total
    );
    for f in &failed {
        eprintln!("  {f}");
    }
    assert!(total > 0, "no production-capacity official images found");
    assert!(
        failed.is_empty(),
        "gate B: {} of {} chain cases failed",
        failed.len(),
        total
    );
}

#[test]
fn gate_b_chain_campaign_all_profiles() {
    assert_eq!(std::env::consts::ARCH, "x86_64");
    run_chain_campaign(&[0, 1, 2, 3]);
}
