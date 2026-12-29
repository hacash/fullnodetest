use crate::testing::*;

const MAIN_PWD: &str = "123457";
const ALT_PWD: &str = "123456";
const MAIN_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const ALT_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const FEE: &str = "1:248";
const ADVANCE_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const GAS: u8 = 255;
const GAS_HIGH: u8 = 255;

const FLOW_PROTOCOL_V1: &str = "V4GovDefiProtocolV1";
const FLOW_PROTOCOL_V2: &str = "V4GovDefiProtocolV2";
const FLOW_GOV: &str = "V4GovDefiGov";

const MAL_PROTOCOL_V1: &str = "V4GovMalProtocolV1";
const MAL_PROTOCOL_V2: &str = "V4GovMalProtocolV2";
const MAL_GOV: &str = "V4GovMalGov";

const SAME_BLOCK_PROTOCOL_V1: &str = "V4GovSameProtocolV1";
const SAME_BLOCK_GOV: &str = "V4GovSameGov";

const BAD_PROTOCOL_V1: &str = "V4GovBadProtocolV1";
const BAD_PROTOCOL_V2: &str = "V4GovBadProtocolV2";
const BAD_GOV: &str = "V4GovBadGov";

const CB_PROTOCOL_V1: &str = "V4GovCbProtocolV1";
const CB_PROTOCOL_V2: &str = "V4GovCbProtocolV2";
const CB_GOV: &str = "V4GovCbGov";

pub fn register(registry: &mut TestRegistry) {
    register_flow_defi(registry);
    register_malicious_drain(registry);
    register_same_block(registry);
    register_bad_migration(registry);
    register_callback_version(registry);
    register_gov_snapshot(registry);
    register_gov_double_vote(registry);
    register_gov_quorum(registry);
    register_gov_timelock_early(registry);
    register_gov_timelock_single_execute(registry);
    register_gov_cancel(registry);
    register_gov_delegate_cycle(registry);
    register_gov_upgrade_malicious(registry);
    register_gov_sameblock_exact(registry);
    register_update_storage_migration(registry);
    register_update_selector_change(registry);
    register_update_callback_exact(registry);
    register_update_sameblock_call(registry);
}

