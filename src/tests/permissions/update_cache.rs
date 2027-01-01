use crate::testing::*;

const LIB_V1: &str = "CacheLibV1";
const LIB_V2: &str = "CacheLibV2";
const HOST_A: &str = "CacheHostA";
const HOST_B: &str = "CacheHostB";
const ISO_V1: &str = "IsoLibV1";
const ISO_V2: &str = "IsoLibV2";
const ISO_HOST: &str = "CacheIsoHost";
const PASS: &str = "123457";

fn host_source(contract_name: &str, lib_key: &str) -> String {
    format!(
        r#"
use pragma 0.1.0

contract {contract_name} {{
    library [
        V: {{{{{lib_key}}}}}
    ]

    abstract Change() {{
        return 0
    }}

    abstract Append() {{
        return 0
    }}

    function external ver() -> u64 {{
        return V.v()
    }}
}}
"#
    )
}

fn host_contract(name: &str, lib_key: &str) -> ContractSource {
    make_contract_source(name, &host_source(name, lib_key))
}

fn versioned_lib(name: &str, value: u64) -> String {
    format!(
        r#"
use pragma 0.1.0

contract {name} {{
    function external v() -> u64 {{
        return {value}
    }}
}}
"#
    )
}

fn lib_pair_sources(v1: &str, v2: &str) -> Vec<ContractSource> {
    vec![
        make_contract_source(v1, &versioned_lib(v1, 11)),
        make_contract_source(v2, &versioned_lib(v2, 22)),
    ]
}

fn deploy_step(name: &str) -> Vec<TestStep> {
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

fn update_tx(description: &str, target: &str, edit: serde_json::Value) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: PASS.to_string(),
        fee: "1:248".to_string(),
        gas_max: 64,
        actions: vec![ActionData::new(
            41,
            "ContractUpdate",
            serde_json::json!({
                "address": format!("{{{{{}}}}}", target),
                "edit": edit,
            }),
        )],
    }
}

fn verify(expected: Option<&str>) -> TestStep {
    TestStep::Verify {
        description: "Verify the update outcome".to_string(),
        assertion: match expected {
            Some(err) => Assertion::TxFailure {
                error_contains: Some(err.to_string()),
            },
            None => Assertion::TxSuccess,
        },
    }
}

fn sandbox_ver(host: &str) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Read ver() on {}", host),
        contract_key: host.to_string(),
        function: "ver".to_string(),
        params: "".to_string(),
    }
}

