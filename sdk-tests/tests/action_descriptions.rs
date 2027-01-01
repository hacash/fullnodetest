//! SDK-profile descriptions are checked against the frozen action fixture.
//! The next protocol exposes the wallet SDK action set directly; the former
//! fullnode-only catalog host is not part of the `hacash-sdk` facade.

use base::action::ActionConf;
use field::Encode;
use hacash_sdk::{DescribeOptions, describe_single};
use sdk::{SdkAction, action_from_json};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct FrozenFile {
    catalog_total: usize,
    sdk_profile_total: usize,
    call_only_total: usize,
    cases: Vec<FrozenCase>,
}

#[derive(Deserialize)]
struct FrozenCase {
    fixture_id: String,
    kind: u16,
    name: String,
    sdk_profile: bool,
    json: String,
    raw: String,
    sdk_description: Option<String>,
}

fn read_frozen() -> FrozenFile {
    serde_json::from_str(include_str!(
        "../../../sdk/tests/fixtures/action-descriptions.json"
    ))
    .expect("parse frozen action descriptions")
}

fn wallet_action(json: &str) -> SdkAction {
    let mut value: Value = serde_json::from_str(json).unwrap();
    // The frozen historical fixture uses the old mint payload wrapper.
    if let Some(mint) = value.as_object_mut().and_then(|object| object.remove("d")) {
        value
            .as_object_mut()
            .unwrap()
            .insert("mint".to_owned(), mint);
    }
    action_from_json(
        &serde_json::to_string(&value).unwrap(),
        hacash_params::address_policy().context(),
    )
    .unwrap()
}

#[test]
fn sdk_profile_description_and_wire_vectors_match_frozen_fixture() {
    let frozen = read_frozen();
    assert_eq!(frozen.catalog_total, 61);
    assert_eq!(frozen.sdk_profile_total, 36);
    assert_eq!(frozen.call_only_total, 25);
    assert!(frozen.cases.len() >= frozen.catalog_total);
    assert_eq!(sdk::action_bindings().len(), frozen.sdk_profile_total);

    let mut kinds = std::collections::HashSet::new();
    for case in &frozen.cases {
        if !case.sdk_profile {
            assert!(
                describe_single(
                    &hacash_sdk::CodecProfile::mainnet(),
                    &case.raw,
                    &DescribeOptions::default()
                )
                .is_err(),
                "CALL_ONLY {} kind {} unexpectedly entered the SDK profile",
                case.fixture_id,
                case.kind
            );
            continue;
        }

        let action = wallet_action(&case.json);
        assert_eq!(action.kind(), case.kind, "{}", case.fixture_id);
        assert_eq!(
            hex::encode(action.encode()),
            case.raw,
            "{}",
            case.fixture_id
        );
        kinds.insert(case.kind);

        let description = describe_single(
            &hacash_sdk::CodecProfile::mainnet(),
            &case.raw,
            &DescribeOptions::default(),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", case.fixture_id));
        assert_eq!(
            description.name.as_deref(),
            Some(case.name.as_str()),
            "{}",
            case.fixture_id
        );
        assert_eq!(
            description.description, case.sdk_description,
            "{}",
            case.fixture_id
        );

        let id = &case.fixture_id;
        let compact = describe_single(
            &hacash_sdk::CodecProfile::mainnet(),
            &case.raw,
            &DescribeOptions {
                with_description: true,
                with_json: false,
                with_code: false,
            },
        )
        .unwrap();
        assert_eq!(compact.description, description.description, "{id}");
        assert!(
            !description
                .description
                .as_ref()
                .unwrap()
                .contains(['\r', '\n']),
            "{id}"
        );
        assert_eq!(compact.references, description.references, "{id}");
        assert!(compact.deployed_address.is_none(), "{id}");
        assert_eq!(description.raw, case.raw, "{id}");
        let displayed = description.json.as_deref().unwrap();
        serde_json::from_str::<Value>(displayed).unwrap_or_else(|e| panic!("{id}: {e}"));
        // The facade also accepts the historical mint wrapper without normalization.
        for json in [displayed, &case.json] {
            let parsed = hacash_sdk::action_from_json(&hacash_sdk::CodecProfile::mainnet(), json)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(
                hex::encode(parsed.encode()),
                case.raw.trim_start_matches("0x"),
                "{id}"
            );
        }
    }
    assert_eq!(kinds.len(), frozen.sdk_profile_total);
}

#[test]
fn critical_action_fields_change_sdk_descriptions() {
    let describe = |json: &str| {
        let action = wallet_action(json);
        describe_single(
            &hacash_sdk::CodecProfile::mainnet(),
            &hex::encode(action.encode()),
            &DescribeOptions::default(),
        )
        .unwrap()
        .description
        .unwrap()
    };
    let library = "dLVr1xSixCKt2a6KC6tbjNS6yMSCF68tA";
    let update = |idx: u8| {
        format!(
            r#"{{"kind":41,"protocol_cost":"0:0","address":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","marks":"0x0000","edit":{{"new_revision":4,"inherit_add":[],"inherit_replace_at":[],"library_add":[],"library_replace_at":[{{"idx":{idx},"addr":"{library}"}}],"abstcalls":[],"userfuncs":[],"calcfuncs":[]}}}}"#
        )
    };
    assert_ne!(describe(&update(0)), describe(&update(1)));

    let linked = format!(
        r#"{{"kind":46,"argvkey":"0xaabb","adrlibs":["{library}"],"codeconf":0,"lockbox":"0x25ef","merkels":[],"marks":"0x0000"}}"#
    );
    let unlinked = r#"{"kind":46,"argvkey":"0xaabb","adrlibs":[],"codeconf":0,"lockbox":"0x25ef","merkels":[],"marks":"0x0000"}"#;
    assert_ne!(describe(&linked), describe(unlinked));

    let inscription = |kind| {
        format!(
            r#"{{"kind":32,"diamonds":"WTYUIA","engraved_content":"0x68656c6c6f","engraved_type":{kind},"protocol_cost":"0:0"}}"#
        )
    };
    assert_ne!(describe(&inscription(2)), describe(&inscription(200)));
}
