//! Integration coverage for the next SDK crate's public wire, account and
//! transaction APIs. The former app SDK's inspect/build/attach façade is not
//! part of this crate; these tests exercise the real protocol types directly.

use base::action::ActionConf;
use base::types::{TxBuilder, TxProtocol, TxSign};
use field::{AddrOrList, Address, Amount, Decode, Encode, Sign};
use protocol::params::ProtocolParams;
use protocol::{facts, level};
use sdk::txbuild::build_and_sign;
use sdk::{
    Keypair, SIGN_DOMAIN_TX, SdkAction, SdkTransaction, TxSpec, action_binding, action_bindings,
    action_from_json, action_kind, action_name, build_transaction, decode_sdk_transaction,
    is_sdk_tx_type, sign_transaction,
};
use serde::Deserialize;
use serde_json::Value;

/// Retained signed type-2 transaction from the former SDK flow suite. It
/// anchors compatibility against the original bytes and signature.
const LEGACY_BODY: &str = "0200689e96d400e63c33a796b3032ce6b856f68fccf06608d9ed18f401010002000100e63c33a796b3032ce6b856f68fccf06608d9ed18f8010c000a00e63c33a796b3032ce6b856f68fccf06608d9ed180000000000b71b0000010231745adae24044ff09c3541537160abb8d5d720275bbaeed0b3d035b1e8b263c9b607f2bd9e1031536c13741facb78585755c116aa7d10628ebc2adbb4be96493bc1bb8ac6c3e78dee6717b9c4a27280b698efc91097d5900418a59c9d8e7ac30000";

#[derive(Deserialize)]
struct ActionVectorFile {
    catalog_total: usize,
    sdk_profile_total: usize,
    cases: Vec<ActionVector>,
}

#[derive(Deserialize)]
struct ActionVector {
    fixture_id: String,
    kind: u16,
    sdk_profile: bool,
    json: String,
    raw: String,
}

#[test]
fn retained_action_vectors_match_next_sdk_codecs() {
    let fixture: ActionVectorFile = serde_json::from_str(include_str!(
        "../../../sdk/tests/fixtures/action-descriptions.json"
    ))
    .unwrap();
    assert_eq!(fixture.catalog_total, 61);
    assert_eq!(fixture.sdk_profile_total, 36);
    assert!(fixture.cases.len() >= fixture.catalog_total);
    let mut tested = std::collections::HashSet::new();
    let mut failures = Vec::new();
    for vector in fixture.cases.iter().filter(|case| case.sdk_profile) {
        // The frozen fixture is historical input. Next action codecs call
        // the HACD mint payload "mint"; translate this old wrapper only here.
        let mut json: Value = serde_json::from_str(&vector.json).unwrap();
        if let Some(d) = json.as_object_mut().and_then(|object| object.remove("d")) {
            json.as_object_mut().unwrap().insert("mint".to_owned(), d);
        }
        let normalized = serde_json::to_string(&json).unwrap();
        let action = match action_from_json(&normalized, hacash_params::address_policy().context())
        {
            Ok(action) => action,
            Err(error) => {
                failures.push(format!("{}: {error}", vector.fixture_id));
                continue;
            }
        };
        assert_eq!(action_kind(&action), vector.kind, "{}", vector.fixture_id);
        assert_eq!(
            hex::encode(action.encode()),
            vector.raw,
            "wire vector drift: {}",
            vector.fixture_id
        );
        tested.insert(vector.kind);
    }
    assert!(
        failures.is_empty(),
        "incompatible retained vectors:\n{}",
        failures.join("\n")
    );
    assert_eq!(tested.len(), fixture.sdk_profile_total);
}

