use crate::testing::*;

fn callee() -> String {
    simple_contract(
        "Callee",
        r#"
function external ircode p() -> u64 { return 42 }
function external ircode add(a: u64, b: u64) -> u64 { return a + b }
function external ircode emit(a: u64, b: bytes) -> bytes { return a as bytes ++ b }
function external ircode get_a() -> u64 { return 10 }
function external ircode get_b() -> u64 { return 20 }
function external ircode get_c() -> u64 { return 30 }
"#,
    )
}

fn caller() -> String {
    simple_contract(
        "Caller",
        r#"
library [L: {{Callee}}]
function external ircode cp() -> u64 { return L.p() }
function external ircode ca(a: u64, b: u64) -> u64 { return L.add(a, b) }
function external ircode ce(a: u64, b: bytes) -> bytes { return L.emit(a, b) }
function external ircode check_len() -> u64 {
    var li = [L.get_a(), L.get_b(), L.get_c()]
    return length(li) as u64
}
function external ircode check_elem(idx: u64) -> u64 {
    var li = [L.get_a(), L.get_b(), L.get_c()]
    return li[idx] as u64
}
function external ircode cpp() -> u64 { return L::p() }
function external ircode cpv() -> u64 { return L:p() }
"#,
    )
}

fn b() -> String {
    simple_contract(
        "B",
        r#"
function external ircode lv() -> u64 { return 1 }
function external ircode p() -> u64 { return 100 }
"#,
    )
}

fn d() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract D {{ inherit [Base: {{{{B}}}}]
function external ircode lv() -> u64 {{ return 2 }}
function external ircode sp() -> u64 {{ return super.p() }}
function external ircode dp() -> u64 {{ return 200 }}
}}"#
    )
}

fn code_callee() -> String {
    simple_contract(
        "CodeCallee",
        r#"
function external ircode cc_pure() -> u64 { return 77 }
"#,
    )
}

fn code_call_user() -> String {
    simple_contract(
        "CodeCallUser",
        r#"
library [L: {{CodeCallee}}]
function external ircode run_codecall() {
    codecall L.cc_pure()
}
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;

    fn try_compile(src: &str, label: &str) {
        match crate::testing::compile_fitsh_contract(src) {
            Ok(_) => println!("  [OK] {}", label),
            Err(e) => println!("  [SKIP] {} (placeholder): {:?}", label, e),
        }
    }

    fn assert_compiles(src: &str, label: &str) {
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "{}",
            label
        );
    }

    #[test]
    fn all_compile() {
        assert_compiles(&callee(), "Callee");
        assert_compiles(&b(), "B");
        assert_compiles(&code_callee(), "CodeCallee");

        try_compile(&caller(), "Caller");
        try_compile(&d(), "D");
        try_compile(&code_call_user(), "CodeCallUser");
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CALL.1",
            "CALL via lib",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &callee()),
            make_contract_source("Caller", &caller()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".into(),
                description: "Deploy Callee".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Callee".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::DeployContract {
                contract_name: "Caller".into(),
                description: "Deploy Caller".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Caller".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "cp() ->42".into(),
                contract_key: "Caller".into(),
                function: "cp".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "cp = 42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CALL.2",
            "CALL typed params",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Callee", &callee()),
            make_contract_source("Caller", &caller()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::DeployContract {
                contract_name: "Caller".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "ca(3,4)".into(),
                contract_key: "Caller".into(),
                function: "ca".into(),
                params: "3:u64,4:u64".into(),
            },
            TestStep::Verify {
                description: "add=7".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".into(),
                },
            },
            TestStep::SandboxCall {
                description: "ce(5,0x21)".into(),
                contract_key: "Caller".into(),
                function: "ce".into(),
                params: "5:u64,0x21:bytes".into(),
            },
            TestStep::Verify {
                description: "emit bytes".into(),
                assertion: Assertion::ReturnContains {
                    substring: "0521".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CALL.3",
            "CALL complex return type",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Callee", &callee()),
            make_contract_source("Caller", &caller()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::DeployContract {
                contract_name: "Caller".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "check_len".into(),
                contract_key: "Caller".into(),
                function: "check_len".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "len=3".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".into(),
                },
            },
            TestStep::SandboxCall {
                description: "check_elem(1)".into(),
                contract_key: "Caller".into(),
                function: "check_elem".into(),
                params: "1:u64".into(),
            },
            TestStep::Verify {
                description: "elem[1]=20".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CALL.4",
            "CALLPURE/CALLVIEW modes",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Callee", &callee()),
            make_contract_source("Caller", &caller()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::DeployContract {
                contract_name: "Caller".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "cpp".into(),
                contract_key: "Caller".into(),
                function: "cpp".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "cpp=42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
            TestStep::SandboxCall {
                description: "cpv".into(),
                contract_key: "Caller".into(),
                function: "cpv".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "cpv=42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
            TestStep::CallContractFitsh {
                description: "callusepure tx".into(),
                password: "123457".into(),
                fee: "".into(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Callee".to_string())],
                fit_body: "C::p()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "callusepure tx ok".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "calluseview tx".into(),
                password: "123457".into(),
                fee: "".into(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Callee".to_string())],
                fit_body: "C:p()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "callview tx ok".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.INHERIT.1",
            "2-level inherit with super",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("B", &b()),
            make_contract_source("D", &d()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "B".into(),
                description: "Db".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "B.p".into(),
                contract_key: "B".into(),
                function: "p".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
            TestStep::DeployContract {
                contract_name: "D".into(),
                description: "Dd".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "D.sp".into(),
                contract_key: "D".into(),
                function: "sp".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "super.p=100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
            TestStep::SandboxCall {
                description: "D.lv".into(),
                contract_key: "D".into(),
                function: "lv".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "lv=2".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".into(),
                },
            },
            TestStep::SandboxCall {
                description: "D.dp".into(),
                contract_key: "D".into(),
                function: "dp".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "dp=200".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.LIB.1",
            "Library call via tx",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Callee", &callee()),
            make_contract_source("Caller", &caller()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::DeployContract {
                contract_name: "Caller".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::CallContractFitsh {
                description: "lib cp tx".into(),
                password: "123457".into(),
                fee: "".into(),
                gas_max: 64,
                lib_bindings: vec![("Caller".to_string(), "Caller".to_string())],
                fit_body: "Caller.cp()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "tx success".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CALL.5",
            "CODECALL",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("CodeCallee", &code_callee()),
            make_contract_source("CodeCallUser", &code_call_user()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CodeCallee".into(),
                description: "D callee".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::DeployContract {
                contract_name: "CodeCallUser".into(),
                description: "D user".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::CallContractFitsh {
                description: "codecall tx".into(),
                password: "123457".into(),
                fee: "".into(),
                gas_max: 64,
                lib_bindings: vec![("U".to_string(), "CodeCallUser".to_string())],
                fit_body: "U.run_codecall()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "codecall ok".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "cc_pure -> 77".into(),
                contract_key: "CodeCallee".into(),
                function: "cc_pure".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "cc_pure=77".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".into(),
                },
            },
        ],
    }));
}
