use field::Address;
use fullnode_api::test_support::{build, normalize, Pools};
use serde_json::json;
use server::http::Output;

#[test]
fn concurrent_reuse_and_reorg() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cache = Pools::default();
    let scans = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let Output::Json(v) = cache
                    .get(field::Hash::from([1; 32]), || {
                        scans.fetch_add(1, Ordering::Relaxed);
                        Ok(json!({"periods":[1]}))
                    })
                    .unwrap()
                else {
                    panic!()
                };
                assert_eq!(v["periods"][0], 1);
            });
        }
    });
    assert_eq!(scans.load(Ordering::Relaxed), 1);
    let Output::Json(v) = cache
        .get(field::Hash::from([2; 32]), || Ok(json!({"periods":[2]})))
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(v["periods"][0], 2);
}

#[test]
fn scale_before_truncating_fractional_rates() {
    assert_eq!(normalize(&[0.0, 0.001, 0.002], 1000.), [0, 500, 1000]);
    assert_eq!(normalize(&[0.0], 1000.), [0]);
}

#[test]
fn wallet_rejects_unsupported_types_before_any_narrowing() {
    let mut input = json!({"main_address": Address::default().to_readable(), "fee":"1:244"});
    for ty in [0, 1, 4, 255, 258, 259, u64::MAX] {
        input["type"] = json!(ty);
        let err = build(&input, false, 1).unwrap_err();
        assert_eq!(err["code"], "create_transaction_invalid_type");
        assert_eq!(err["err"], "expected type 2 or 3");
    }
    for &ty in mainnet_tx::USER_TX_TYPES {
        input["type"] = json!(ty);
        // The accepted envelope reaches the per-type gas limit check.
        input["gas_max"] = json!(256);
        let err = build(&input, false, 1).unwrap_err();
        assert_eq!(err["code"], "create_transaction_invalid_gas_max");
        assert_eq!(
            err["max"],
            if ty == 3 {
                hacash_params::TX_GAS_BUDGET_CAP_BYTE
            } else {
                0
            }
        );
    }
}
