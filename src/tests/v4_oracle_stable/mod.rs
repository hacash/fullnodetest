use crate::testing::*;
use field::Address;
use sys::Account;

pub mod oracle;
pub mod stable;

pub(crate) const OWNER_PASSWORD: &str = "123457";
pub(crate) const SOURCE_B_PASSWORD: &str = "123456";
pub(crate) const SOURCE_C_PASSWORD: &str = "v4_oracle_source_c";
pub(crate) const TX_FEE: &str = "1:248";
pub(crate) const HEIGHT_ADVANCE_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
pub(crate) const SOURCE_FUND_ZHU: u64 = 200_000_000_000;

pub(crate) fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test password should derive account");
    Address::from(*acc.address()).to_readable()
}

pub(crate) fn act_hac_to(to: &str, zhu: u64) -> ActionData {
    ActionData::new(1, "HacToTrs", serde_json::json!({ "to": to, "zhu": zhu }))
}

pub(crate) fn act_asset_to(to: &str, serial: u64, amount: u64) -> ActionData {
    ActionData::new(
        17,
        "AssetToTrs",
        serde_json::json!({ "to": to, "serial": serial, "amount": amount }),
    )
}

pub(crate) fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

pub(crate) fn drain(description: &str) -> TestStep {
    TestStep::MintBlockDrain {
        description: description.to_string(),
    }
}

pub(crate) fn fund_hac_passwords_steps(passwords: &[&str]) -> Vec<TestStep> {
    if passwords.is_empty() {
        return Vec::new();
    }

    let actions = passwords
        .iter()
        .map(|password| act_hac_to(&addr(password), SOURCE_FUND_ZHU))
        .collect();

    vec![
        TestStep::SubmitTransaction {
            description: "Fund isolated V4 oracle/stable actor accounts".to_string(),
            password: OWNER_PASSWORD.to_string(),
            fee: TX_FEE.to_string(),
            gas_max: 0,
            actions,
        },
        mint("Mint V4 actor HAC funding tx"),
        drain("Drain after V4 actor HAC funding"),
    ]
}

pub fn register(registry: &mut TestRegistry) {
    oracle::register(registry);
    stable::register(registry);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registers_requested_v4_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        let expected = [
            "V4.ORACLE.QUORUM.1",
            "V4.ORACLE.DUP.1",
            "V4.ORACLE.STALE.1",
            "V4.ORACLE.MEDIAN.1",
            "V4.ORACLE.ZERO.1",
            "V4.ORACLE.AUTH.1",
            "V4.ORACLE.SAMEBLOCK.1",
            "V4.ORACLE.CONSUMER.1",
            "V4.FLOW.STABLE.DEPEG.REPEG",
        ];

        assert_eq!(registry.count(), expected.len());
        let actual = registry
            .all_tests()
            .into_iter()
            .map(|test| test.metadata().id)
            .collect::<HashSet<_>>();

        for id in expected {
            assert!(actual.contains(id), "missing V4 test id {id}");
        }
    }
}