fn transfer_from_json(from: &sys::Account) -> SdkAction {
    action_from_json(
        &format!(
            r#"{{"kind":13,"from":"{}","hacash":"2:244"}}"#,
            Address::from(*from.address()).to_readable()
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap()
}

fn account(seed: u64) -> sys::Account {
    Keypair::generate(seed).account().clone()
}

#[test]
fn sdk_action_profile_is_closed_and_roundtrips_real_wire() {
    let bindings = action_bindings();
    assert_eq!(bindings.len(), 36);
    assert_eq!(action_binding(1).unwrap().name, "TransferHacTo");
    assert_eq!(action_binding(4).unwrap().name, "hacd_mint");
    assert!(action_binding(0x0701).is_none());

    let action = action_from_json(
        r#"{"kind":1,"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","hacash":"12:244"}"#,
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert_eq!(action_kind(&action), 1);
    assert_eq!(action_name(&action), "TransferHacTo");
    assert_eq!(action.binding().kind, 1);

    let bytes = action.encode();
    let (decoded, used) =
        SdkAction::decode(&bytes, hacash_params::address_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(decoded.encode(), bytes);
    assert!(
        SdkAction::decode(
            &[0x07, 0x01, 0x00],
            hacash_params::address_policy().context()
        )
        .is_err()
    );
}

#[test]
fn keypair_signing_uses_real_domain_separated_signature() {
    let key = Keypair::generate(12345);
    let msg = b"sdk integration challenge";
    let domain = sdk::SignatureDomain(SIGN_DOMAIN_TX);
    let signature = key.sign(msg, domain);
    assert_eq!(signature.len(), 64);
    assert!(key.verify(msg, domain, &signature, &hacash_params::address_policy()));
    assert!(!key.verify(
        b"changed",
        domain,
        &signature,
        &hacash_params::address_policy()
    ));
    assert_ne!(
        Keypair::generate(12346).address(&hacash_params::address_policy()),
        key.address(&hacash_params::address_policy())
    );
}

#[test]
fn build_sign_and_decode_standard_transfer() {
    let signer = account(456);
    let address = Address::from(*signer.address());
    let action = action_from_json(
        &format!(
            r#"{{"kind":1,"to":"{}","hacash":"7:244"}}"#,
            address.to_readable()
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let spec = TxSpec::new(2, address, Amount::mei(1), 1_755_223_764, 0, vec![action]);
    let signed =
        build_and_sign(&spec, &[&signer], hacash_params::address_policy().context()).unwrap();
    assert_eq!(signed.ty(), 2);
    assert_eq!(signed.actions().len(), 1);
    assert_eq!(signed.signs().len(), 1);
    signed
        .verify_signature(&hacash_params::address_policy())
        .unwrap();

    let encoded = sdk::txbuild::encode_transaction(&signed);
    let decoded =
        decode_sdk_transaction(&encoded, hacash_params::address_policy().context()).unwrap();
    assert_eq!(decoded.encode(), encoded);
    decoded
        .verify_signature(&hacash_params::address_policy())
        .unwrap();
    assert_eq!(
        decoded.req_sign(&hacash_params::address_policy()).unwrap(),
        vec![address]
    );
}

#[test]
fn historical_type_one_wire_decodes_but_policy_rejects_it() {
    let signer = account(789);
    let main = Address::from(*signer.address());
    let action = action_from_json(
        &format!(r#"{{"kind":1,"to":"{}","hacash":"1"}}"#, main.to_readable()),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let mut builder =
        TxBuilder::<SdkAction, sdk::PreludeStub>::standard_by(1, main, Amount::mei(1), 42).unwrap();
    builder.push_action(action).unwrap();
    let legacy = builder.build();
    let decoded =
        decode_sdk_transaction(&legacy.encode(), hacash_params::address_policy().context())
            .unwrap();
    assert_eq!(decoded.ty(), 1);
    assert!(!is_sdk_tx_type(1));
    assert!(
        sdk::check_sdk_transaction(&decoded, hacash_params::address_policy().context()).is_err()
    );
    assert!(is_sdk_tx_type(2) && is_sdk_tx_type(3));
}

#[test]
fn preserved_legacy_signed_transaction_bytes_still_verify() {
    let bytes = hex::decode(LEGACY_BODY).unwrap();
    let decoded: SdkTransaction =
        decode_sdk_transaction(&bytes, hacash_params::address_policy().context()).unwrap();
    assert_eq!(decoded.ty(), 2);
    assert_eq!(decoded.encode(), bytes);
    decoded
        .verify_signature(&hacash_params::address_policy())
        .unwrap();
    assert_eq!(decoded.actions().len(), 2);
}

#[test]
fn type2_and_type3_sign_main_and_non_main_fee_accounts() {
    let main = account(201);
    let other = account(202);
    let main_addr = Address::from(*main.address());
    let other_addr = Address::from(*other.address());
    let action = transfer_from_json(&other);

    for ty in [2, 3] {
        let spec = TxSpec::new(
            ty,
            main_addr,
            Amount::mei(2),
            1_755_223_764,
            if ty == 3 { 10 } else { 0 },
            vec![action.clone()],
        );
        let unsigned = build_transaction(&spec, hacash_params::address_policy().context()).unwrap();
        let required = unsigned.req_sign(&hacash_params::address_policy()).unwrap();
        assert!(required.contains(&main_addr));
        assert!(required.contains(&other_addr));
        let signed = sign_transaction(
            &unsigned,
            &[&main, &other],
            hacash_params::address_policy().context(),
        )
        .unwrap();
        assert_eq!(signed.ty(), ty);
        signed
            .verify_signature(&hacash_params::address_policy())
            .unwrap();
        assert_eq!(signed.signs().len(), 2);

        // Type 2/3 main signer includes the fee in its canonical digest.
        // Insert an otherwise valid main-key signature over id() instead;
        // the other account remains signed over the transaction ID.
        let main_wrong = Sign::create_by(&main, &unsigned.id());
        let other_right = Sign::create_by(&other, &unsigned.id());
        let mut builder = TxBuilder::<SdkAction, sdk::PreludeStub>::from_transaction(unsigned);
        builder
            .push_sign(main_wrong, &hacash_params::address_policy())
            .unwrap();
        builder
            .push_sign(other_right, &hacash_params::address_policy())
            .unwrap();
        let wrong_fee_digest = builder.build();
        assert!(
            wrong_fee_digest
                .verify_signature(&hacash_params::address_policy())
                .is_err()
        );
    }
}

#[test]
fn address_list_shape_survives_wire_and_does_not_replace_signer_requirements() {
    let main = account(211);
    let other = account(212);
    let main_addr = Address::from(*main.address());
    let other_addr = Address::from(*other.address());
    let mut builder =
        TxBuilder::<SdkAction, sdk::PreludeStub>::standard_by(2, main_addr, Amount::mei(1), 42)
            .unwrap();
    builder
        .set_addrlist(AddrOrList::from_list(vec![main_addr, other_addr]).unwrap())
        .unwrap();
    builder.push_action(transfer_from_json(&other)).unwrap();
    let tx = builder.build();
    assert_eq!(tx.addrs(), vec![main_addr, other_addr]);
    assert!(
        tx.req_sign(&hacash_params::address_policy())
            .unwrap()
            .contains(&main_addr)
    );
    assert!(
        tx.req_sign(&hacash_params::address_policy())
            .unwrap()
            .contains(&other_addr)
    );
    let decoded =
        decode_sdk_transaction(&tx.encode(), hacash_params::address_policy().context()).unwrap();
    assert_eq!(decoded.addrs(), vec![main_addr, other_addr]);
    assert_eq!(decoded.encode(), tx.encode());
}

#[test]
fn guard_actions_are_topology_facts_and_can_wrap_real_actions() {
    let guard = action_from_json(
        r#"{"kind":1042,"start":100,"end":200}"#,
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let transfer = action_from_json(
        r#"{"kind":1,"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","hacash":"1"}"#,
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert!(guard.scope().is_guard());
    assert!(
        level::topology_facts(2, &[guard.clone(), transfer.clone()], None, 6, 200)
            .findings
            .is_empty()
    );
    assert!(
        level::topology_facts(2, &[guard], None, 6, 200)
            .findings
            .iter()
            .any(|finding| finding.contains("all GUARD"))
    );
    assert!(
        level::topology_facts(2, &Vec::<SdkAction>::new(), None, 6, 200)
            .findings
            .iter()
            .any(|finding| finding.contains("action length"))
    );
}

#[test]
fn protocol_envelope_facts_check_fee_caps_gas_and_type3_budget() {
    let mut params = ProtocolParams::default();
    params.max_fee = 9;
    assert!(facts::fee_cap_finding(&params, &Amount::zhu(10)).is_some());
    assert!(facts::fee_cap_finding(&params, &Amount::zhu(9)).is_none());

    let signer = account(303);
    let action = action_from_json(
        &format!(
            r#"{{"kind":1,"to":"{}","hacash":"1"}}"#,
            Address::from(*signer.address()).to_readable()
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let spec = TxSpec::new(
        2,
        Address::from(*signer.address()),
        Amount::zhu(10),
        42,
        7,
        vec![action.clone()],
    );
    let type2 = build_transaction(&spec, hacash_params::address_policy().context()).unwrap();
    let findings = facts::schedule_facts(
        &params,
        &type2,
        None,
        None,
        &hacash_params::address_policy(),
    );
    assert!(findings.iter().any(|finding| finding.contains("max 9 zhu")));
    assert!(
        findings
            .iter()
            .any(|finding| finding.contains("gas_max must be zero"))
    );

    let type3 = build_transaction(
        &TxSpec::new(
            3,
            Address::from(*signer.address()),
            Amount::mei(1),
            42,
            10,
            vec![action],
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let findings = facts::schedule_facts(
        &ProtocolParams::default(),
        &type3,
        None,
        None,
        &hacash_params::address_policy(),
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.contains("gas_max must be zero"))
    );
    let default_params = ProtocolParams::default();
    assert_eq!(default_params.effective_tx_gas_budget(0), 0);
    assert!(default_params.effective_tx_gas_budget(10) > 0);
    assert_eq!(
        default_params.effective_tx_gas_budget(u8::MAX),
        default_params.cap_gas_budget()
    );
}

#[test]
fn inscription_push_clean_edit_move_drop_codecs_and_duplicate_rejection() {
    let entries = [
        r#"{"kind":32,"diamonds":"WTYUIA","engraved_content":"0x6869","engraved_type":2,"protocol_cost":"0:0"}"#,
        r#"{"kind":33,"diamonds":"WTYUIA","protocol_cost":"0:0"}"#,
        r#"{"kind":34,"diamond":"WTYUIA","index":1,"engraved_content":"0x00ff","protocol_cost":"0:0","engraved_type":0}"#,
        r#"{"kind":35,"from_diamond":"WTYUIA","to_diamond":"XVMEKB","index":2,"protocol_cost":"0:0"}"#,
        r#"{"kind":36,"diamond":"WTYUIA","index":0,"protocol_cost":"0:0"}"#,
    ];
    for (index, json) in entries.iter().enumerate() {
        let action = action_from_json(json, hacash_params::address_policy().context()).unwrap();
        assert_eq!(action_kind(&action), 32 + index as u16);
        let bytes = action.encode();
        let (decoded, used) =
            SdkAction::decode(&bytes, hacash_params::address_policy().context()).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(decoded.encode(), bytes);
    }
    let signer = account(606);
    let action_list = entries
        .iter()
        .map(|json| action_from_json(json, hacash_params::address_policy().context()).unwrap())
        .collect();
    let tx = build_transaction(
        &TxSpec::new(
            2,
            Address::from(*signer.address()),
            Amount::mei(1),
            42,
            0,
            action_list,
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let decoded =
        decode_sdk_transaction(&tx.encode(), hacash_params::address_policy().context()).unwrap();
    assert_eq!(
        decoded
            .actions()
            .iter()
            .map(action_kind)
            .collect::<Vec<_>>(),
        vec![32, 33, 34, 35, 36]
    );
    assert!(
        action_from_json(
            r#"{"kind":32,"diamonds":"WTYUIA,WTYUIA","engraved_content":"0x00","engraved_type":0,"protocol_cost":"0:0"}"#
        , hacash_params::address_policy().context())
        .is_err()
    );
}

#[test]
fn inscription_push_can_be_built_signed_and_verified() {
    let signer = account(313);
    let address = Address::from(*signer.address());
    let inscription = action_from_json(
        r#"{"kind":32,"diamonds":"WTYUIA","engraved_content":"0x68656c6c6f","engraved_type":2,"protocol_cost":"0:0"}"#,
     hacash_params::address_policy().context())
    .unwrap();
    let tx = build_and_sign(
        &TxSpec::new(2, address, Amount::mei(1), 99, 0, vec![inscription]),
        &[&signer],
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert_eq!(action_kind(&tx.actions()[0]), 32);
    tx.verify_signature(&hacash_params::address_policy())
        .unwrap();
    let decoded =
        decode_sdk_transaction(&tx.encode(), hacash_params::address_policy().context()).unwrap();
    assert_eq!(action_kind(&decoded.actions()[0]), 32);
    decoded
        .verify_signature(&hacash_params::address_policy())
        .unwrap();
}

#[test]
fn call_only_action_is_rejected_by_the_closed_sdk_codec() {
    assert!(
        action_from_json(
            r#"{"kind":1793}"#,
            hacash_params::address_policy().context()
        )
        .is_err()
    );
    assert!(action_binding(1793).is_none());
}

#[test]
fn activation_and_height_schedule_facts_are_explicit_inputs() {
    let params = ProtocolParams {
        type1_deprecated_after_height: 10,
        ..ProtocolParams::default()
    };
    let tx = TxBuilder::<SdkAction, sdk::PreludeStub>::standard_by(
        1,
        Address::from_readable(
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            hacash_params::address_policy().context(),
        )
        .unwrap(),
        Amount::mei(1),
        42,
    )
    .unwrap()
    .build();
    assert!(
        facts::schedule_facts(&params, &tx, None, None, &hacash_params::address_policy())
            .iter()
            .all(|finding| !finding.contains("deprecated"))
    );
    assert!(
        facts::schedule_facts(
            &params,
            &tx,
            Some(11),
            None,
            &hacash_params::address_policy()
        )
        .iter()
        .any(|finding| finding.contains("deprecated after height 10"))
    );
    assert_eq!(
        facts::activation_finding(2, 0b11, 0b01).as_deref(),
        Some("tx type 2 not activated (flags need 0x3)")
    );
    assert!(facts::activation_finding(2, 1, 3).is_none());
}

#[test]
fn topology_limit_is_reported_without_dropping_actions() {
    let action = action_from_json(
        r#"{"kind":1,"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","hacash":"1"}"#,
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let actions = vec![action.clone(), action];
    let facts = level::topology_facts(2, &actions, None, 6, 1);
    assert_eq!(actions.len(), 2);
    assert!(
        facts
            .findings
            .iter()
            .any(|finding| finding.contains("action length 2")),
        "{:?}",
        facts.findings
    );
}

#[test]
fn empty_and_over_limit_action_lists_remain_observable() {
    let signer = account(505);
    let main = Address::from(*signer.address());
    let empty = build_transaction(
        &TxSpec::new(2, main, Amount::mei(1), 42, 0, Vec::new()),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert!(empty.actions().is_empty());
    assert!(
        level::topology_facts(2, empty.actions(), None, 6, 200)
            .findings
            .iter()
            .any(|finding| finding.contains("action length 0"))
    );

    let transfer = action_from_json(
        &format!(r#"{{"kind":1,"to":"{}","hacash":"1"}}"#, main.to_readable()),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let actions = vec![transfer; 201];
    let oversized = build_transaction(
        &TxSpec::new(2, main, Amount::mei(1), 42, 0, actions),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert_eq!(oversized.actions().len(), 201);
    assert!(
        level::topology_facts(2, oversized.actions(), None, 6, 200)
            .findings
            .iter()
            .any(|finding| finding.contains("action length 201"))
    );
}

#[test]
fn tampered_signature_is_detected_after_wire_decode() {
    let signer = account(404);
    let address = Address::from(*signer.address());
    let action = action_from_json(
        &format!(
            r#"{{"kind":1,"to":"{}","hacash":"3"}}"#,
            address.to_readable()
        ),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let signed = build_and_sign(
        &TxSpec::new(2, address, Amount::mei(1), 12, 0, vec![action]),
        &[&signer],
        hacash_params::address_policy().context(),
    )
    .unwrap();
    let wrong = Sign::create_by(&signer, &signed.id());
    let mut builder = TxBuilder::<SdkAction, sdk::PreludeStub>::from_transaction(signed);
    builder
        .push_sign(wrong, &hacash_params::address_policy())
        .unwrap();
    let decoded = decode_sdk_transaction(
        &builder.build().encode(),
        hacash_params::address_policy().context(),
    )
    .unwrap();
    assert!(
        decoded
            .verify_signature(&hacash_params::address_policy())
            .is_err()
    );
}

#[test]
fn sdk_rejects_type_zero_and_trailing_transaction_bytes() {
    assert!(decode_sdk_transaction(&[0], hacash_params::address_policy().context()).is_err());
    let bytes = hex::decode(LEGACY_BODY).unwrap();
    let mut with_trailing = bytes;
    with_trailing.push(0);
    assert!(
        decode_sdk_transaction(&with_trailing, hacash_params::address_policy().context()).is_err()
    );
    assert!(matches!(
        decode_sdk_transaction(&[0], hacash_params::address_policy().context()),
        Err(_)
    ));
    assert!(matches!(
        SdkTransaction::decode(&[0], hacash_params::address_policy().context()),
        Err(_)
    ));
}