fn equals(v: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify the read-back equals {}", v),
        assertion: Assertion::ReturnEquals {
            expected: v.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    {
        let mut steps = deploy_step(LIB_V1);
        steps.extend(deploy_step(LIB_V2));
        steps.extend(deploy_step(HOST_A));
        steps.push(update_tx(
            "Point the host's library table at itself",
            HOST_A,
            serde_json::json!({
                "new_revision": 1,
                "library_add": [ format!("{{{{{}}}}}", HOST_A) ],
            }),
        ));
        steps.push(verify(Some("itself")));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.1",
                "library_add self-reference rejected at update time",
                "The update path must refuse a table entry equal to the target address",
                TestCategory::Contract,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: {
                let mut v = lib_pair_sources(LIB_V1, LIB_V2);
                v.push(host_contract(HOST_A, LIB_V1));
                v
            },
            steps,
        }));
    }

    {
        let mut steps = deploy_step(LIB_V1);
        steps.extend(deploy_step(LIB_V2));
        steps.extend(deploy_step(HOST_A));
        steps.push(update_tx(
            "Add a duplicate library entry",
            HOST_A,
            serde_json::json!({
                "new_revision": 1,
                "library_add": [ format!("{{{{{}}}}}", LIB_V1) ],
            }),
        ));
        steps.push(verify(Some("already")));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.2",
                "duplicate library_add rejected",
                "Appending an address already present must be refused, not silently doubled",
                TestCategory::Contract,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().edge()),
            contracts: {
                let mut v = lib_pair_sources(LIB_V1, LIB_V2);
                v.push(host_contract(HOST_A, LIB_V1));
                v
            },
            steps,
        }));
    }

    {
        let mut steps = deploy_step(LIB_V1);
        steps.extend(deploy_step(LIB_V2));
        steps.extend(deploy_step(HOST_A));
        steps.push(sandbox_ver(HOST_A));
        steps.push(equals("11"));
        steps.push(update_tx(
            "Replace idx 0 twice in one edit",
            HOST_A,
            serde_json::json!({
                "new_revision": 1,
                "library_replace_at": [
                    { "idx": 0, "address": format!("{{{{{}}}}}", LIB_V2) },
                    { "idx": 0, "address": format!("{{{{{}}}}}", LIB_V1) }
                ],
            }),
        ));
        steps.push(verify(Some("library replace index already exists")));
        steps.push(sandbox_ver(HOST_A));
        steps.push(equals("11"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.3",
                "double replace of one index in a single edit rejected",
                "LibraryError(106): library replace index already exists, table untouched",
                TestCategory::Contract,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().edge()),
            contracts: {
                let mut v = lib_pair_sources(LIB_V1, LIB_V2);
                v.push(host_contract(HOST_A, LIB_V1));
                v
            },
            steps,
        }));
    }

    {
        const PLAIN_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
        let mut steps = deploy_step(LIB_V1);
        steps.extend(deploy_step(LIB_V2));
        steps.extend(deploy_step(HOST_A));
        steps.push(update_tx(
            "Replace idx 0 with a non-contract address",
            HOST_A,
            serde_json::json!({
                "new_revision": 1,
                "library_replace_at": [
                    { "idx": 0, "address": PLAIN_ADDR }
                ],
            }),
        ));
        steps.push(verify(Some("is not CONTRACT")));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.4",
                "library_replace_at with a non-contract address rejected",
                "A privkey address is not a valid library entry",
                TestCategory::Contract,
                ExpectedOutcome::Failure,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security().edge()),
            contracts: {
                let mut v = lib_pair_sources(LIB_V1, LIB_V2);
                v.push(host_contract(HOST_A, LIB_V1));
                v
            },
            steps,
        }));
    }

    {
        let mut steps = deploy_step(ISO_V1);
        steps.extend(deploy_step(ISO_V2));
        steps.extend(deploy_step(ISO_HOST));
        steps.push(sandbox_ver(ISO_HOST));
        steps.push(equals("11"));
        steps.push(update_tx(
            "Re-point the isolated host to V2",
            ISO_HOST,
            serde_json::json!({
                "new_revision": 1,
                "library_replace_at": [
                    { "idx": 0, "address": format!("{{{{{}}}}}", ISO_V2) }
                ],
            }),
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the library swap".to_string(),
        });
        steps.push(verify(None));
        steps.push(sandbox_ver(ISO_HOST));
        steps.push(equals("22"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.5",
                "library swap takes effect for calls (single host)",
                "Isolated control mirroring 5.2.1: post-update ver() resolves the new library",
                TestCategory::Contract,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: {
                let mut v = lib_pair_sources(ISO_V1, ISO_V2);
                v.push(host_contract(ISO_HOST, ISO_V1));
                v
            },
            steps,
        }));
    }

    {
        let mut steps = deploy_step(LIB_V1);
        steps.extend(deploy_step(LIB_V2));
        steps.extend(deploy_step(HOST_A));
        steps.extend(deploy_step(HOST_B));
        steps.push(sandbox_ver(HOST_A));
        steps.push(equals("11"));
        steps.push(sandbox_ver(HOST_B));
        steps.push(equals("11"));
        steps.push(update_tx(
            "Re-point HostA to V2",
            HOST_A,
            serde_json::json!({
                "new_revision": 1,
                "library_replace_at": [
                    { "idx": 0, "address": format!("{{{{{}}}}}", LIB_V2) }
                ],
            }),
        ));
        steps.push(TestStep::MintBlock {
            description: "Mint the library swap".to_string(),
        });
        steps.push(verify(None));
        steps.push(sandbox_ver(HOST_A));
        steps.push(equals("22"));
        steps.push(TestStep::CallContractFitsh {
            description: "Re-read HostA through a real transaction call".to_string(),
            password: PASS.to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("A".to_string(), HOST_A.to_string())],
            fit_body: "var a = {{CacheHostA}}\nvar v = A.ver()\nassert v == 22\nreturn 0"
                .to_string(),
        });
        steps.push(TestStep::MintBlock {
            description: "Mint the real-tx read-back".to_string(),
        });
        steps.push(verify(None));
        steps.push(sandbox_ver(HOST_B));
        steps.push(equals("11"));
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                "UPX.5b",
                "two hosts share a library; swap is per-host",
                "Updating HostA's table switches HostA and leaves HostB resolving the old library",
                TestCategory::Contract,
                ExpectedOutcome::Success,
                TestPriority::P0,
            )
            .with_tags(TestTags::new().security()),
            contracts: {
                let mut v = lib_pair_sources(LIB_V1, LIB_V2);
                v.push(host_contract(HOST_A, LIB_V1));
                v.push(host_contract(HOST_B, LIB_V1));
                v
            },
            steps,
        }));
    }
}