fn protocol_v1(name: &str) -> String {
    simple_contract(
        name,
        r#"
    abstract Change() {
        return 0
    }

    abstract Append() {
        return 0
    }

    abstract PayableHAC(from_addr: address, amount: bytes) {
        self.save_bytes("cb_marker", "cb_v1")
        return 0
    }

    function external ircode init_pool() -> u64 {
        var phase = self.load_u64("init_phase")
        if phase == 0 {
            self.save_u64("reserve", 1000)
            self.save_u64("total_shares", 100)
            self.save_u64("init_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u64("alice_shares", 60)
            self.save_u64("bob_shares", 40)
            self.save_u64("init_phase", 2)
            return 2
        }
        if phase == 2 {
            self.save_u64("schema_version", 1)
            self.save_u64("migration_done", 0)
            self.save_u64("init_phase", 3)
            return 3
        }
        assert phase == 3
        return 3
    }

    function external ircode version() -> u64 {
        return 1
    }

    function external ircode get_reserve() -> u64 {
        return self.load_u64("reserve")
    }

    function external ircode get_total_shares() -> u64 {
        return self.load_u64("total_shares")
    }

    function external ircode get_schema_version() -> u64 {
        return self.load_u64("schema_version")
    }

    function external ircode migrate_v2() -> u64 {
        return 0
    }

    function external ircode deposit_v2(delta: u64) -> u64 {
        return self.load_u64("reserve") + delta
    }

    function external ircode read_cb_marker() -> bytes {
        var v = storage_load("cb_marker")
        if v is nil {
            return ""
        }
        return v as bytes
    }

    function save_u64(key: bytes, value: u64) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_bytes(key: bytes, value: bytes) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function load_u64(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return v as u64
    }
"#,
    )
}

fn protocol_v2(name: &str) -> String {
    protocol_v2_with_extra(name, "")
}

fn protocol_v2_malicious(name: &str) -> String {
    protocol_v2_with_extra(
        name,
        r#"
    function external ircode drain(to_addr: address) -> u64 {
        assert self.load_u64("drain_approved") == 1
        self.save_u64("reserve_v2", 0)
        self.save_address("drain_target", to_addr)
        return 1
    }
"#,
    )
}

fn protocol_v2_bad_migration(name: &str) -> String {
    let body = r#"
    function external ircode version() -> u64 {
        return 2
    }

    function external ircode migrate_v2() -> u64 {
        self.save_u64("migration_phase", 1)
        self.save_u64("reserve_v2", self.load_u64("reserve"))
        assert self.load_u64("reserve") == 999999
        self.save_u64("migration_done", 1)
        return 1
    }

    function external ircode get_migration_phase() -> u64 {
        return self.load_u64("migration_phase")
    }

    function external ircode get_reserve_v2() -> u64 {
        return self.load_u64("reserve_v2")
    }

    function save_u64(key: bytes, value: u64) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function load_u64(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return v as u64
    }
"#;
    simple_contract(name, body)
}

fn protocol_v2_with_extra(name: &str, extra: &str) -> String {
    let template = r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        self.save_bytes("cb_marker", "cb_v2")
        return 0
    }

    function external ircode version() -> u64 {
        return 2
    }

    function external ircode migrate_v2() -> u64 {
        assert self.load_u64("schema_version") == 1
        var phase = self.load_u64("migration_phase")
        if phase == 0 {
            self.save_u64("reserve_v2", self.load_u64("reserve"))
            self.save_u64("total_shares_v2", self.load_u64("total_shares"))
            self.save_u64("migration_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_u64("alice_shares_v2", self.load_u64("alice_shares"))
            self.save_u64("bob_shares_v2", self.load_u64("bob_shares"))
            self.save_u64("migration_phase", 2)
            return 2
        }
        if phase == 2 {
            self.save_u64("schema_version", 2)
            self.save_u64("migration_done", 1)
            self.save_u64("migration_phase", 3)
            return 3
        }
        assert phase == 3
        return 3
    }

    function external ircode deposit_v2(delta: u64) -> u64 {
        assert self.load_u64("migration_done") == 1
        var reserve = self.load_u64("reserve_v2") + delta
        var shares = self.load_u64("total_shares_v2") + (delta / 10)
        self.save_u64("reserve_v2", reserve)
        self.save_u64("total_shares_v2", shares)
        return reserve
    }

    function external ircode get_reserve() -> u64 {
        return self.load_u64("reserve")
    }

    function external ircode get_total_shares() -> u64 {
        return self.load_u64("total_shares")
    }

    function external ircode get_reserve_v2() -> u64 {
        return self.load_u64("reserve_v2")
    }

    function external ircode get_total_shares_v2() -> u64 {
        return self.load_u64("total_shares_v2")
    }

    function external ircode get_schema_version() -> u64 {
        return self.load_u64("schema_version")
    }

    function external ircode get_migration_done() -> u64 {
        return self.load_u64("migration_done")
    }

    function external ircode read_cb_marker() -> bytes {
        var v = storage_load("cb_marker")
        if v is nil {
            return ""
        }
        return v as bytes
    }

__EXTRA__

    function save_u64(key: bytes, value: u64) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_bytes(key: bytes, value: bytes) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_address(key: bytes, value: address) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function load_u64(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return v as u64
    }
"#;
    simple_contract(name, &template.replace("__EXTRA__", extra))
}

fn governance_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
    const TIMELOCK_BLOCKS = 12
    const QUORUM = 2

    function external ircode seed_power(voter_a: address, power_a: u64, voter_b: address, power_b: u64) -> u64 {
        var phase = self.load_u64("seed_phase")
        assert self.load_u64("seeded") == 0
        if phase == 0 {
            self.save_power(voter_a, power_a)
            self.save_u64("seed_phase", 1)
            return 1
        }
        if phase == 1 {
            self.save_power(voter_b, power_b)
            self.save_u64("seed_phase", 2)
            return 2
        }
        if phase == 2 {
            self.save_u64("total_power", power_a + power_b)
            self.save_u64("seeded", 1)
            self.save_u64("seed_phase", 3)
            return 3
        }
        assert phase == 3
        return 3
    }

    function external ircode propose_upgrade(target_addr: address, voter_a: address, voter_b: address, target_version: u64) -> u64 {
        var sender = tx_main_addr()
        assert self.load_power(sender) > 0

        var pid = self.load_u64("proposal_count")
        var phase = self.load_u64(self.proposal_phase_key(pid))
        assert self.load_u64(self.proposal_complete_key(pid)) == 0
        if phase == 0 {
            self.save_address(self.target_key(pid), target_addr)
            self.save_u64(self.target_version_key(pid), target_version)
            self.save_u64(self.proposal_phase_key(pid), 1)
            return pid
        }
        if phase == 1 {
            self.save_u64(self.status_key(pid), 1)
            self.save_u64(self.proposal_phase_key(pid), 2)
            return pid
        }
        assert phase >= 2
        return pid
    }

    function external ircode propose_upgrade_schedule(pid: u64) -> u64 {
        assert self.load_u64(self.status_key(pid)) == 1
        assert self.load_u64(self.proposal_phase_key(pid)) == 2
        self.save_u64(self.created_key(pid), block_height())
        self.save_u64(self.eta_key(pid), block_height() + TIMELOCK_BLOCKS)
        self.save_u64(self.proposal_phase_key(pid), 3)
        return pid
    }

    function external ircode propose_upgrade_snapshot(pid: u64, voter_a: address, voter_b: address) -> u64 {
        assert self.load_u64(self.status_key(pid)) == 1
        var phase = self.load_u64(self.proposal_phase_key(pid))
        if phase == 3 {
            self.save_u64(self.snapshot_key(pid, voter_a), self.load_power(voter_a))
            self.save_u64(self.proposal_phase_key(pid), 4)
            return pid
        }
        if phase == 4 {
            self.save_u64(self.snapshot_key(pid, voter_b), self.load_power(voter_b))
            self.save_u64(self.proposal_phase_key(pid), 5)
            return pid
        }
        if phase == 5 {
            self.save_u64("proposal_count", pid + 1)
            self.save_u64(self.proposal_complete_key(pid), 1)
            self.save_u64(self.proposal_phase_key(pid), 6)
            return pid
        }
        assert phase == 6
        return pid
    }

    function external ircode vote(pid: u64, support: u32) -> u64 {
        assert support <= 2
        assert self.load_u64(self.status_key(pid)) == 1
        assert self.load_u64(self.proposal_complete_key(pid)) == 1
        assert block_height() > self.load_u64(self.created_key(pid))

        var sender = tx_main_addr()
        var weight = self.load_u64(self.snapshot_key(pid, sender))
        assert weight > 0
        assert self.load_u64(self.vote_key(pid, sender)) == 0

        self.save_u64(self.vote_key(pid, sender), (support as u64) + 1)
        self.save_u64(self.total_votes_key(pid), self.load_u64(self.total_votes_key(pid)) + weight)
        if support == 1 {
            self.save_u64(self.for_votes_key(pid), self.load_u64(self.for_votes_key(pid)) + weight)
        }
        if support == 0 {
            self.save_u64(self.against_votes_key(pid), self.load_u64(self.against_votes_key(pid)) + weight)
        }
        return weight
    }

    function external ircode transfer_power(to_addr: address, amount: u64) -> u64 {
        var sender = tx_main_addr()
        var from_power = self.load_power(sender)
        assert from_power >= amount
        self.save_power(sender, from_power - amount)
        self.save_power(to_addr, self.load_power(to_addr) + amount)
        return 1
    }

    function external ircode cancel(pid: u64) -> u64 {
        var sender = tx_main_addr()
        assert self.load_u64(self.status_key(pid)) == 1
        assert self.load_power(sender) > 0
        self.save_u64(self.status_key(pid), 3)
        return 1
    }

    function external ircode delegate(to_addr: address) -> u64 {
        var sender = tx_main_addr()
        assert self.load_power(sender) > 0
        assert to_addr != sender

        var delegated_to_target = storage_load(self.delegate_key(to_addr))
        if delegated_to_target is nil {
            self.save_address(self.delegate_key(sender), to_addr)
        } else {
            assert (delegated_to_target as address) != sender
            self.save_address(self.delegate_key(sender), to_addr)
        }
        return 1
    }

    function external ircode execute(pid: u64) -> u64 {
        assert self.can_execute(pid) == 1
        self.save_u64(self.status_key(pid), 2)
        self.save_u64("last_executed_version", self.load_u64(self.target_version_key(pid)))
        return 1
    }

    function external ircode can_execute(pid: u64) -> u64 {
        if self.load_u64(self.status_key(pid)) == 0 {
            return 0
        }
        if self.load_u64(self.status_key(pid)) == 2 {
            return 0
        }
        if block_height() < self.load_u64(self.eta_key(pid)) {
            return 0
        }
        if self.load_u64(self.for_votes_key(pid)) < QUORUM {
            return 0
        }
        return 1
    }

    function external ircode get_proposal_count() -> u64 {
        return self.load_u64("proposal_count")
    }

    function external ircode get_status(pid: u64) -> u64 {
        return self.load_u64(self.status_key(pid))
    }

    function external ircode get_eta(pid: u64) -> u64 {
        return self.load_u64(self.eta_key(pid))
    }

    function external ircode get_target_version(pid: u64) -> u64 {
        return self.load_u64(self.target_version_key(pid))
    }

    function external ircode get_for_votes(pid: u64) -> u64 {
        return self.load_u64(self.for_votes_key(pid))
    }

    function external ircode get_total_votes(pid: u64) -> u64 {
        return self.load_u64(self.total_votes_key(pid))
    }

    function external ircode get_power(addr: address) -> u64 {
        return self.load_power(addr)
    }

    function external ircode get_snapshot_power(pid: u64, addr: address) -> u64 {
        return self.load_u64(self.snapshot_key(pid, addr))
    }

    function external ircode get_last_executed_version() -> u64 {
        return self.load_u64("last_executed_version")
    }

    function load_power(addr: address) -> u64 {
        return self.load_u64("power_" ++ addr)
    }

    function save_power(addr: address, value: u64) -> u32 {
        self.save_u64("power_" ++ addr, value)
        return 0
    }

    function status_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_status"
    }

    function created_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_created"
    }

    function eta_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_eta"
    }

    function target_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_target"
    }

    function target_version_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_target_version"
    }

    function proposal_phase_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_phase"
    }

    function proposal_complete_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_complete"
    }

    function snapshot_key(pid: u64, addr: address) -> bytes {
        return "prop_" ++ pid ++ "_snap_" ++ addr
    }

    function vote_key(pid: u64, addr: address) -> bytes {
        return "prop_" ++ pid ++ "_vote_" ++ addr
    }

    function for_votes_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_for"
    }

    function against_votes_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_against"
    }

    function total_votes_key(pid: u64) -> bytes {
        return "prop_" ++ pid ++ "_total"
    }

    function delegate_key(addr: address) -> bytes {
        return "delegate_" ++ addr
    }

    function save_u64(key: bytes, value: u64) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_address(key: bytes, value: address) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1000)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function load_u64(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return v as u64
    }
