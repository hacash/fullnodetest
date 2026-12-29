use base::types::TxSign;
use field::Decode;
use fitshc::txbuild::StdTransaction;
use serde_json::Value;

/// Deployment timestamps can differ. Verify all dependent fields against
/// each file's wire bytes before comparing the remaining metadata.
pub fn check_submit(doc: &mut Value) {
    let bytes = hex::decode(doc["tx"].as_str().unwrap()).unwrap();
    let (tx, used) =
        StdTransaction::decode(&bytes, hacash_params::address_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(doc["id"], hex::encode(tx.id().as_bytes()));
    assert_eq!(doc["hash"], hex::encode(tx.hash().as_bytes()));
    assert_eq!(doc["sign_by"], "hash");
    assert_eq!(doc["sign_hash"], doc["hash"]);
    let obj = doc.as_object_mut().unwrap();
    for key in ["tx", "id", "hash", "sign_hash"] {
        obj.remove(key);
    }
}
