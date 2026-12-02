//! `TestRunner`: the HTTP-facing test-harness facade.
//!
//! This file holds the `TestRunner` struct itself (api_base, HTTP client,
//! accumulated results, stop_on_failure) plus the run state that must stay
//! coherent across a whole campaign: the deploy-nonce counter, the tx
//! timestamp ledger (`tx_timestamps_issued`, see `runner/session.rs`), the
//! cached chain height and the one-shot chain-init flag. Behavior lives in
//! the `runner/` part modules (structure split IMPC-S1): each part adds its
//! own `impl TestRunner` block and pulls sibling items in with
//! `use super::*`, while the glob re-imports below keep every moved item
//! resolvable by plain name at the original call sites.
//!
//! Also hosted here: the `protocol` shim (test-friendly builders around
//! `AstSelect` / `AstIf` / transfer actions) and the submission result
//! structs (`DeployContractResult`, `UpdateContractResult`,
//! `SubmitTxResult`, `SandboxCallResult`) shared by the part modules.
//!
//! Invariants: every submitted tx encodes a unique timestamp (chain dedup
//! rejects an identical already-mined tx); empty test cases fail closed
//! (see the tests below); action kinds this harness does not implement
//! must error, never fall through to another builder.

#![allow(dead_code)]

use reqwest::blocking::Client as HttpClient;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ::protocol::action_std as paction;
use ::protocol::tx_std::StdTransaction;
use base::*;
use field::DiamondNameListMax200;
use field::*;
use mint_core::inscription as maction;
use sys::*;

use super::contracts::normalize_fitsh_source;
use super::diamonds;
use super::registry::*;
use super::types::*;
// Structure split (IMPC-S1): the former monolithic runner.rs body now lives
// in domain part-modules; each part holds its own `impl TestRunner` block
// (multiple inherent impl blocks per crate are legal). The glob re-imports
// below keep every moved free item resolvable by plain name at the original
// call sites; child parts mirror them with `use super::*;`.
mod actions;
mod assertions;
mod chain;
mod compile;
mod deploy;
mod execute;
mod gas;
mod query;
mod sandbox_parse;
mod scenarios;
mod session;
mod tex;
mod values;

// The globs look unused from runner.rs itself, but they are the resolution
// path for sibling items referenced by plain name inside the part modules.
#[allow(unused_imports)]
use actions::*;
#[allow(unused_imports)]
use assertions::*;
#[allow(unused_imports)]
use chain::*;
#[allow(unused_imports)]
use compile::*;
#[allow(unused_imports)]
use deploy::*;
#[allow(unused_imports)]
use execute::*;
#[allow(unused_imports)]
use gas::*;
pub use gas::{estimate_contract_protocol_cost_auto, estimate_contract_update_protocol_cost};
#[allow(unused_imports)]
use query::*;
#[allow(unused_imports)]
use sandbox_parse::*;
#[allow(unused_imports)]
use scenarios::*;
#[allow(unused_imports)]
use session::*;
#[allow(unused_imports)]
use tex::*;
#[allow(unused_imports)]
use values::*;

mod protocol {
    pub use ::protocol::action_std;

    pub mod action {
        use std::sync::Arc;

        use base::{Action, ActionRef};
        use field::{Address, Amount};

        fn refs(actions: Vec<Box<dyn Action>>) -> Vec<ActionRef> {
            actions.into_iter().map(Arc::from).collect()
        }

        pub struct AstSelect;

        impl AstSelect {
            pub fn create_by(
                min: u8,
                max: u8,
                actions: Vec<Box<dyn Action>>,
            ) -> ::protocol::action_std::AstSelect {
                ::protocol::action_std::AstSelect::create_by(min, max, refs(actions))
                    .expect("test AST action list")
            }

            pub fn create_list(actions: Vec<Box<dyn Action>>) -> ::protocol::action_std::AstSelect {
                let len = actions.len().min(u8::MAX as usize) as u8;
                Self::create_by(len, len, actions)
            }

            pub fn nop() -> ::protocol::action_std::AstSelect {
                Self::create_by(0, 0, vec![])
            }
        }

        pub struct AstIf;

        impl AstIf {
            pub fn create_by(
                cond: ::protocol::action_std::AstSelect,
                br_if: ::protocol::action_std::AstSelect,
                br_else: ::protocol::action_std::AstSelect,
            ) -> ::protocol::action_std::AstIf {
                ::protocol::action_std::AstIf::create_by(cond, br_if, br_else)
            }
        }

        pub struct HacToTrs;