"#,
    )
}

fn selector_protocol_v1(name: &str) -> String {
    simple_contract(
        name,
        r#"
    abstract Change() {
        return 0
    }

    function external ircode version() -> u64 {
        return 1
    }

    function external ircode stable_selector() -> u64 {
        return 11
    }

    function external ircode legacy_entry() -> u64 {
        return 99
    }
"#,
    )
}

fn selector_protocol_v2(name: &str) -> String {
    simple_contract(
        name,
        r#"
    abstract Change() {
        return 0
    }

    function external ircode version() -> u64 {
        return 2
    }

    function external ircode stable_selector() -> u64 {
        return 22
    }

    function external ircode renamed_entry(value: u64) -> u64 {
        return value + 1
    }
"#,
    )
}

fn deploy_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint deploy {}", contract_name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after deploy {}", contract_name),
        },
    ]
}

fn tx_call(
    description: &str,
    password: &str,
    bindings: Vec<(&str, &str)>,
    body: &str,
    gas_max: u8,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: bindings
            .into_iter()
            .map(|(lib, key)| (lib.to_string(), key.to_string()))
            .collect(),
        fit_body: format!("{}\nreturn 0", body.trim()),
    }
}

fn mint_success(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {}", description),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain {}", description),
        },
        TestStep::Verify {
            description: format!("{} succeeded", description),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn sandbox_eq(contract_key: &str, function: &str, params: &str, expected: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("{}::{}({})", contract_key, function, params),
            contract_key: contract_key.to_string(),
            function: function.to_string(),
            params: params.to_string(),
        },
        TestStep::Verify {
            description: format!("{} returns {}", function, expected),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn assert_gov_state(
    steps: &mut Vec<TestStep>,
    gov_key: &str,
    proposal_count: u64,
    status: u64,
    for_votes: u64,
    last_executed_version: u64,
) {
    steps.extend(sandbox_eq(
        gov_key,
        "get_proposal_count",
        "",
        &proposal_count.to_string(),
    ));
    steps.extend(sandbox_eq(
        gov_key,
        "get_status",
        "0:u64",
        &status.to_string(),
    ));
    steps.extend(sandbox_eq(
        gov_key,
        "get_for_votes",
        "0:u64",
        &for_votes.to_string(),
    ));
    steps.extend(sandbox_eq(
        gov_key,
        "get_last_executed_version",
        "",
        &last_executed_version.to_string(),
    ));
}

fn update_contract_step(contract_key: &str, new_contract_name: &str) -> TestStep {
    TestStep::UpdateContract {
        description: format!("Update {} -> {}", contract_key, new_contract_name),
        contract_key: contract_key.to_string(),
        new_contract_name: new_contract_name.to_string(),
        gas_max: Some(GAS_HIGH),
    }
}

fn staged_call_steps(
    description: &str,
    success_description: &str,
    password: &str,
    bindings: Vec<(&str, &str)>,
    body: &str,
    gas_max: u8,
    stages: usize,
) -> Vec<TestStep> {
    let mut steps = Vec::new();
    for stage in 1..=stages {
        // The stages submit the same call body on purpose (the contract is a
        // phase state machine), but two identical tx payloads signed within
        // the same wall-clock second collide on hash and are rejected with
        // "tx already exists". Pad each stage's source with a distinct
        // never-taken branch so the compiled payload (and transaction ID) differs.
        let padded =
            format!("var __stage_pad = {stage} as u64\nif __stage_pad == 0 {{ return 0 }}\n{body}");
        steps.push(tx_call(
            &format!("{description} stage {stage}"),
            password,
            bindings.clone(),
            &padded,
            gas_max,
        ));
        steps.extend(mint_success(&format!(
            "{success_description} stage {stage}"
        )));
    }
    steps
}

fn init_protocol_steps(protocol_key: &str) -> Vec<TestStep> {
    staged_call_steps(
        "Initialize V1 DeFi pool state",
        "protocol init",
        MAIN_PWD,
        vec![("P", protocol_key)],
        "P.init_pool()",
        GAS,
        3,
    )
}

fn seed_governance_steps(gov_key: &str) -> Vec<TestStep> {
    staged_call_steps(
        "Seed governance voting power",
        "governance seed",
        MAIN_PWD,
        vec![("G", gov_key)],
        &format!("G.seed_power({MAIN_ADDR}, 1, {ALT_ADDR}, 1)"),
        GAS,
        3,
    )
}

fn propose_upgrade_steps(protocol_key: &str, gov_key: &str) -> Vec<TestStep> {
    let body = format!("G.propose_upgrade({{{{{protocol_key}}}}}, {MAIN_ADDR}, {ALT_ADDR}, 2)");
    let mut steps = staged_call_steps(
        "Propose protocol upgrade core",
        "governance proposal core",
        MAIN_PWD,
        vec![("G", gov_key), ("P", protocol_key)],
        &body,
        GAS,
        2,
    );
    steps.extend(staged_call_steps(
        "Schedule protocol upgrade proposal",
        "governance proposal schedule",
        MAIN_PWD,
        vec![("G", gov_key)],
        "G.propose_upgrade_schedule(0)",
        GAS,
        1,
    ));
    steps.extend(staged_call_steps(
        "Snapshot protocol upgrade voting power",
        "governance proposal snapshot",
        MAIN_PWD,
        vec![("G", gov_key)],
        &format!("G.propose_upgrade_snapshot(0, {MAIN_ADDR}, {ALT_ADDR})"),
        GAS,
        3,
    ));
    steps
}

fn migrate_v2_steps(protocol_key: &str, description: &str) -> Vec<TestStep> {
    staged_call_steps(
        description,
        description,
        MAIN_PWD,
        vec![("P", protocol_key)],
        "P.migrate_v2()",
        GAS,
        3,
    )
}

fn vote_for_steps(gov_key: &str, password: &str, description: &str) -> Vec<TestStep> {
    let mut steps = vec![tx_call(
        description,
        password,
        vec![("G", gov_key)],
        "G.vote(0, 1)",
        GAS,
    )];
    steps.extend(mint_success(description));
    steps
}

fn execute_governance_steps(gov_key: &str) -> Vec<TestStep> {
    let mut steps = vec![TestStep::EnsureHeightAdvance {
        description: "Advance past governance timelock".to_string(),
        blocks: 12,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: ADVANCE_TO.to_string(),
    }];
    steps.push(tx_call(
        "Execute approved governance proposal",
        MAIN_PWD,
        vec![("G", gov_key)],
        "G.execute(0)",
        GAS,
    ));
    steps.extend(mint_success("governance execute"));
    steps
}

fn governance_approval_steps(protocol_key: &str, gov_key: &str) -> Vec<TestStep> {
    let mut steps = Vec::new();
    steps.extend(seed_governance_steps(gov_key));
    steps.extend(propose_upgrade_steps(protocol_key, gov_key));
    steps.extend(vote_for_steps(gov_key, MAIN_PWD, "Vote A for upgrade"));
    steps.extend(vote_for_steps(gov_key, ALT_PWD, "Vote B for upgrade"));
    steps.extend(execute_governance_steps(gov_key));
    steps
}

fn same_block_bypass_steps(protocol_key: &str, gov_key: &str) -> Vec<TestStep> {
    let body = format!(
        "G.propose_upgrade({{{{{protocol_key}}}}}, {MAIN_ADDR}, {ALT_ADDR}, 2)\nG.vote(0, 1)\nG.execute(0)"
    );
    vec![expect_step_failure(
        "Try propose, vote, execute in one transaction",
        tx_call(
            "Try propose, vote, execute in one transaction",
            MAIN_PWD,
            vec![("G", gov_key), ("P", protocol_key)],
            &body,
            GAS_HIGH,
        ),
    )]
}

fn register_flow_defi(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_steps(FLOW_PROTOCOL_V1));
    steps.extend(deploy_steps(FLOW_GOV));
    steps.extend(init_protocol_steps(FLOW_PROTOCOL_V1));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "version", "", "1"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_total_shares", "", "100"));
    steps.extend(seed_governance_steps(FLOW_GOV));
    steps.extend(propose_upgrade_steps(FLOW_PROTOCOL_V1, FLOW_GOV));
    steps.extend(sandbox_eq(FLOW_GOV, "get_proposal_count", "", "1"));
    steps.extend(sandbox_eq(FLOW_GOV, "get_status", "0:u64", "1"));
    steps.extend(sandbox_eq(FLOW_GOV, "get_target_version", "0:u64", "2"));
    steps.extend(sandbox_eq(FLOW_GOV, "can_execute", "0:u64", "0"));
    steps.extend(vote_for_steps(FLOW_GOV, MAIN_PWD, "Vote A using snapshot"));
    steps.push(tx_call(
        "Transfer A voting power to B after A vote",
        MAIN_PWD,
        vec![("G", FLOW_GOV)],
        &format!("G.transfer_power({ALT_ADDR}, 1)"),
        GAS,
    ));
    steps.extend(mint_success("post-vote power transfer"));
    steps.extend(sandbox_eq(
        FLOW_GOV,
        "get_power",
        &format!("{ALT_ADDR}:address"),
        "2",
    ));
    steps.extend(sandbox_eq(
        FLOW_GOV,
        "get_snapshot_power",
        &format!("0:u64,{ALT_ADDR}:address"),
        "1",
    ));
    steps.extend(vote_for_steps(
        FLOW_GOV,
        ALT_PWD,
        "Vote B using original snapshot",
    ));
    steps.extend(sandbox_eq(FLOW_GOV, "get_for_votes", "0:u64", "2"));
    steps.extend(sandbox_eq(FLOW_GOV, "can_execute", "0:u64", "0"));
    steps.extend(execute_governance_steps(FLOW_GOV));
    steps.extend(sandbox_eq(FLOW_GOV, "get_status", "0:u64", "2"));
    steps.extend(sandbox_eq(FLOW_GOV, "can_execute", "0:u64", "0"));
    steps.extend(sandbox_eq(FLOW_GOV, "get_last_executed_version", "", "2"));
    steps.push(update_contract_step(FLOW_PROTOCOL_V1, FLOW_PROTOCOL_V2));
    steps.extend(mint_success("protocol update to V2"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "version", "", "2"));
    steps.extend(migrate_v2_steps(
        FLOW_PROTOCOL_V1,
        "Run V2 storage migration",
    ));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_migration_done", "", "1"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_schema_version", "", "2"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_reserve_v2", "", "1000"));
    steps.extend(sandbox_eq(
        FLOW_PROTOCOL_V1,
        "get_total_shares_v2",
        "",
        "100",
    ));
    steps.push(tx_call(
        "Use V2 after migration",
        MAIN_PWD,
        vec![("P", FLOW_PROTOCOL_V1)],
        "P.deposit_v2(50)",
        GAS,
    ));
    steps.extend(mint_success("V2 deposit"));
    steps.extend(sandbox_eq(FLOW_PROTOCOL_V1, "get_reserve_v2", "", "1050"));
    steps.extend(sandbox_eq(
        FLOW_PROTOCOL_V1,
        "get_total_shares_v2",
        "",
        "105",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.GOV.UPGRADE.DEFI",
            "Governance-controlled DeFi upgrade",
            "Snapshot voting, timelock, single execute gate, real ContractUpdate, and V1->V2 storage migration for a live DeFi protocol",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(FLOW_PROTOCOL_V1, &protocol_v1(FLOW_PROTOCOL_V1)),
            make_contract_source(FLOW_PROTOCOL_V2, &protocol_v2(FLOW_PROTOCOL_V2)),
            make_contract_source(FLOW_GOV, &governance_contract(FLOW_GOV)),
        ],
        steps,
    }));
}

