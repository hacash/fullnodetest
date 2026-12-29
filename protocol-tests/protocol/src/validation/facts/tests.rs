use super::*;
use base::types::TxBuilder;

#[test]
fn unlimited_fee_cap_bypasses_comparison() {
    let fee = Amount::from("100000:255").unwrap();
    let mut params = crate::params::ProtocolParams {
        max_fee: u64::MAX - 1,
        ..crate::params::ProtocolParams::default()
    };
    assert!(fee_cap_finding(&params, &fee).is_some());
    params.max_fee = u64::MAX;
    assert!(fee_cap_finding(&params, &fee).is_none());
    params.max_fee = 0;
    assert!(fee_cap_finding(&params, &Amount::zero()).is_none());
    assert!(fee_cap_finding(&params, &Amount::from("1:239").unwrap()).is_some());
}

fn main_addr() -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0u8;
    bytes[1] = 0x10;
    bytes[20] = 0xEE;
    Address::from(bytes)
}

/// Type 2 with a nonzero gas_max byte is a finding, not a constructor
/// error (old test shape).
#[test]
fn type2_nonzero_gas_max_is_a_finding_not_a_constructor_error() {
    let mut b =
        TxBuilder::<crate::prelude::PreludeNoAction, crate::prelude::DefaultPreludeTx>::standard(
            2,
            main_addr(),
            field::Amount::from("1:244").unwrap(),
        )
        .unwrap();
    b.set_gas_max(10).unwrap();
    let tx = b.build();
    let params = crate::params::ProtocolParams::default();
    let findings = schedule_facts(&params, &tx, None, None, &crate::test_policy());
    assert!(
        findings.iter().any(|f| f.contains("gas_max must be zero")),
        "{:?}",
        findings
    );
}

/// Height-gated findings only fire with a height.
#[test]
fn type1_deprecated_only_with_height() {
    let params = crate::params::ProtocolParams {
        type1_deprecated_after_height: 12_345,
        ..Default::default()
    };
    let tx =
        TxBuilder::<crate::prelude::PreludeNoAction, crate::prelude::DefaultPreludeTx>::standard(
            1,
            main_addr(),
            field::Amount::from("1:244").unwrap(),
        )
        .unwrap()
        .build();
    assert!(
        schedule_facts(&params, &tx, None, None, &crate::test_policy())
            .iter()
            .all(|f| !f.contains("deprecated")),
    );
    let findings = schedule_facts(&params, &tx, Some(12_346), None, &crate::test_policy());
    assert_eq!(
        findings,
        ["Type 1 transactions have been deprecated after height 12,345"]
    );
    assert!(type1_deprecated_finding(&params, 1, 12_345).is_none());
}

#[test]
fn type1_default_is_disabled_at_every_height() {
    let params = crate::params::ProtocolParams::default();
    for height in [0, 1, 33_033, 33_034, u64::MAX] {
        assert_eq!(
            type1_deprecated_finding(&params, 1, height).as_deref(),
            Some("Type 1 transactions are disabled")
        );
        assert!(type1_deprecated_finding(&params, 2, height).is_none());
    }
}

/// Fee size finding above the schedule height (old message).
#[test]
fn fee_size_finding_message() {
    let params = crate::params::ProtocolParams::default();
    assert_eq!(
        fee_size_finding(&params, 7, 200_001).unwrap(),
        "tx fee size cannot exceed 6 bytes when block height above 200,000"
    );
    assert!(fee_size_finding(&params, 7, 200_000).is_none());
    assert!(fee_size_finding(&params, 6, 200_001).is_none());
}

/// Main-address and address-version findings keep the old texts.
#[test]
fn address_findings() {
    let findings = main_address_findings(main_addr(), &crate::test_policy());
    assert!(findings.is_empty(), "{:?}", findings);
    let contract = {
        let mut b = [0u8; 21];
        b[0] = 1;
        Address::from(b)
    };
    let findings = main_address_findings(contract, &crate::test_policy());
    assert_eq!(
        findings,
        vec!["tx fee address version must be PRIVAKEY type".to_owned()]
    );

    let unsupported = {
        let mut b = [0u8; 21];
        b[0] = 2;
        Address::from(b)
    };
    assert_eq!(
        addr_version_findings(&[main_addr(), unsupported], &crate::test_policy()),
        vec!["address version 2 not supported".to_owned()],
    );
}

/// Activation finding format.
#[test]
fn activation_finding_format() {
    assert_eq!(
        activation_finding(2, 0b11, 0b01).unwrap(),
        "tx type 2 not activated (flags need 0x3)"
    );
    assert!(activation_finding(2, 0b01, 0b11).is_none());
}
