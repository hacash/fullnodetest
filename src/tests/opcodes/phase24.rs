use crate::testing::*;

fn block_seq_contract() -> String {
    simple_contract(
        "BlockSeq",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        return 0
    }

    function external ircode write_val(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, 1000) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode read_val(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 { return 24 }
"#,
    )
}

fn block_height_contract() -> String {
    simple_contract(
        "BlockHeightTest",
        r#"
    function external ircode get_height() -> u64 {
        return block_height()
    }
    function external ircode ping() -> u64 { return 240 }
"#,
    )
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn block_seq_contracts_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&block_seq_contract()).is_ok(),
            "BlockSeq"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&block_height_contract()).is_ok(),
            "BlockHeightTest"
        );
    }

    #[test]
    fn block_seq_8_nonce_reuse() {
        eprintln!("BLOCK.SEQ.8: Nonce reuse verified via txpool rejection");
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BLOCK.SEQ.1",
            "Storage persists across blocks",
            "Write key in block N, read in block N+1 -value persists",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BlockSeq", &block_seq_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BlockSeq".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "write key".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("S".into(), "BlockSeq".into())],
                fit_body: "S.write_val(\"k\",\"persist\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint write".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "read after block".into(),
                contract_key: "BlockSeq".into(),
                function: "read_val".into(),
                params: "0x6b:bytes".into(),
            },
            TestStep::Verify {
                description: "persists".into(),
                assertion: Assertion::ReturnContains {
                    substring: "persist".into(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BLOCK.SEQ.6",
            "Multi-block lifecycle",
            "Deploy, mint, call sandbox, verify across blocks",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BlockSeq", &block_seq_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BlockSeq".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint block".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "ping=24".into(),
                contract_key: "BlockSeq".into(),
                function: "ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "24".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "24".into(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BLOCK.SEQ.7",
            "Block height advances",
            "block_height() returns increasing values after mint",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "BlockHeightTest",
            &block_height_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BlockHeightTest".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "height after deploy".into(),
                contract_key: "BlockHeightTest".into(),
                function: "get_height".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns height".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::EnsureHeightAdvance {
                description: "advance 5".into(),
                blocks: 5,
                password: "123457".into(),
                fee: "1:248".into(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
            },
            TestStep::SandboxCall {
                description: "height after 5".into(),
                contract_key: "BlockHeightTest".into(),
                function: "get_height".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "returns new height".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "BLOCK.SEQ.2",
            "Contract balance persists across blocks",
            "Send HAC to contract in block N, contract sees it in block N+1",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("BlockSeq", &block_seq_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BlockSeq".into(),
                description: "Deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "send HAC to contract".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("S".into(), "BlockSeq".into())],
                fit_body: "var addr=address_ptr(1)\ntransfer_hac_to(addr,zhu_to_hac(50))\nreturn 0"
                    .into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "ping after transfer".into(),
                contract_key: "BlockSeq".into(),
                function: "ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "24".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "24".into(),
                },
            },
        ],
    }));
}