fn register_malicious_drain(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_steps(MAL_PROTOCOL_V1));
    steps.extend(deploy_steps(MAL_GOV));
    steps.extend(init_protocol_steps(MAL_PROTOCOL_V1));
    steps.extend(governance_approval_steps(MAL_PROTOCOL_V1, MAL_GOV));
    steps.push(update_contract_step(MAL_PROTOCOL_V1, MAL_PROTOCOL_V2));
    steps.extend(mint_success("malicious V2 update"));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "version", "", "2"));
    steps.extend(migrate_v2_steps(
        MAL_PROTOCOL_V1,
        "Run malicious V2 migration before drain attempt",
    ));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "get_reserve_v2", "", "1000"));
    steps.push(expect_step_failure(
        "Attacker calls malicious drain",
        tx_call(
            "Attacker calls malicious drain",
            ALT_PWD,
            vec![("P", MAL_PROTOCOL_V1)],
            &format!("P.drain({ALT_ADDR})"),
            GAS,
        ),
    ));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "version", "", "2"));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(MAL_PROTOCOL_V1, "get_reserve_v2", "", "1000"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.GOV.UPGRADE.MALICIOUS_DRAIN",
            "Malicious upgrade drain is blocked",
            "A governance-approved malicious V2 adds drain(), but an unauthorized attacker call must fail before reserves can be drained",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(MAL_PROTOCOL_V1, &protocol_v1(MAL_PROTOCOL_V1)),
            make_contract_source(MAL_PROTOCOL_V2, &protocol_v2_malicious(MAL_PROTOCOL_V2)),
            make_contract_source(MAL_GOV, &governance_contract(MAL_GOV)),
        ],
        steps,
    }));
}

