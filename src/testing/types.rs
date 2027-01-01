//! The harness data model: test metadata (category / expected outcome /
//! priority / tags), `ContractSource` (fitsh code plus the deploy plan —
//! nonce, construct argv, protocol cost, rv64im bindings, link addresses),
//! the `TestStep` step DSL, the `Assertion` enum, results
//! (`TestResult` / `StepResult` / `ActualOutcome` / `TestStatistics`) and
//! the per-test mutable `TestContext`.
//!
//! Also hosts the compile-only snippet entries (`compile_fitsh_contract` /
//! `compile_fitsh_snippet`): they normalize the two historical pragma
//! spellings, strip inline `library` / `inherit` addresses and compile
//! against the simulation placeholders. That path serves snapshot snippets
//! only — deployment must go through the runner's `split_link_addresses`
//! with real address overrides instead.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TestCategory {
    Opcode,

    CallLogic,

    Permission,

    Contract,

    Transfer,

    EdgeCase,

    Resource,

    Language,
}

impl TestCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            TestCategory::Opcode => "Opcode",
            TestCategory::CallLogic => "Call Logic",
            TestCategory::Permission => "Permission",
            TestCategory::Contract => "Contract Lifecycle",
            TestCategory::Transfer => "Transfer",
            TestCategory::EdgeCase => "Edge Case",
            TestCategory::Resource => "Resource Limit",
            TestCategory::Language => "Language Feature",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExpectedOutcome {
    Success,

    Failure,
}