        impl HacToTrs {
            pub fn create_by(to: Address, hacash: Amount) -> ::protocol::action_std::TransferHacTo {
                ::protocol::action_std::TransferHacTo::new(to, hacash)
            }
        }

        pub type HacFromToTrs = ::protocol::action_std::TransferHacFromTo;
        pub type DiaFromToTrs = ::protocol::action_std::TransferHacdFromTo;
    }
}

pub struct TestRunner {
    api_base: String,

    client: HttpClient,

    results: Vec<TestResult>,

    stop_on_failure: bool,

    nonce_counter: AtomicU32,

    chain_init_checked: AtomicBool,

    cached_height: AtomicU64,

    tx_addr_nonce: AtomicU64,

    // Issued tx timestamps. Every build takes `now`, or walks backwards
    // past already-issued values, so each submission encodes to a unique
    // hash (chain dedup rejects an identical already-mined tx). Past
    // timestamps are admission-legal; only future ones are rejected.
    tx_timestamps_issued: std::sync::Mutex<std::collections::HashSet<u64>>,
}

const MAIN_ACCOUNT_PASSWORD: &str = "123457";

const DEFAULT_GAS_MAX: u8 = 64;

struct DeployContractResult {
    contract_address: String,
    tx_json: String,
    tx_hex: String,
    tx_hash: String,
    contract_hex: String,
    contract_size: u64,
}

struct UpdateContractResult {
    tx_json: String,
    tx_hex: String,
    tx_hash: String,
    contract_hex: String,
    contract_size: u64,
}

struct SubmitTxResult {
    tx_json: String,
    tx_hex: String,
    tx_hash: String,
}

struct SandboxCallResult {
    output: String,
    gas_used: Option<VmGasStats>,
}

type VmGasStats = GasBuckets;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_success_test_fails_closed() {
        let runner = TestRunner::new("http://127.0.0.1:0/");
        let test = SimpleTestCase::new(TestMetadata::new(
            "HARNESS.EMPTY.1",
            "Empty test",
            "Empty success cases must not pass vacuously",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ));

        let result = runner.execute_test(&test);

        assert!(!result.success);
        assert_eq!(result.actual_outcome.as_str(), "Failure");
        assert!(
            result
                .error_message
                .as_deref()
                .unwrap_or_default()
                .contains("no executable steps")
        );
    }
}

impl TestRunner {
    pub fn results(&self) -> &[TestResult] {
        &self.results
    }

    pub fn statistics(&self) -> TestStatistics {
        let mut stats = TestStatistics::new();
        for result in &self.results {
            stats.add_result(result);
        }
        stats
    }
}

#[cfg(test)]
mod action_dialect_tests {
    use super::*;

    #[test]
    fn dialect_kinds_mirror_protocol_kinds() {
        assert_eq!(protocol::action_std::TexCellExecute::KIND, 22);
        assert_eq!(mint_core::inscription::HacdInscMove::KIND, 35);
        assert_eq!(mint_core::inscription::HacdInscPush::KIND, 32);
    }

    #[test]
    fn unimplemented_kind_does_not_reach_another_builder() {
        let runner = TestRunner::new("http://127.0.0.1:1");

        let implemented: [u16; 8] = [1, 10, 7, 5, 17, 32, 0x0401, 0x0402];
        for kind in implemented {
            let data = ActionData::new(kind, "Probe", serde_json::json!({}));
            let err = runner
                .build_action_from_data(&data, &Amount::from("1:248").unwrap())
                .err()
                .unwrap_or_else(|| panic!("kind {} unexpectedly built", kind));
            assert!(
                !err.contains("tex"),
                "kind {} was routed to the TEX builder: {}",
                kind,
                err
            );
        }

        let move_data = ActionData::new(
            35,
            "DiaInscMove",
            serde_json::json!({ "addr_password": "123457" }),
        );
        let err = runner
            .build_action_from_data(&move_data, &Amount::from("1:248").unwrap())
            .err()
            .expect("kind 35 is not implemented yet");
        assert!(
            err.contains("unsupported action"),
            "kind 35 should fall through, got: {}",
            err
        );
    }

    #[test]
    fn tex_builds_from_its_protocol_kind_without_the_name_hint() {
        let runner = TestRunner::new("http://127.0.0.1:1");
        let data = ActionData::new(
            22,
            "SomethingElse",
            serde_json::json!({
                "addr_password": "123457",
                "cells": [{ "cellid": 24, "height": 1 }],
            }),
        );
        assert!(
            runner
                .build_action_from_data(&data, &Amount::from("1:248").unwrap())
                .is_ok(),
            "TEX must build from kind 22 alone"
        );
    }
}