fn register_same_block(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_steps(SAME_BLOCK_PROTOCOL_V1));
    steps.extend(deploy_steps(SAME_BLOCK_GOV));
    steps.extend(seed_governance_steps(SAME_BLOCK_GOV));
    let body = format!(
        "G.propose_upgrade({{{{{SAME_BLOCK_PROTOCOL_V1}}}}}, {MAIN_ADDR}, {ALT_ADDR}, 2)\nG.vote(0, 1)\nG.execute(0)"
    );
    steps.push(expect_step_failure(
        "Try propose, vote, execute in one block",
        tx_call(
            "Try propose, vote, execute in one block",
            MAIN_PWD,
            vec![("G", SAME_BLOCK_GOV), ("P", SAME_BLOCK_PROTOCOL_V1)],
            &body,
            GAS_HIGH,
        ),
    ));
    steps.extend(sandbox_eq(SAME_BLOCK_GOV, "get_proposal_count", "", "0"));
    steps.extend(sandbox_eq(
        SAME_BLOCK_GOV,
        "get_last_executed_version",
        "",
        "0",
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.GOV.UPGRADE.SAME_BLOCK",
            "Same-block governance bypass fails",
            "propose_upgrade, vote, and execute in the same transaction/block must fail due snapshot/timelock guards",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(SAME_BLOCK_PROTOCOL_V1, &protocol_v1(SAME_BLOCK_PROTOCOL_V1)),
            make_contract_source(SAME_BLOCK_GOV, &governance_contract(SAME_BLOCK_GOV)),
        ],
        steps,
    }));
}

fn register_bad_migration(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_steps(BAD_PROTOCOL_V1));
    steps.extend(deploy_steps(BAD_GOV));
    steps.extend(init_protocol_steps(BAD_PROTOCOL_V1));
    steps.extend(governance_approval_steps(BAD_PROTOCOL_V1, BAD_GOV));
    steps.push(update_contract_step(BAD_PROTOCOL_V1, BAD_PROTOCOL_V2));
    steps.extend(mint_success("bad migration V2 update"));
    steps.push(expect_step_failure(
        "Run failing migration after partial write",
        tx_call(
            "Run failing migration after partial write",
            MAIN_PWD,
            vec![("P", BAD_PROTOCOL_V1)],
            "P.migrate_v2()",
            GAS,
        ),
    ));
    steps.extend(sandbox_eq(BAD_PROTOCOL_V1, "version", "", "2"));
    steps.extend(sandbox_eq(BAD_PROTOCOL_V1, "get_migration_phase", "", "0"));
    steps.extend(sandbox_eq(BAD_PROTOCOL_V1, "get_reserve_v2", "", "0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.GOV.UPGRADE.BAD_MIGRATION",
            "Bad migration rolls back",
            "V2 migration writes a phase marker then fails; tx failure should keep update state consistent and rollback migration writes",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(BAD_PROTOCOL_V1, &protocol_v1(BAD_PROTOCOL_V1)),
            make_contract_source(BAD_PROTOCOL_V2, &protocol_v2_bad_migration(BAD_PROTOCOL_V2)),
            make_contract_source(BAD_GOV, &governance_contract(BAD_GOV)),
        ],
        steps,
    }));
}

