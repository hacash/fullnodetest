//! Produce an independent external signer response for the JS interoperability test.
use derived_wallet::MarkerProfile;
use field::Encode;
use sdk::wallet::{Wallet, WalletProfile};
use sys::ToHex;

fn main() {
    let profile = MarkerProfile::default();
    let wallet = Wallet(&profile);
    let account = sys::Account::create_by("wallet-demo").unwrap();
    let signer = profile.policy().account_address(*account.address());
    let actions = [
        r#"{"kind":1041,"chains":[7717]}"#.to_owned(),
        r#"{"kind":2561,"marker":7}"#.to_owned(),
    ];
    let body = wallet
        .build_json(2, &signer.to_readable(), "1:244", 123, 0, &actions)
        .unwrap();
    let review = wallet.review(&body, &signer).unwrap();
    let digest = wallet.prepare(&body, &signer, &review).unwrap();
    let proof = field::Sign::create_by(&account, &digest);
    let signed = wallet.attach(&body, &review, proof.clone()).unwrap();
    println!(
        "{}",
        serde_json::json!({
            "main":signer.to_readable(), "actions":actions, "body":body.to_hex(),
            "review":review, "digest":digest.0.to_hex(), "proof":proof.encode().to_hex(),
            "signed":signed.to_hex(),
        })
    );
}
