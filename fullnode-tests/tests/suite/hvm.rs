use api_service::{events::Filter, Query};
use engine::receipts::BlockReceipts;
use hvm::contract_vm::{
    contract_protocol_cost_min, ContractStorageFreeBytes, ContractStorageOperation,
};
use hvm_api::test_support::{hex, log_at, Pricing};
use server::http::Output;
use vmwire::receipt::LOG;
use vmwire::rt::Value as Scalar;

#[test]
fn storage_fee_fixed_price_quote_applies_operation_allowances() {
    let floor = 50_000_000_000;
    let pricing = Pricing::fixed(
        floor,
        ContractStorageFreeBytes {
            deploy: 8,
            update: 4,
        },
    );
    for (operation, raw, billed) in [
        (None, 9, 9),
        (Some(ContractStorageOperation::Deploy), 9, 1),
        (Some(ContractStorageOperation::Update), 9, 5),
        (Some(ContractStorageOperation::Deploy), 8, 0),
        (Some(ContractStorageOperation::Update), 3, 0),
        (Some(ContractStorageOperation::Update), 0, 0),
    ] {
        let quote = pricing.quote(1, raw, operation).unwrap();
        let full = contract_protocol_cost_min(floor, billed, 10_000)
            .unwrap()
            .to_232_u128()
            .unwrap()
            .to_string();
        assert_eq!(quote["enabled"], false);
        assert_eq!(quote["periods"], 10_000);
        assert_eq!(quote["raw_charge_bytes"], raw);
        assert_eq!(quote["charge_bytes"], billed);
        assert_eq!(quote["deploy_free_bytes"], 8);
        assert_eq!(quote["update_free_bytes"], 4);
        assert_eq!(quote["fee_full_u232"], full);
        assert!(quote["fee_discount_u232"].is_null());
    }
}

#[test]
fn batch_numbers_only_supported_hvm_logs_and_preserves_event_locations() {
    use base::receipt::{Event, LOG_KIND};
    use field::Encode;
    let data = vmwire::receipt::VmLog::new(
        field::Address::from([0; 21]),
        (1..=5).map(Scalar::U8).collect(),
    )
    .unwrap()
    .encode();
    let log = Event {
        path: Default::default(),
        kind: LOG,
        data,
    };
    let mut unknown = log.clone();
    unknown.kind.version += 1;
    unknown.data.clear();
    let other = Event::new(
        Default::default(),
        base::receipt::CoreEvent::Log(base::tx_view::LogEntry {
            topic: vmwire::receipt::LOG_TOPIC.into(),
            data: vec![],
        }),
    );
    let mut record = BlockReceipts {
        block_hash: field::Hash::from([1; 32]),
        features: base::receipt::Features::new([LOG.selector(), LOG_KIND.selector()]),
        transactions: vec![],
        block_events: vec![other, log.clone(), unknown, log],
    };
    let q = Query(Default::default());
    let filter = Filter::parse(
        &q,
        &[],
        vmwire::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap()
        .context(),
    )
    .unwrap();
    let read = |record: &BlockReceipts, i, batch| {
        let Output::Json(value) = log_at(
            Some(record),
            1,
            i,
            &filter,
            batch,
            &vmwire::VmPolicy::bind_versions(
                chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                    .unwrap(),
                1,
                5,
            )
            .unwrap(),
        )
        .unwrap() else {
            panic!()
        };
        value
    };
    let first = read(&record, 0, Some((1, 4096.into())));
    assert_eq!(first["list"][0], read(&record, 0, None));
    assert_eq!(first["list"][0]["event_index"], 1);
    assert_eq!(first["next_cursor"], 1);
    let last = read(&record, 1, Some((1, 4096.into())));
    assert_eq!(last["list"][0]["index"], 1);
    assert_eq!(last["list"][0]["event_index"], 3);
    assert_eq!(read(&record, 2, None)["end"], true);
    assert!(last["list"][0]["tx_index"].is_null());
    assert!(last["next_cursor"].is_null());
    record.features = Default::default();
    assert_eq!(read(&record, 0, Some((1, 4096.into())))["available"], false);
}

#[test]
fn hex_accepts_one_optional_lowercase_prefix() {
    for input in ["af01", "0xaf01"] {
        assert_eq!(hex(input).unwrap(), [0xaf, 1]);
    }
    for input in ["0x0xaf01", "0Xaf01", "0xaf0", "0xgg"] {
        assert!(hex(input).is_err(), "{input}");
    }
}