fn register_callback_version(registry: &mut TestRegistry) {
    let mut steps = Vec::new();
    steps.extend(deploy_steps(CB_PROTOCOL_V1));
    steps.extend(deploy_steps(CB_GOV));
    steps.extend(init_protocol_steps(CB_PROTOCOL_V1));
    steps.push(tx_call(
        "Trigger V1 PayableHAC callback",
        MAIN_PWD,
        vec![("P", CB_PROTOCOL_V1)],
        "var pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(10 as u64))",
        GAS,
    ));
    steps.extend(mint_success("V1 payable callback"));
    steps.extend(sandbox_eq(CB_PROTOCOL_V1, "read_cb_marker", "", "cb_v1"));
    steps.extend(governance_approval_steps(CB_PROTOCOL_V1, CB_GOV));
    steps.push(update_contract_step(CB_PROTOCOL_V1, CB_PROTOCOL_V2));
    steps.push(tx_call(
        "Trigger PayableHAC in the same block as update",
        MAIN_PWD,
        vec![("P", CB_PROTOCOL_V1)],
        "var pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(5 as u64))",
        GAS,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint update plus callback transfer".to_string(),
    });
    steps.push(TestStep::MintBlockDrain {
        description: "Drain update plus callback transfer".to_string(),
    });
    steps.extend(sandbox_eq(CB_PROTOCOL_V1, "version", "", "2"));
    steps.extend(sandbox_eq(CB_PROTOCOL_V1, "read_cb_marker", "", "cb_v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.GOV.UPGRADE.CALLBACK_VERSION",
            "Callback uses deterministic upgraded version",
            "After governance-controlled update, a same-block PayableHAC callback is resolved deterministically to the active V2 code",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(CB_PROTOCOL_V1, &protocol_v1(CB_PROTOCOL_V1)),
            make_contract_source(CB_PROTOCOL_V2, &protocol_v2(CB_PROTOCOL_V2)),
            make_contract_source(CB_GOV, &governance_contract(CB_GOV)),
        ],
        steps,
    }));
}

