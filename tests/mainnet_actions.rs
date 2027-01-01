//! Reuse SDK history unchanged, with both production action enums linked.
//! The node's generated scopes decide which actions a user can encode.
use std::collections::{BTreeMap, BTreeSet};

use base::action::{ActScope, ActionConf, ActionWire};
use base::types::TxSign;
use field::{Address, Amount, Decode, Encode};
use mainnet::MainnetAction;
use mainnet_tx::UserAction;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    catalog_total: usize,
    sdk_profile_total: usize,
    call_only_total: usize,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    fixture_id: String,
    kind: u16,
    raw: String,
    sdk_profile: bool,
}

#[test]
fn node_and_sdk_preserve_the_historical_action_bytes_and_scope() {
    let history: Fixtures = serde_json::from_str(include_str!(
        "../../sdk/tests/fixtures/action-descriptions.json"
    ))
    .unwrap();
    let mut catalog = BTreeMap::new();
    for binding in MainnetAction::BINDINGS {
        assert_eq!(
            catalog.insert(binding.kind, (binding.name, binding.scope)),
            None,
            "duplicate node kind {} ({})",
            binding.kind,
            binding.name
        );
    }
    let mut offline = BTreeMap::new();
    for binding in UserAction::BINDINGS {
        assert_eq!(
            offline.insert(binding.kind, (binding.name, binding.scope)),
            None,
            "duplicate offline kind {} ({})",
            binding.kind,
            binding.name
        );
    }
    let mut allowed = catalog.clone();
    allowed.retain(|_, (_, scope)| *scope != ActScope::CALL_ONLY);
    assert_eq!(offline, allowed, "SDK must expose exactly the user actions");
    assert_eq!(catalog.len(), history.catalog_total);
    assert_eq!(offline.len(), history.sdk_profile_total);
    assert_eq!(catalog.len() - offline.len(), history.call_only_total);

    let policy = mainnet::params::address_policy();
    let sdk_policy = mainnet_tx::mainnet_address_policy();
    let mut ids = BTreeSet::new();
    let mut covered = BTreeSet::new();
    let mut user_cases = 0;
    for case in &history.cases {
        let id = &case.fixture_id;
        assert!(ids.insert(id), "duplicate fixture {id}");
        let raw = hex::decode(&case.raw).unwrap_or_else(|e| panic!("{id}: {e}"));
        let (action, used) = MainnetAction::decode(&raw, policy.context())
            .unwrap_or_else(|e| panic!("node rejected {id}: {e}"));
        assert_eq!(used, raw.len(), "node trailing bytes for {id}");
        assert_eq!(action.encode(), raw, "node {id}");
        assert_eq!(action.kind(), case.kind, "node {id}");
        assert_eq!(
            catalog.get(&case.kind),
            Some(&(action.name(), action.scope())),
            "{id}"
        );
        covered.insert(case.kind);

        let decoded = UserAction::decode(&raw, sdk_policy.context());
        let user = action.scope() != ActScope::CALL_ONLY;
        assert_eq!(case.sdk_profile, user, "scope changed for {id}");
        if !user {
            assert!(decoded.is_err(), "SDK accepted CALL_ONLY {id}");
            continue;
        }
        user_cases += 1;
        let (sdk, used) = decoded.unwrap_or_else(|e| panic!("SDK rejected {id}: {e}"));
        assert_eq!(used, raw.len(), "SDK trailing bytes for {id}");
        assert_eq!(sdk.kind(), case.kind, "SDK {id}");
        assert_eq!(sdk.name(), action.name(), "{id}");
        assert_eq!(sdk.scope(), action.scope(), "{id}");
        assert_eq!(sdk.encode(), raw, "SDK {id}");
    }
    for (kind, (name, _)) in catalog {
        assert!(
            covered.contains(&kind),
            "missing fixture for {kind} ({name})"
        );
    }
    // Keep all historical cases even when several exercise a single kind.
    assert!(user_cases >= 49 && history.cases.len() - user_cases >= 25);
}

#[test]
fn node_decodes_and_verifies_signed_offline_user_transaction() {
    let signer = sys::Account::create_by("action-compatibility-test").unwrap();
    let receiver = sys::Account::create_by("receiver").unwrap();
    let sdk = mainnet_tx::txbuild::build_hac_transfer(
        &signer,
        Address::from(*receiver.address()),
        Amount::mei(1),
        Amount::zhu(100),
        1_755_223_764,
        mainnet_tx::mainnet_address_policy().context(),
    )
    .unwrap();
    let bytes = sdk.encode();
    let policy = mainnet::params::address_policy();
    let (node, used) = mainnet::Transaction::decode(&bytes, policy.context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(node.encode(), bytes);
    node.verify_signature(&policy).unwrap();
}
