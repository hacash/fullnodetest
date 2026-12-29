//! Example release of a derived-chain wallet. The ledger implementation
//! and the private signer are both outside the WASM artifact.
use base::types::{StandardTx, TxProtocol};
use derived_actions::{LocalAction, CHAIN_ID};
use field::Address;
use sdk::{wallet::WalletProfile, ChainPolicy};
use sys::{errf, Ret};

hacash_params::mainnet_actions! {
    enum: UserAction,
    profile: sdk,
    items: { action LocalAction },
}

pub struct MarkerProfile(ChainPolicy);
impl Default for MarkerProfile {
    fn default() -> Self {
        Self(hacash_params::address_policy())
    }
}
impl WalletProfile for MarkerProfile {
    type Action = UserAction;
    fn policy(&self) -> &ChainPolicy {
        &self.0
    }
    fn revision(&self) -> &str {
        "marker-v1"
    }
    fn chain_id(&self) -> u32 {
        CHAIN_ID
    }
    fn explain(&self, action: &UserAction) -> Option<String> {
        match action {
            UserAction::LocalAction(a) => {
                Some(format!("Set the public marker to {}", a.marker.uint()))
            }
            UserAction::ChainAllow(_) => Some("Restrict use to the listed networks".to_owned()),
            _ => None,
        }
    }
    fn authorize(&self, tx: &StandardTx<UserAction>, signer: &Address) -> Ret<()> {
        match tx.actions() {
            [UserAction::ChainAllow(guard), UserAction::LocalAction(action)]
                if tx.main() == *signer
                    && tx.ty() == 2
                    && action.marker.uint() != 0
                    && guard.chains.as_list().as_slice() == [field::Uint4::from(CHAIN_ID)] =>
            {
                Ok(())
            }
            _ => Err(errf!(
                "requires an exclusive chain guard and a nonzero marker"
            )),
        }
    }
}

#[cfg(target_arch = "wasm32")]
sdk::export_wallet!(DerivedWallet, MarkerProfile, MarkerProfile::default());

/// Integration test fixture. Production callers pass a signature from their
/// own signer, exactly like the JS example.
#[cfg(not(target_arch = "wasm32"))]
pub fn signed_marker(key: &str, timestamp: u64, fee: field::Amount, marker: u8) -> Ret<Vec<u8>> {
    use sdk::wallet::Wallet;
    let profile = MarkerProfile::default();
    let wallet = Wallet(&profile);
    let account = sys::Account::create_by(key)?;
    let signer = profile.policy().account_address(*account.address());
    let body = wallet.build_json(
        2,
        &signer.to_readable(),
        &fee.to_fin_string(),
        timestamp,
        0,
        &[
            format!(r#"{{"kind":1041,"chains":[{CHAIN_ID}]}}"#),
            format!(r#"{{"kind":2561,"marker":{marker}}}"#),
        ],
    )?;
    let approved = wallet.review(&body, &signer)?;
    let digest = wallet.prepare(&body, &signer, &approved)?;
    let signed = wallet.attach(&body, &approved, field::Sign::create_by(&account, &digest))?;
    wallet.verify(&signed)?;
    Ok(signed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use field::Encode;
    use sdk::wallet::Wallet;

    #[test]
    fn authorized_marker() {
        let bytes = signed_marker("wallet-demo", 123, field::Amount::mei(1), 7).unwrap();
        let p = MarkerProfile::default();
        let wallet = Wallet(&p);
        let tx = wallet.decode(&bytes).unwrap();
        assert_eq!(tx.encode(), bytes);
        assert_eq!(tx.actions()[1].encode(), [10, 1, 7]);
        assert!(mainnet_tx::decode_user_transaction(&bytes, p.policy().context()).is_err());
        let report = wallet.review(&bytes, &tx.main()).unwrap();
        let review: serde_json::Value = serde_json::from_str(&report).unwrap();
        assert_eq!(
            review["actions"][1]["meaning"],
            "Set the public marker to 7"
        );
        assert!(wallet
            .prepare(&bytes, &tx.main(), &report.replace("to 7", "to 8"))
            .is_err());
        assert!(signed_marker("wallet-demo", 123, field::Amount::mei(1), 0).is_err());
    }
}

#[cfg(test)]
mod alternate {
    use super::*;
    use field::Amount;
    use sdk::wallet::Wallet;

    protocol::compose_actions! {
        groups: [protocol::action_sets::Guards],
        enum: Reduced,
        profile: sdk,
        items: { action LocalAction },
    }

    struct Missing(ChainPolicy);
    impl WalletProfile for Missing {
        type Action = Reduced;
        fn revision(&self) -> &str {
            "other-v1"
        }
        fn chain_id(&self) -> u32 {
            CHAIN_ID
        }
        fn policy(&self) -> &ChainPolicy {
            &self.0
        }
        fn authorize(&self, _: &StandardTx<Reduced>, _: &Address) -> Ret<()> {
            Ok(())
        }
    }
    struct ReadOnly(ChainPolicy);
    impl WalletProfile for ReadOnly {
        type Action = Reduced;
        fn revision(&self) -> &str {
            "counter-v1"
        }
        fn chain_id(&self) -> u32 {
            9988
        }
        fn policy(&self) -> &ChainPolicy {
            &self.0
        }
        fn explain(&self, a: &Reduced) -> Option<String> {
            Some(match a {
                Reduced::LocalAction(a) => format!("Increment counter by {}", a.marker.uint()),
                _ => "Check allowed chains".to_owned(),
            })
        }
    }
    #[test]
    fn changing_a_registry_does_not_transfer_approval() {
        let marker = MarkerProfile::default();
        let missing = Missing(marker.policy().clone());
        let other = ReadOnly(marker.policy().clone());
        let signer = marker
            .policy()
            .account_address(*sys::Account::create_by("wallet-demo").unwrap().address());
        let body = signed_marker("wallet-demo", 123, Amount::mei(1), 7).unwrap();
        let missing = Wallet(&missing);
        let report = missing.review(&body, &signer).unwrap();
        assert!(report.contains("missing or inapplicable"));
        assert!(missing.prepare(&body, &signer, &report).is_err());

        let other = Wallet(&other);
        let main_report = Wallet(&marker).review(&body, &signer).unwrap();
        assert!(other
            .review(&body, &signer)
            .unwrap()
            .contains("Increment counter by 7"));
        assert!(other.prepare(&body, &signer, &main_report).is_err());

        let input = [r#"{"kind":2561,"marker":7}"#.to_owned()];
        let unsigned = other
            .build_json(2, &signer.to_readable(), "1:244", 1, 0, &input)
            .unwrap();
        let report = other.review(&unsigned, &signer).unwrap();
        assert!(report.contains("no authorization policy"));
        assert!(other.prepare(&unsigned, &signer, &report).is_err());

        let transfer = [format!(
            r#"{{"kind":1,"to":"{}","hacash":"1:244"}}"#,
            signer.to_readable()
        )];
        let body = Wallet(&marker)
            .build_json(2, &signer.to_readable(), "1:244", 1, 0, &transfer)
            .unwrap();
        assert!(other.decode(&body).is_err());
        assert!(other
            .build_json(2, &signer.to_readable(), "1:244", 1, 0, &transfer)
            .is_err());
    }
}