fn register_gov_snapshot(registry: &mut TestRegistry) {
    let protocol = "V4GovSnapshotProtocolV1";
    let gov = "V4GovSnapshotGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(propose_upgrade_steps(protocol, gov));
    steps.extend(vote_for_steps(
        gov,
        MAIN_PWD,
        "Vote A before power transfer",
    ));
    steps.push(tx_call(
        "Transfer A voting power after snapshot vote",
        MAIN_PWD,
        vec![("G", gov)],
        &format!("G.transfer_power({ALT_ADDR}, 1)"),
        GAS,
    ));
    steps.extend(mint_success("post-vote voting power transfer"));
    steps.extend(vote_for_steps(
        gov,
        ALT_PWD,
        "Vote B from original snapshot",
    ));
    steps.extend(sandbox_eq(
        gov,
        "get_power",
        &format!("{ALT_ADDR}:address"),
        "2",
    ));
    steps.extend(sandbox_eq(
        gov,
        "get_snapshot_power",
        &format!("0:u64,{ALT_ADDR}:address"),
        "1",
    ));
    steps.extend(sandbox_eq(gov, "get_for_votes", "0:u64", "2"));
    steps.extend(sandbox_eq(gov, "get_total_votes", "0:u64", "2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.SNAPSHOT.1",
            "Governance snapshot resists post-vote power transfer",
            "Voting power is snapshotted at proposal creation, so transferring power after A votes lets B use only B's original weight and cannot double-count A's transferred weight",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_double_vote(registry: &mut TestRegistry) {
    let protocol = "V4GovDoubleProtocolV1";
    let gov = "V4GovDoubleGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(propose_upgrade_steps(protocol, gov));
    steps.extend(vote_for_steps(gov, MAIN_PWD, "First vote by A"));
    steps.extend(sandbox_eq(gov, "get_for_votes", "0:u64", "1"));
    steps.push(expect_step_failure(
        "Second vote by A must fail",
        tx_call(
            "Second vote by A must fail",
            MAIN_PWD,
            vec![("G", gov)],
            "G.vote(0, 1)",
            GAS,
        ),
    ));
    assert_gov_state(&mut steps, gov, 1, 1, 1, 0);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.DOUBLE.1",
            "Governance rejects duplicate votes",
            "The same address cannot vote twice on one proposal; the second fullnode transaction must fail instead of adding weight again",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_quorum(registry: &mut TestRegistry) {
    let protocol = "V4GovQuorumProtocolV1";
    let gov = "V4GovQuorumGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(propose_upgrade_steps(protocol, gov));
    steps.extend(vote_for_steps(gov, MAIN_PWD, "Only A votes for upgrade"));
    steps.extend(sandbox_eq(gov, "get_for_votes", "0:u64", "1"));
    steps.extend(sandbox_eq(gov, "can_execute", "0:u64", "0"));
    steps.push(TestStep::EnsureHeightAdvance {
        description: "Advance past timelock with quorum still unmet".to_string(),
        blocks: 6,
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        to: ADVANCE_TO.to_string(),
    });
    steps.extend(sandbox_eq(gov, "can_execute", "0:u64", "0"));
    steps.push(expect_step_failure(
        "Execute without quorum must fail",
        tx_call(
            "Execute without quorum must fail",
            MAIN_PWD,
            vec![("G", gov)],
            "G.execute(0)",
            GAS,
        ),
    ));
    assert_gov_state(&mut steps, gov, 1, 1, 1, 0);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.QUORUM.1",
            "Governance quorum gates execution",
            "A majority-looking single yes vote is not enough when the proposal has not reached the configured quorum",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_timelock_early(registry: &mut TestRegistry) {
    let protocol = "V4GovTimelockEarlyProtocolV1";
    let gov = "V4GovTimelockEarlyGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(propose_upgrade_steps(protocol, gov));
    steps.extend(vote_for_steps(
        gov,
        MAIN_PWD,
        "Vote A for early timelock test",
    ));
    steps.extend(vote_for_steps(
        gov,
        ALT_PWD,
        "Vote B for early timelock test",
    ));
    steps.extend(sandbox_eq(gov, "get_for_votes", "0:u64", "2"));
    steps.extend(sandbox_eq(gov, "can_execute", "0:u64", "0"));
    steps.push(expect_step_failure(
        "Execute before timelock must fail",
        tx_call(
            "Execute before timelock must fail",
            MAIN_PWD,
            vec![("G", gov)],
            "G.execute(0)",
            GAS,
        ),
    ));
    assert_gov_state(&mut steps, gov, 1, 1, 2, 0);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.TIMELOCK.1",
            "Governance timelock blocks early execution",
            "Even with quorum reached, execute before eta must fail through the fullnode transaction path",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_timelock_single_execute(registry: &mut TestRegistry) {
    let protocol = "V4GovTimelockOnceProtocolV1";
    let gov = "V4GovTimelockOnceGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(governance_approval_steps(protocol, gov));
    steps.extend(sandbox_eq(gov, "get_status", "0:u64", "2"));
    steps.extend(sandbox_eq(gov, "get_last_executed_version", "", "2"));
    steps.push(expect_step_failure(
        "Second execute must fail",
        tx_call(
            "Second execute must fail",
            MAIN_PWD,
            vec![("G", gov)],
            "G.execute(0)",
            GAS,
        ),
    ));
    assert_gov_state(&mut steps, gov, 1, 2, 2, 2);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.TIMELOCK.2",
            "Governance execute is single-use after timelock",
            "After timelock and one successful execute, a second execute of the same proposal must fail",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_cancel(registry: &mut TestRegistry) {
    let protocol = "V4GovCancelProtocolV1";
    let gov = "V4GovCancelGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(propose_upgrade_steps(protocol, gov));
    steps.push(tx_call(
        "Cancel active proposal",
        MAIN_PWD,
        vec![("G", gov)],
        "G.cancel(0)",
        GAS,
    ));
    steps.extend(mint_success("proposal cancel"));
    steps.extend(sandbox_eq(gov, "get_status", "0:u64", "3"));
    steps.push(expect_step_failure(
        "Vote after cancel must fail",
        tx_call(
            "Vote after cancel must fail",
            MAIN_PWD,
            vec![("G", gov)],
            "G.vote(0, 1)",
            GAS,
        ),
    ));
    assert_gov_state(&mut steps, gov, 1, 3, 0, 0);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.CANCEL.1",
            "Canceled proposal rejects later votes",
            "Once proposer/admin cancellation marks a proposal canceled, later vote or execute attempts must fail",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_delegate_cycle(registry: &mut TestRegistry) {
    let gov = "V4GovDelegateGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.push(tx_call(
        "A delegates to B",
        MAIN_PWD,
        vec![("G", gov)],
        &format!("G.delegate({ALT_ADDR})"),
        GAS,
    ));
    steps.extend(mint_success("A delegate to B"));
    steps.push(expect_step_failure(
        "B delegates back to A and must fail",
        tx_call(
            "B delegates back to A and must fail",
            ALT_PWD,
            vec![("G", gov)],
            &format!("G.delegate({MAIN_ADDR})"),
            GAS,
        ),
    ));
    steps.extend(sandbox_eq(
        gov,
        "get_power",
        &format!("{MAIN_ADDR}:address"),
        "1",
    ));
    steps.extend(sandbox_eq(
        gov,
        "get_power",
        &format!("{ALT_ADDR}:address"),
        "1",
    ));
    steps.extend(sandbox_eq(gov, "get_proposal_count", "", "0"));
    steps.extend(sandbox_eq(gov, "get_last_executed_version", "", "0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.DELEGATE.1",
            "Governance delegation cycle is rejected",
            "A delegates to B, then B delegating back to A must be rejected instead of recursing or double-counting delegated power",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(gov, &governance_contract(gov))],
        steps,
    }));
}

fn register_gov_upgrade_malicious(registry: &mut TestRegistry) {
    let protocol_v1 = "V4GovUpgradeProtocolV1";
    let protocol_v2 = "V4GovUpgradeProtocolV2";
    let gov = "V4GovUpgradeGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol_v1));
    steps.extend(deploy_steps(gov));
    steps.extend(init_protocol_steps(protocol_v1));
    steps.extend(governance_approval_steps(protocol_v1, gov));
    steps.push(update_contract_step(protocol_v1, protocol_v2));
    steps.extend(mint_success("governance-approved malicious V2 update"));
    steps.extend(sandbox_eq(protocol_v1, "version", "", "2"));
    steps.push(expect_step_failure(
        "Unauthorized malicious drain must fail",
        tx_call(
            "Unauthorized malicious drain must fail",
            ALT_PWD,
            vec![("P", protocol_v1)],
            &format!("P.drain({ALT_ADDR})"),
            GAS,
        ),
    ));
    steps.extend(sandbox_eq(protocol_v1, "version", "", "2"));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve_v2", "", "0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.UPGRADE.1",
            "Governance-upgraded malicious V2 keeps permission guard",
            "After the legal governance/timelock path updates to a malicious V2, unauthorized drain remains blocked",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol_v1, &self::protocol_v1(protocol_v1)),
            make_contract_source(protocol_v2, &self::protocol_v2_malicious(protocol_v2)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_gov_sameblock_exact(registry: &mut TestRegistry) {
    let protocol = "V4GovSameBlockExactProtocolV1";
    let gov = "V4GovSameBlockExactGov";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol));
    steps.extend(deploy_steps(gov));
    steps.extend(seed_governance_steps(gov));
    steps.extend(same_block_bypass_steps(protocol, gov));
    steps.extend(sandbox_eq(gov, "get_proposal_count", "", "0"));
    steps.extend(sandbox_eq(gov, "get_last_executed_version", "", "0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.GOV.SAMEBLOCK.1",
            "Same-block propose vote execute is rejected",
            "A single transaction attempting propose, vote, and execute cannot bypass the vote-delay and timelock checks",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol, &protocol_v1(protocol)),
            make_contract_source(gov, &governance_contract(gov)),
        ],
        steps,
    }));
}

fn register_update_storage_migration(registry: &mut TestRegistry) {
    let protocol_v1 = "V4UpdStorageProtocolV1";
    let protocol_v2 = "V4UpdStorageProtocolV2";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol_v1));
    steps.extend(init_protocol_steps(protocol_v1));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve", "", "1000"));
    steps.push(update_contract_step(protocol_v1, protocol_v2));
    steps.extend(mint_success("storage migration V2 update"));
    steps.extend(migrate_v2_steps(
        protocol_v1,
        "Run storage schema migration",
    ));
    steps.extend(sandbox_eq(protocol_v1, "get_schema_version", "", "2"));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve", "", "1000"));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve_v2", "", "1000"));
    steps.extend(sandbox_eq(protocol_v1, "get_total_shares_v2", "", "100"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.UPD.STORAGE.1",
            "Contract update preserves and migrates storage",
            "V1 storage remains readable after ContractUpdate, and V2 migration copies reserve/share state into the new schema",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol_v1, &self::protocol_v1(protocol_v1)),
            make_contract_source(protocol_v2, &self::protocol_v2(protocol_v2)),
        ],
        steps,
    }));
}

