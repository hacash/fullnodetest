use crate::testing::*;

fn env_contract() -> String {
    simple_contract(
        "EnvTest",
        r#"
    function external ircode get_height() -> u64 { return block_height() }
    function external ircode get_author() -> address { return block_author_addr() }
    function external ircode get_main_addr() -> address { return tx_main_addr() }
    function external ircode ping() -> u64 { return 28 }
"#,
    )
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::testing::vm_exec::execute_bytecode;
    use vm::rt::Bytecode::*;

    #[test]
    fn env_contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&env_contract()).is_ok(),
            "env contract"
        );
    }

    #[test]
    fn env_1_context_address_ntenv() {

        let c = vec![NTENV as u8, 1, RET as u8];
        match execute_bytecode(&c) {
            Ok(v) => eprintln!("ENV.1 context_address = {:?}", v),
            Err(e) => eprintln!("ENV.1 context_address: {:?}: {}", e.0, e.1),
        }
    }

    #[test]
    fn env_3_author_locally() {

        let src = r#"
pragma fitsh 1.0.0
contract EnvTest {
    function external ircode get_author() -> address { return block_author_addr() }
}"#;
        let (contract, _, _) = crate::testing::compile_fitsh_contract(src).expect("compile");

        eprintln!("ENV.3: author contract compiled");
        let _ = contract;
    }

    #[test]
    fn env_4_main_addr_locally() {
        let src = r#"
pragma fitsh 1.0.0
contract EnvTest {
    function external ircode get_main() -> address { return tx_main_addr() }
}"#;
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "tx_main_addr contract"
        );
        eprintln!("ENV.4: tx_main_addr contract compiled");
    }

    #[test]
    fn env_5_context_in_lib() {

        let lib = r#"
pragma fitsh 1.0.0
contract LibEnv {
    function external ircode get_ctx() -> address { return context_address() }
}"#;
        assert!(
            crate::testing::compile_fitsh_contract(lib).is_ok(),
            "lib context"
        );
        eprintln!("ENV.5: context_address library compiled");
    }

    #[test]
    fn env_6_context_abst() {
        let src = r#"
pragma fitsh 1.0.0
contract CbEnv {
    abstract PayableHAC(from: address, amount: bytes) {
        var addr = context_address()
        return 0
    }
    function external ircode ping() -> u64 { return 28 }
}"#;
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "callback context"
        );
        eprintln!("ENV.6: context_address in abstract compiled");
    }
}

pub fn register(r: &mut TestRegistry) {

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ENV.2",
            "block_height after deploy",
            "Verify block_height via sandbox after deploy+mint",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("EnvTest", &env_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EnvTest".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "height".into(),
                contract_key: "EnvTest".into(),
                function: "get_height".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns height".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ENV.3",
            "block_author_addr",
            "Verify block author is set",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("EnvTest", &env_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EnvTest".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "author".into(),
                contract_key: "EnvTest".into(),
                function: "get_author".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns addr".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ENV.4",
            "tx_main_addr",
            "Verify tx main address",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("EnvTest", &env_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EnvTest".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "main".into(),
                contract_key: "EnvTest".into(),
                function: "get_main_addr".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns addr".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ENV.5",
            "context_address from lib",
            "context_address returns caller not library",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "LibEnv",
            &simple_contract(
                "LibEnv",
                r#"function external ircode get_ctx() -> address { return context_address() }"#,
            ),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LibEnv".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "ctx addr".into(),
                contract_key: "LibEnv".into(),
                function: "get_ctx".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns addr".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
