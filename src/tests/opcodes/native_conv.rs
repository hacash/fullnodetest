use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.4.1",
            "hac_to_mei",
            "Test hac_to_mei(1) conversion",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeConversionTest",
            &native_conversion_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeConversionTest".to_string(),
                description: "Deploy native conversion contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_hac_to_mei()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![(
                    "NativeConversionTest".to_string(),
                    "NativeConversionTest".to_string(),
                )],
                fit_body: r#"var r = NativeConversionTest.test_hac_to_mei()
assert r == 1
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the test_hac_to_mei call".to_string(),
            },
            TestStep::Verify {
                description: "Verify hac_to_mei returns 100000000".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.4.2",
            "hac_to_zhu",
            "Test hac_to_zhu(1) conversion",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeConversionTest",
            &native_conversion_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeConversionTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_hac_to_zhu()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![(
                    "NativeConversionTest".to_string(),
                    "NativeConversionTest".to_string(),
                )],
                fit_body: r#"var r = NativeConversionTest.test_hac_to_zhu()
assert r == 100000000
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the test_hac_to_zhu call".to_string(),
            },
            TestStep::Verify {
                description: "Verify hac_to_zhu returns 1000000000000".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.4.3",
            "mei_to_hac",
            "Test mei_to_hac(100000000) conversion",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeConversionTest",
            &native_conversion_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeConversionTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_mei_to_hac()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![(
                    "NativeConversionTest".to_string(),
                    "NativeConversionTest".to_string(),
                )],
                fit_body: r#"var r = NativeConversionTest.test_mei_to_hac()
assert r == 7
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the test_mei_to_hac call".to_string(),
            },
            TestStep::Verify {
                description: "Verify mei_to_hac returns 1".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.4.4",
            "zhu_to_hac",
            "Test zhu_to_hac(1000000000000) conversion",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeConversionTest",
            &native_conversion_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeConversionTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_zhu_to_hac()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![(
                    "NativeConversionTest".to_string(),
                    "NativeConversionTest".to_string(),
                )],
                fit_body: r#"var r = NativeConversionTest.test_zhu_to_hac()
assert r == 100000000
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the test_zhu_to_hac call".to_string(),
            },
            TestStep::Verify {
                description: "Verify zhu_to_hac returns 1".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