fn register_update_selector_change(registry: &mut TestRegistry) {
    let protocol_v1 = "V4UpdSelectorProtocolV1";
    let protocol_v2 = "V4UpdSelectorProtocolV2";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol_v1));
    steps.extend(sandbox_eq(protocol_v1, "version", "", "1"));
    steps.extend(sandbox_eq(protocol_v1, "stable_selector", "", "11"));
    steps.extend(sandbox_eq(protocol_v1, "legacy_entry", "", "99"));
    steps.push(update_contract_step(protocol_v1, protocol_v2));
    steps.extend(mint_success("selector change update"));
    steps.extend(sandbox_eq(protocol_v1, "version", "", "2"));
    steps.extend(sandbox_eq(protocol_v1, "stable_selector", "", "22"));
    steps.extend(sandbox_eq(protocol_v1, "legacy_entry", "", "99"));
    steps.extend(sandbox_eq(protocol_v1, "renamed_entry", "41:u64", "42"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.UPD.SELECTOR.1",
            "Contract update selector changes are explicit",
            "After V2 changes a stable selector and adds a renamed entry, current ContractUpdate semantics keep the V1 legacy selector callable instead of silently dispatching it to the wrong code",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol_v1, &selector_protocol_v1(protocol_v1)),
            make_contract_source(protocol_v2, &selector_protocol_v2(protocol_v2)),
        ],
        steps,
    }));
}

fn register_update_callback_exact(registry: &mut TestRegistry) {
    let protocol_v1 = "V4UpdCallbackProtocolV1";
    let protocol_v2 = "V4UpdCallbackProtocolV2";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol_v1));
    steps.extend(init_protocol_steps(protocol_v1));
    steps.push(tx_call(
        "Trigger V1 PayableHAC before update",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "var pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(10 as u64))",
        GAS,
    ));
    steps.extend(mint_success("V1 callback before update"));
    steps.extend(sandbox_eq(protocol_v1, "read_cb_marker", "", "cb_v1"));
    steps.push(update_contract_step(protocol_v1, protocol_v2));
    steps.extend(mint_success("callback V2 update"));
    steps.push(tx_call(
        "Trigger V2 PayableHAC after update",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "var pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(5 as u64))",
        GAS,
    ));
    steps.extend(mint_success("V2 callback after update"));
    steps.extend(sandbox_eq(protocol_v1, "version", "", "2"));
    steps.extend(sandbox_eq(protocol_v1, "read_cb_marker", "", "cb_v2"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.UPD.CALLBACK.1",
            "Updated contract callback uses new implementation",
            "PayableHAC writes a V1 marker before update and a V2 marker after update, making callback version selection explicit",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol_v1, &self::protocol_v1(protocol_v1)),
            make_contract_source(protocol_v2, &self::protocol_v2(protocol_v2)),
        ],
        steps,
    }));
}

fn register_update_sameblock_call(registry: &mut TestRegistry) {
    let protocol_v1 = "V4UpdSameBlockProtocolV1";
    let protocol_v2 = "V4UpdSameBlockProtocolV2";
    let mut steps = Vec::new();
    steps.extend(deploy_steps(protocol_v1));
    steps.extend(init_protocol_steps(protocol_v1));
    steps.push(update_contract_step(protocol_v1, protocol_v2));
    steps.push(tx_call(
        "Run same-block V2 migration stage 1",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "P.migrate_v2()",
        GAS,
    ));
    steps.push(tx_call(
        "Run same-block V2 migration stage 2",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "P.migrate_v2()",
        GAS,
    ));
    steps.push(tx_call(
        "Run same-block V2 migration stage 3",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "P.migrate_v2()",
        GAS,
    ));
    steps.push(tx_call(
        "Call V2 function in the same block as update",
        MAIN_PWD,
        vec![("P", protocol_v1)],
        "P.deposit_v2(50)",
        GAS_HIGH,
    ));
    steps.push(TestStep::MintBlock {
        description: "Mint update and same-block V2 call".to_string(),
    });
    steps.push(TestStep::MintBlockDrain {
        description: "Drain update and same-block V2 call".to_string(),
    });
    steps.extend(sandbox_eq(protocol_v1, "version", "", "2"));
    steps.extend(sandbox_eq(protocol_v1, "get_reserve_v2", "", "1050"));
    steps.extend(sandbox_eq(protocol_v1, "get_total_shares_v2", "", "105"));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.UPD.SAMEBLOCK.1",
            "Update and call same block obey ordering",
            "A V2 call submitted after ContractUpdate in the same block observes the upgraded code and migrated state",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![
            make_contract_source(protocol_v1, &self::protocol_v1(protocol_v1)),
            make_contract_source(protocol_v2, &self::protocol_v2(protocol_v2)),
        ],
        steps,
    }));
}

#[cfg(test)]
mod compile_tests {
    use super::*;

    fn assert_compile(name: &str, code: String) {
        let result = crate::testing::compile_fitsh_contract(&code);
        assert!(
            result.is_ok(),
            "{} should compile: {:?}",
            name,
            result.err()
        );
    }

    #[test]
    fn v4_governance_upgrade_contract_sources_compile() {
        assert_compile(FLOW_PROTOCOL_V1, protocol_v1(FLOW_PROTOCOL_V1));
        assert_compile(FLOW_PROTOCOL_V2, protocol_v2(FLOW_PROTOCOL_V2));
        assert_compile(MAL_PROTOCOL_V2, protocol_v2_malicious(MAL_PROTOCOL_V2));
        assert_compile(BAD_PROTOCOL_V2, protocol_v2_bad_migration(BAD_PROTOCOL_V2));
        assert_compile(FLOW_GOV, governance_contract(FLOW_GOV));
        assert_compile(
            "V4UpdSelectorProtocolV1",
            selector_protocol_v1("V4UpdSelectorProtocolV1"),
        );
        assert_compile(
            "V4UpdSelectorProtocolV2",
            selector_protocol_v2("V4UpdSelectorProtocolV2"),
        );
    }
}
