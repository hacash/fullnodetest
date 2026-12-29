use super::*;
use base::ActionConf as _;
use field::Address;
use field::Decode as _;
use field::Encode as _;
use field::Fold64;

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[1] = n;
    Address::from(bytes)
}

/// Transfer intent shapes match the thirteen kinds (old test port).
#[test]
fn transfer_intent_shapes_match_the_thirteen_kinds() {
    let a = AddrOrPtr::Addr(addr(1));
    let b = AddrOrPtr::Addr(addr(2));
    let hac = Amount::from("1:244").unwrap();
    let sat = Satoshi::from(7);
    let diamonds = DiamondNameListMax200::from_readable("WTYUIA,HYXYHY").unwrap();
    let diamond = diamonds.as_list()[0];
    let asset = AssetAmt {
        serial: Fold64::from(1).unwrap(),
        amount: Fold64::from(9).unwrap(),
    };

    let cases: Vec<(u16, Option<base::TransferIntent>, &'static str)> = vec![
        (
            TransferHacTo::KIND,
            TransferHacTo::new(a, hac.clone()).declared_intent(),
            "hac",
        ),
        (
            TransferHacFrom::KIND,
            TransferHacFrom::new(a, hac.clone()).declared_intent(),
            "hac",
        ),
        (
            TransferHacFromTo::KIND,
            TransferHacFromTo::new(a, b, hac).declared_intent(),
            "hac",
        ),
        (
            TransferSatTo::KIND,
            TransferSatTo::new(a, sat).declared_intent(),
            "sat",
        ),
        (
            TransferSatFrom::KIND,
            TransferSatFrom::new(a, sat).declared_intent(),
            "sat",
        ),
        (
            TransferSatFromTo::KIND,
            TransferSatFromTo::new(a, b, sat).declared_intent(),
            "sat",
        ),
        (
            TransferAssetTo::KIND,
            TransferAssetTo::new(a, asset.clone()).declared_intent(),
            "asset",
        ),
        (
            TransferAssetFrom::KIND,
            TransferAssetFrom::new(a, asset.clone()).declared_intent(),
            "asset",
        ),
        (
            TransferAssetFromTo::KIND,
            TransferAssetFromTo::new(a, b, asset).declared_intent(),
            "asset",
        ),
        (
            TransferHacdSingleTo::KIND,
            TransferHacdSingleTo::new(diamond, a).declared_intent(),
            "diamond",
        ),
        (
            TransferHacdFromTo::KIND,
            TransferHacdFromTo::new(a, b, diamonds.clone()).declared_intent(),
            "diamond",
        ),
        (
            TransferHacdTo::KIND,
            TransferHacdTo::new(a, diamonds.clone()).declared_intent(),
            "diamond",
        ),
        (
            TransferHacdFrom::KIND,
            TransferHacdFrom::new(a, diamonds).declared_intent(),
            "diamond",
        ),
    ];

    let expected = [
        (1u16, false, true),
        (13, true, false),
        (14, true, true),
        (10, false, true),
        (11, true, false),
        (12, true, true),
        (17, false, true),
        (18, true, false),
        (19, true, true),
        (5, false, true),
        (6, true, true),
        (7, false, true),
        (8, true, false),
    ];
    for ((kind, intent, tag), (ekind, efrom, eto)) in cases.iter().zip(expected) {
        assert_eq!(*kind, ekind);
        let intent = intent.as_ref().expect("transfer actions declare an intent");
        let tag_seen = match &intent.asset {
            base::TransferAsset::Hac(_) => "hac",
            base::TransferAsset::Sat(_) => "sat",
            base::TransferAsset::Diamond(_) => "diamond",
            base::TransferAsset::Asset(_) => "asset",
        };
        assert_eq!(tag_seen, *tag, "kind {kind} asset tag");
        assert_eq!(intent.from.is_some(), efrom, "kind {kind} from endpoint");
        assert_eq!(intent.to.is_some(), eto, "kind {kind} to endpoint");
    }
}

/// Wire roundtrips keep the kind prefix and byte-exact re-encoding; a
/// wrong kind in the prefix is rejected by the arm codec.
#[test]
fn wire_roundtrip_and_kind_prefix() {
    let action = TransferSatFromTo::new(
        AddrOrPtr::Addr(addr(1)),
        AddrOrPtr::Addr(addr(2)),
        Satoshi::from(7),
    );
    let wire = action.encode();
    assert_eq!(&wire[..2], &12u16.to_be_bytes());
    let (decoded, used) = TransferSatFromTo::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.encode(), wire);
    assert_eq!(decoded.satoshi.uint(), 7);

    let wrong_kind = TransferSatTo::new(AddrOrPtr::Addr(addr(3)), Satoshi::from(7)).encode();
    assert!(TransferSatFromTo::decode(&wrong_kind, crate::test_policy().context()).is_err());
    assert_eq!(TransferHacTo::MIN_TX_TYPE, 1);
    assert_eq!(TransferSatTo::MIN_TX_TYPE, 2);
    assert_eq!(TransferHacTo::SCOPE, ActScope::CALL);
}

/// Extra9 rides the asset transfers only (old codec facts).
#[test]
fn asset_transfers_are_extra9() {
    let asset = AssetAmt {
        serial: Fold64::from(1).unwrap(),
        amount: Fold64::from(1).unwrap(),
    };
    assert!(TransferAssetTo::new(AddrOrPtr::Addr(addr(1)), asset.clone()).extra9());
    assert!(TransferAssetFrom::new(AddrOrPtr::Addr(addr(1)), asset.clone()).extra9());
    assert!(
        TransferAssetFromTo::new(AddrOrPtr::Addr(addr(1)), AddrOrPtr::Addr(addr(2)), asset)
            .extra9()
    );
    assert!(!TransferHacTo::new(AddrOrPtr::Addr(addr(1)), Amount::zhu(1)).extra9());
    assert!(!TransferSatTo::new(AddrOrPtr::Addr(addr(1)), Satoshi::from(1)).extra9());
    // req_sign: From-form transfers require the source's signature; the
    // To-forms require the destination's (both resolve via the table).
    let from = TransferHacFrom::new(AddrOrPtr::Addr(addr(9)), Amount::zhu(1))
        .req_sign(&[])
        .unwrap();
    assert_eq!(from, vec![addr(9)]);
}
