use crate::testing::*;

const OUT_PROBE: &str = "PermOutProbe";
const BARE_PROBE: &str = "PermBareProbe";
const NO_PERMIT_PROBE: &str = "PermNoPermitProbe";
const PASS: &str = "123457";

fn out_probe_sources() -> Vec<ContractSource> {
    vec![make_contract_source(OUT_PROBE, &perm_out_probe_contract())]
}

fn bare_probe_sources() -> Vec<ContractSource> {
    vec![make_contract_source(
        BARE_PROBE,
        &perm_bare_probe_contract(),
    )]
}

fn no_permit_sources() -> Vec<ContractSource> {
    vec![make_contract_source(
        NO_PERMIT_PROBE,
        &perm_no_permit_probe_contract(),
    )]
}

fn deploy(name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: name.to_string(),
            description: format!("Deploy {}", name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {}", name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain {}", name),
        },
    ]
}

fn call(body: &str, description: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "".to_string(),
        gas_max: gas,
        lib_bindings: vec![],
        fit_body: body.to_string(),
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the transfer outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    {
        let mut steps = deploy(OUT_PROBE);
        steps.push(call(
            &format!(
                "var p = {{{{{OUT_PROBE}}}}}\ntransfer_hac_to(p, zhu_to_hac(2 as u64))\nreturn 0"
            ),
            "Fund the Permit-only probe (no PayableHAC declared)",
            64,
        ));
        steps.push(verify(Some(
            "CallNotExist(451): abst call PayableHAC not found",
        )));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "OUTP.1",
                "incoming transfer demands PayableHAC on the receiving contract",
                "Permit-only probe: the funding transfer aborts on the mandatory receive-hook lookup",
                TestCategory::Transfer,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: out_probe_sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy(BARE_PROBE);
        steps.push(call(
            &format!(
                "var p = {{{{{BARE_PROBE}}}}}\ntransfer_hac_to(p, zhu_to_hac(2 as u64))\nreturn 0"
            ),
            "Fund the hookless probe (no hooks at all)",
            64,
        ));
        steps.push(verify(Some(
            "CallNotExist(451): abst call PayableHAC not found",
        )));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "OUTP.2",
                "incoming transfer to a hookless contract aborts",
                "No PayableHAC declared: the receive lookup fails and the tx is rejected",
                TestCategory::Transfer,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: bare_probe_sources(),
            steps,
        }));
    }

    {
        let mut steps = deploy(NO_PERMIT_PROBE);
        steps.push(call(
            &format!("var p = {{{{{NO_PERMIT_PROBE}}}}}\ntransfer_hac_to(p, zhu_to_hac(2 as u64))\nreturn 0"),
            "Fund the Payable-only probe",
            64,
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the funding".to_string(),
        });
        steps.push(verify(None));
        steps.push(call(
            &format!("var p = {{{{{NO_PERMIT_PROBE}}}}}\ntransfer_hac_from(p, zhu_to_hac(1 as u64))\nreturn 0"),
            "Pull 1 zhu out of the Payable-only probe",
            64,
        ));
        steps.push(verify(Some(
            "CallNotExist(451): abst call PermitHAC not found",
        )));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "OUTP.3",
                "outbound transfer demands PermitHAC (authorize wall)",
                "Payable-only probe: transfer_hac_from aborts on the mandatory PermitHAC lookup",
                TestCategory::Transfer,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: no_permit_sources(),
            steps,
        }));
    }
}