impl ExpectedOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExpectedOutcome::Success => "Success",
            ExpectedOutcome::Failure => "Failure",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TestPriority {
    P0 = 0,

    P1 = 1,

    P2 = 2,

    P3 = 3,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TestTags {
    pub security: bool,

    pub gas: bool,

    pub edge: bool,
}

impl TestTags {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn security(mut self) -> Self {
        self.security = true;
        self
    }

    pub fn gas(mut self) -> Self {
        self.gas = true;
        self
    }

    pub fn edge(mut self) -> Self {
        self.edge = true;
        self
    }

    #[cfg(test)]
    pub fn to_vec(&self) -> Vec<&'static str> {
        let mut tags = Vec::new();
        if self.security {
            tags.push("security");
        }
        if self.gas {
            tags.push("gas");
        }
        if self.edge {
            tags.push("edge");
        }
        tags
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestMetadata {
    pub id: String,

    pub name: String,

    pub description: String,

    pub category: TestCategory,

    pub expected: ExpectedOutcome,

    pub priority: TestPriority,

    pub tags: TestTags,
}

impl TestMetadata {
    pub fn new(
        id: &str,
        name: &str,
        description: &str,
        category: TestCategory,
        expected: ExpectedOutcome,
        priority: TestPriority,
    ) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            category,
            expected,
            priority,
            tags: TestTags::new(),
        }
    }

    pub fn with_tags(mut self, tags: TestTags) -> Self {
        self.tags = tags;
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContractSource {
    pub name: String,

    pub fitsh_code: String,

    pub nonce: u32,

    pub construct_argv: Vec<u8>,

    pub protocol_cost: String,

    #[serde(default)]
    pub rv64im_bindings: Vec<(String, Vec<u8>)>,

    /// Link addresses for the source's `library [..]` / `inherit [..]`
    /// members, as `(name, readable address)`. The language forbids
    /// addresses in fitsh source, so the deploy path strips them from the
    /// text and hands them to the compiler as overrides.
    #[serde(default)]
    pub link_addrs: Vec<(String, String)>,
}

impl ContractSource {
    pub fn new(name: &str, fitsh_code: &str) -> Self {
        Self {
            name: name.to_string(),
            fitsh_code: fitsh_code.to_string(),

            nonce: 0,
            construct_argv: Vec::new(),
            protocol_cost: "1:248".to_string(),
            rv64im_bindings: Vec::new(),
            link_addrs: Vec::new(),
        }
    }

    pub fn with_rv64im_kernel(mut self, name: &str, hcf1: Vec<u8>) -> Self {
        self.rv64im_bindings.push((name.to_string(), hcf1));
        self
    }

    pub fn with_nonce(mut self, nonce: u32) -> Self {
        self.nonce = nonce;
        self
    }

    pub fn with_construct_argv(mut self, argv: Vec<u8>) -> Self {
        self.construct_argv = argv;
        self
    }
}

//
//
#[cfg(test)]
pub fn normalize_fitsh_contract_source(fitsh_code: &str) -> String {
    // Two pragma spellings exist in the snapshot corpus: the current
    // `pragma fitsh 1.0.0` and the retired `use pragma 0.1.0` (the former
    // step-DSL header). Both normalize to the current one.
    let trimmed = fitsh_code.trim_start();
    if let Some(rest) = trimmed.strip_prefix("use pragma 0.1.0") {
        format!("pragma fitsh 1.0.0{}", rest)
    } else if let Some(rest) = trimmed.strip_prefix("pragma fitsh 1.0.0") {
        format!("pragma fitsh 1.0.0{}", rest)
    } else {
        fitsh_code.to_string()
    }
}

#[cfg(test)]
pub fn compile_fitsh_contract(
    fitsh_code: &str,
) -> sys::Ret<vm::fitshc::compiler::FitshCompileOutput> {
    // Compile-only entry: snapshot snippets still spell library / inherit
    // addresses inline (`Name: <addr>` / `Name: {{Name}}`); the language
    // forbids addresses in source, so the address half is dropped and the
    // compile runs through the simulation path (deterministic placeholders).
    // Deployment paths must use real `addr_overrides` instead — the runner's
    // `split_link_addresses` does exactly that.
    let fitsh_code = &strip_lib_addresses(fitsh_code);
    let normalized = normalize_fitsh_contract_source(fitsh_code);
    // These are test *snippets*, not deployable units: `library [<name>]` /
    // `inherit [<name>]` without an address is the documented simulation path
    // (deterministic placeholder addresses, the same convention the fitshc
    // test runtime uses). Addresses in source are rejected by the language,
    // so a snippet-level compile has to come through this entry.
    vm::fitshc::compiler::compile_with_rv64im_and_tests_at(
        None,
        &normalized,
        &[],
        &[],
        &[],
        &[],
        &mainnet::params::address_policy(),
    )
    .map(|(out, _tests, _warnings)| out)
}

/// Strip the address half of `library [..]` / `inherit [..]` list entries
/// (`Name: <addr>` / `Name: {{Name}}`) so a snapshot snippet can be compiled
/// under the current language (addresses do not belong in fitsh source).
#[cfg(test)]
fn strip_lib_addresses(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.split('\n') {
        let trimmed = line.trim();
        if let Some((name, rest)) = trimmed.split_once(':') {
            let name = name.trim();
            let rest = rest.trim();
            let bare_name =
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            let (rest, comma) = match rest.strip_suffix(',') {
                Some(r) => (r.trim_end(), ","),
                None => (rest, ""),
            };
            let addressish = (rest.starts_with("{{") && rest.ends_with("}}"))
                || (rest.len() >= 20 && rest.chars().all(|c| c.is_ascii_alphanumeric()));
            if bare_name && addressish {
                let indent = &line[..line.len() - line.trim_start().len()];
                out.push_str(indent);
                out.push_str(name);
                out.push_str(comma);
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Compile-only entry for snapshot snippets that still spell library /
/// inherit addresses inline. The address half is dropped (the language
/// rejects addresses in source) and the compile runs through the documented
/// simulation path, which assigns deterministic placeholder addresses.
/// Deployment paths must not use this: they need the real addresses.
#[cfg(test)]
pub fn compile_fitsh_snippet(source: &str) -> sys::Ret<vm::fitshc::compiler::FitshCompileOutput> {
    compile_fitsh_contract(source)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ComplexNestedScenario {
    AstIfSingleIfSuccess,

    AstIfSingleElseOnCondFail,

    AstIfNestedInnerElse,

    AstSelectMin0AllFail,

    AstSelectOneSuccess,

    AstSelectMultiSuccess,

    AstSelectAllSuccess,

    AstIfSelectMixedSnapshotRecover,

    AstMainAbstP2shBaseline,

    AstMainAbstP2shRollbackHeavy,

    AstMainAbstP2shSuccess,

    AstNestedExtActionFail,

    AstCallcodeExtActionFail,

    AstReentryExtActionFail,

    P2shSingleSimpleUnlockSuccess,

    P2shSingleComplexUnlockSuccess,

    P2shMultiLeafCanonicalUnlockSuccess,

    P2shWrongWitnessFail,
    P2shEmptyWitnessFail,
    P2shMixedWitnessFail,
    P2shStatusTrue,
    P2shStatusOne,

    P2shAbstCallbackSuccess,

    P2shToolEdgeChecksSuccess,

    P2shOddLeafTreeMultiUnlockSuccess,

    P2shEvenLeafTreeMultiUnlockSuccess,

    P2shMixedAdrlibsCodeconfUnlockSuccess,

    P2shUsecodeStorageContext,

    AstSelectMaxZeroSkipsAll,

    AstIfCondNopTakesIfBranch,

    AstSelectMinNStopsAtMax,

    AstSelectOrderMultiSuccess,

    AstIfDeepChainDepth4AllSuccess,

    AstIfDeepInnerFailIsolatedBySelect,

    AstSelectStateWriteRollback,

    AstIntentDeferRollback,

    AstIfHacTransferBranch,

    AstSelectOneFailThreeSuccess,

    AstMixedDeepGasProfile,

    AstP2shFailGuardedBySelect,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TestStep {
    ExpectStepFailure {
        description: String,

        error_contains: Option<String>,

        step: Box<TestStep>,
    },

    DeployContract {
        contract_name: String,

        description: String,

        gas_max: Option<u8>,
    },

    DeployContractWithAsset {
        contract_name: String,
        description: String,
        serial: u64,
        supply: u64,
        decimal: u8,
        ticket: String,
        name: String,
        asset_protocol_cost: String,
        fee: String,
        gas_max: u8,
    },

    SubmitTransaction {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        actions: Vec<ActionData>,
    },

    SubmitTransactionMultiSig {
        description: String,

        password: String,

        extra_signers: Vec<String>,

        fee: String,

        gas_max: u8,

        actions: Vec<ActionData>,
    },

    SubmitTransactionMode {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        only_insert_txpool: bool,

        actions: Vec<ActionData>,
    },

    BuildTransaction {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        actions: Vec<ActionData>,
    },

    BuildTransactionRawGas {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        actions: Vec<ActionData>,
    },

    SubmitLastRawTransaction {
        description: String,

        only_insert_txpool: bool,
    },

    MutateLastRawTransaction {
        description: String,

        mutation: RawTxMutation,
    },

    CallContract {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        bytecode: Vec<u8>,
    },

    CallContractFitsh {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        lib_bindings: Vec<(String, String)>,

        fit_body: String,
    },

    CallContractFitshMultiSig {
        description: String,

        password: String,

        extra_signers: Vec<String>,

        fee: String,

        gas_max: u8,

        lib_bindings: Vec<(String, String)>,

        fit_body: String,
    },

    CallContractFitshTxActions {
        description: String,

        password: String,

        extra_signers: Vec<String>,

        fee: String,

        gas_max: u8,

        lib_bindings: Vec<(String, String)>,

        fit_body: String,

        actions: Vec<ActionData>,
    },

    SimulateContractFitsh {
        description: String,

        password: String,

        fee: String,

        gas_max: u8,

        lib_bindings: Vec<(String, String)>,

        fit_body: String,
    },

    MintBlock {
        description: String,
    },

    MintBlockDrain {
        description: String,
    },

    EnsureMinHeight {
        description: String,

        min_height: u64,

        password: String,

        fee: String,

        to: String,
    },

    EnsureHeightAdvance {
        description: String,

        blocks: u64,

        password: String,

        fee: String,

        to: String,
    },

    SandboxQuery {
        description: String,

        bytecode: Vec<u8>,
    },

    SandboxCall {
        description: String,

        contract_key: String,

        function: String,

        params: String,
    },

    SandboxCallHighGas {
        description: String,

        contract_key: String,

        function: String,

        params: String,

        gas_max: Option<u8>,
    },

    QueryContractLogs {
        description: String,

        height: Option<u64>,

        height_delta: Option<i64>,

        index: usize,

        address: Option<String>,

        topic0: Option<String>,

        topic1: Option<String>,

        topic2: Option<String>,

        topic3: Option<String>,
    },

    DeleteContractLogs {
        description: String,

        height: Option<u64>,

        height_delta: Option<i64>,
    },

    SnapshotBalances {
        description: String,

        snapshot: String,

        balances: Vec<BalanceTarget>,
    },

    VerifyBalancesUnchanged {
        description: String,

        snapshot: String,
    },

    Verify {
        description: String,

        assertion: Assertion,
    },

    Wait {
        ms: u64,
    },

    TransferHACD {
        description: String,

        password: String,

        fee: String,

        contract_address: String,

        diamond_name: String,

        amount: u32,
    },

    RunComplexNestedScenario {
        description: String,

        contract_key: String,

        scenario: ComplexNestedScenario,

        fee: String,

        gas_max: u8,
    },

    StoreLastVmGas {
        description: String,

        variable: String,
    },

    UpdateContract {
        description: String,

        contract_key: String,

        new_contract_name: String,

        gas_max: Option<u8>,
    },

    UpdateContractWithSigner {
        description: String,

        password: String,

        contract_key: String,

        new_contract_name: String,

        gas_max: Option<u8>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BalanceTarget {
    pub address: String,

    pub asset: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionData {
    pub kind: u16,

    pub name: String,

    pub params: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RawTxMutation {
    FlipSignatureByte,

    SetFutureTimestamp { offset_secs: u64 },

    SetGasMax { gas_max: u8 },
}

impl ActionData {
    pub fn new(kind: u16, name: &str, params: serde_json::Value) -> Self {
        Self {
            kind,
            name: name.to_string(),
            params,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Assertion {
    ReturnEquals {
        expected: String,
    },

    ReturnContains {
        substring: String,
    },

    BalanceEquals {
        address: String,
        asset: String,
        expected: String,
    },

    GasUsedGreaterThanVar {
        variable: String,
    },

    GasUsedAtLeast {
        min: u64,
    },

    StorageEquals {
        contract: String,
        key: String,
        expected: String,
    },

    TxSuccess,

    TxFailure {
        error_contains: Option<String>,
    },

    RecentTxsMined {
        count: usize,

        same_block: bool,
    },

    RecentTxsInBlockOrder {
        count: usize,

        block_height: Option<u64>,
    },

    SubmittedTxsInBlockOrder {
        offsets_from_end: Vec<usize>,

        block_height: Option<u64>,
    },

    SubmittedTxMined {
        offset_from_end: usize,
    },

    SubmittedTxNotMined {
        offset_from_end: usize,
    },

    Custom {
        code: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestResult {
    pub metadata: TestMetadata,

    pub success: bool,

    pub actual_outcome: ActualOutcome,

    pub block_heights: Vec<u64>,

    pub tx_ids: Vec<String>,

    pub contract_addresses: HashMap<String, String>,

    pub error_message: Option<String>,

    pub execution_time_ms: u64,

    pub steps: Vec<StepResult>,
}

impl TestResult {
    pub fn new(metadata: TestMetadata) -> Self {
        Self {
            metadata,
            success: false,
            actual_outcome: ActualOutcome::Pending,
            block_heights: Vec::new(),
            tx_ids: Vec::new(),
            contract_addresses: HashMap::new(),
            error_message: None,
            execution_time_ms: 0,
            steps: Vec::new(),
        }
    }

    pub fn status_class(&self) -> &'static str {
        if self.success {
            "test-passed"
        } else {
            "test-failed"
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ActualOutcome {
    Pending,

    Success {
        return_value: Option<String>,
    },

    Failure {
        error_code: Option<u32>,
        error_message: String,
    },
}

impl ActualOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActualOutcome::Pending => "Pending",
            ActualOutcome::Success { .. } => "Success",
            ActualOutcome::Failure { .. } => "Failure",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepResult {
    pub step_index: usize,

    pub step_type: String,

    pub description: String,

    pub success: bool,

    pub output: String,

    pub block_height: Option<u64>,

    pub tx_json: Option<String>,

    pub vm_gas_used: Option<u64>,

    pub vm_gas_compute: Option<u64>,

    pub vm_gas_resource: Option<u64>,

    pub vm_gas_storage: Option<u64>,

    pub contract_hex: Option<String>,

    pub contract_size: Option<u64>,

    pub fitsh_code: Option<String>,

    pub execution_time_ms: u64,
}

impl StepResult {
    pub fn new(step_index: usize, step_type: &str, description: &str) -> Self {
        Self {
            step_index,
            step_type: step_type.to_string(),
            description: description.to_string(),
            success: false,
            output: String::new(),
            block_height: None,
            tx_json: None,
            vm_gas_used: None,
            vm_gas_compute: None,
            vm_gas_resource: None,
            vm_gas_storage: None,
            contract_hex: None,
            contract_size: None,
            fitsh_code: None,
            execution_time_ms: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TestStatistics {
    pub total: usize,

    pub passed: usize,

    pub failed: usize,

    pub by_category: HashMap<String, (usize, usize)>,

    pub by_expected: HashMap<String, (usize, usize)>,

    pub total_time_ms: u64,
}

impl TestStatistics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_result(&mut self, result: &TestResult) {
        self.total += 1;
        if result.success {
            self.passed += 1;
        } else {
            self.failed += 1;
        }
        self.total_time_ms += result.execution_time_ms;

        let cat_key = result.metadata.category.as_str().to_string();
        let cat_entry = self.by_category.entry(cat_key).or_insert((0, 0));
        if result.success {
            cat_entry.0 += 1;
        } else {
            cat_entry.1 += 1;
        }

        let exp_key = result.metadata.expected.as_str().to_string();
        let exp_entry = self.by_expected.entry(exp_key).or_insert((0, 0));
        if result.success {
            exp_entry.0 += 1;
        } else {
            exp_entry.1 += 1;
        }
    }

    pub fn pass_rate(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.passed as f64 / self.total as f64) * 100.0
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TestContext {
    pub contracts: HashMap<String, String>,

    // Bookkeeping only (written by deploy steps); the former
    // "already-deployed failure escape" reader in execute.rs was removed
    // with the P3b strict-mode tightening.
    #[allow(dead_code)]
    pub deployed_contracts: HashSet<String>,

    pub variables: HashMap<String, String>,

    pub balance_snapshots: HashMap<String, HashMap<String, String>>,

    pub current_block: u64,

    pub last_return: Option<String>,

    pub last_vm_gas_used: Option<u64>,

    pub last_error: Option<String>,

    pub last_tx_hex: Option<String>,

    pub last_tx_id: Option<String>,

    pub submitted_tx_ids: Vec<String>,

    /// Canonical tip before a competing-spend case submitted any transactions.
    pub exclusion_start: Option<u64>,

    pub contract_revisions: HashMap<String, u16>,
}

impl TestContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_contract(&mut self, name: &str, address: &str) {
        self.contracts.insert(name.to_string(), address.to_string());
    }

    pub fn mark_contract_deployed(&mut self, name: &str) {
        self.deployed_contracts.insert(name.to_string());
    }

    pub fn get_contract(&self, name: &str) -> Option<&String> {
        self.contracts.get(name)
    }

    pub fn set_variable(&mut self, name: &str, value: &str) {
        self.variables.insert(name.to_string(), value.to_string());
    }

    pub fn get_variable(&self, name: &str) -> Option<&String> {
        self.variables.get(name)
    }
}
