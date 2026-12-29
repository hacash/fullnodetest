use super::common::{self, OfficialImage};

use crate::testing::registry::SimpleTestCase;
use crate::testing::types::{
    Assertion, ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};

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
    static NODE: std::sync::OnceLock<crate::Simulation> = std::sync::OnceLock::new();
    NODE.get_or_init(|| {
        let cfg = server::http::ServerConfig {
            listen_port: 0,
            enable: true,
            debug_routes: true,
            ..Default::default()
        };
        let author = field::Address::from_readable(
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            mainnet::params::address_policy().context(),
        )
        .unwrap();
        crate::Simulation::open(cfg, author).expect("start isolated conformance node")
    })
    .api_base
    .clone()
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
    let module = match rv64::verify::verify_container_with_cap(&c, &cap) {
        Ok(m) => m,
        Err(_) => return 10_000,
    };
    let (r, _, _, _) = rv64::interp::run_with_state(&module, &c, &[], 50_000_000);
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
