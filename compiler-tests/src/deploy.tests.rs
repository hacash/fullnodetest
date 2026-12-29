#[cfg(test)]
mod tests {
    use super::*;

    fn quote(discount: bool) -> NodeQuote {
        NodeQuote {
            periods: 10,
            p_max: 10_000,
            full_u232: 10_000,
            discount_u232: discount.then_some(10),
            next_periods_lo: 10,
            next_periods_hi: 20,
            floor_purity: 10,
        }
    }

    #[test]
    fn protocol_cost_overrides_a_configured_period() {
        let cost = Amount::from("1:244").unwrap();
        let selected = select_price(Some(&quote(true)), Some(10), Some(cost.clone())).unwrap();
        assert_eq!(selected.basis, PriceBasis::ProtocolCost);
        assert!(selected.ignored_periods);
        assert_eq!(selected.amount, cost);
    }

    #[test]
    fn configured_period_must_be_a_tier_the_node_offers() {
        let err = select_price(Some(&quote(true)), Some(50), None).unwrap_err();
        assert!(err.contains("does not offer periods 50"), "{err}");
        let selected = select_price(Some(&quote(true)), Some(10), None).unwrap();
        assert_eq!(selected.basis, PriceBasis::Periods);
        assert_eq!(selected.periods, Some(10));
        let full = select_price(Some(&quote(true)), Some(10_000), None).unwrap();
        assert_eq!(full.amount, amount_u232(10_000));
    }

    #[test]
    fn default_quote_uses_the_discount_tier() {
        let selected = select_price(Some(&quote(true)), None, None).unwrap();
        assert_eq!(selected.basis, PriceBasis::Quote);
        assert_eq!(selected.periods, Some(10));
        assert_eq!(selected.amount, amount_u232(10));
        let full = select_price(Some(&quote(false)), None, None).unwrap();
        assert_eq!(full.periods, Some(10_000));
    }

    #[test]
    #[cfg(feature = "online-quote")]
    fn quote_paths_are_operation_specific_and_legacy_fallback_is_read_only() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            for (target, code) in [
                (
                    "/contract/storage_fee?charge_bytes=100&operation=deploy",
                    200,
                ),
                (
                    "/v2/contract/storage_fee?charge_bytes=100&operation=update",
                    200,
                ),
                (
                    "/contract/storage_fee?charge_bytes=100&operation=deploy",
                    404,
                ),
                ("/query/contract/storage_fee?charge_bytes=100", 200),
                ("/query/contract/storage_fee?charge_bytes=100", 200),
                (
                    "/contract/storage_fee?charge_bytes=101&operation=deploy",
                    404,
                ),
            ] {
                let (mut socket, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(&socket).lines();
                assert_eq!(
                    lines.next().unwrap().unwrap(),
                    format!("GET {target} HTTP/1.1")
                );
                for line in lines {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let body = r#"{"ret":0,"raw_charge_bytes":100,"charge_bytes":92,"deploy_free_bytes":8,"periods":10,"p_max":10000,"fee_purity_floor":"50000000000","fee_full_u232":"46000000000000000","fee_discount_u232":null}"#;
                let body = if target.contains("charge_bytes=101") {
                    r#"{"ret":1,"code":"business_error"}"#
                } else {
                    body
                };
                if target.starts_with("/v2/") {
                    write!(socket,"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",body.len()).unwrap();
                } else {
                    write!(socket,"HTTP/1.1 {code} Result\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
                }
            }
        });
        assert_eq!(fetch_quote(&url, 100).unwrap().full_u232, 46000000000000000);
        assert_eq!(
            fetch_update_quote(&format!("{url}/v2/"), 100)
                .unwrap()
                .floor_purity,
            50000000000
        );
        assert!(fetch_quote(&url, 100).unwrap().discount_u232.is_none());
        assert!(fetch_quote(&format!("{url}/query/"), 100).is_ok());
        assert!(
            fetch_quote(&url, 101)
                .unwrap_err()
                .contains("business_error")
        );
        worker.join().unwrap();
    }

    #[test]
    fn storage_pricing_metadata_matches_the_request() {
        let mut v = serde_json::json!({"ret":0,"fee_purity_unit":232,"periods":10,"p_max":100,
            "fee_full_u232":"1000000","fee_discount_u232":null,"fee_purity_floor":"50000000000",
            "raw_charge_bytes":100,"charge_bytes":92,"deploy_free_bytes":8,"update_free_bytes":16});
        let read =
            |v: &serde_json::Value, n, op| parse_operation_quote(&v.to_string(), Some((n, op)));
        assert!(read(&v, 100, "deploy").is_ok());
        assert!(read(&v, 100, "update").is_err());
        assert!(read(&v, 101, "deploy").is_err());
        v["charge_bytes"] = 84.into();
        assert!(read(&v, 100, "update").is_ok());
        v["fee_purity_unit"] = 248.into();
        assert!(read(&v, 100, "update").is_err());
        assert_eq!(
            scale_u232(10u128.pow(28), 50_000_000_000, 100_000_000_000),
            2 * 10u128.pow(28)
        );
    }

    #[test]
    fn floor_is_required_and_decimal() {
        let mut v = serde_json::json!({"ret":0,"periods":10,"p_max":10,"fee_full_u232":"1000000","fee_discount_u232":null});
        assert!(parse_quote(&v.to_string()).is_err());
        for bad in ["", "+10", "-1", "1.2", "18446744073709551616"] {
            v["fee_purity_floor"] = bad.into();
            assert!(parse_quote(&v.to_string()).is_err());
        }
        for floor in [
            serde_json::json!(50000000000u64),
            serde_json::json!("50000000000"),
        ] {
            v["fee_purity_floor"] = floor;
            let quote = parse_quote(&v.to_string()).unwrap();
            assert_eq!(quote.floor_purity, 50000000000);
            assert_eq!(
                scale_u232(quote.full_u232, quote.floor_purity, 100000000000),
                2000000
            );
        }
    }

    #[test]
    fn parses_a_storage_fee_document() {
        let raw = r#"{"ret":0,"periods":10,"p_max":10000,"fee_full_u232":"10000","fee_discount_u232":"10","fee_purity_floor":"50000000000","next_periods_lo":10,"next_periods_hi":20}"#;
        let q = parse_quote(raw).unwrap();
        assert_eq!(q.periods, 10);
        assert_eq!(q.discount_u232, Some(10));
        let raw = r#"{"ret":0,"periods":10000,"p_max":10000,"fee_full_u232":"10000","fee_discount_u232":null,"fee_purity_floor":0}"#;
        let q = parse_quote(raw).unwrap();
        assert_eq!(q.discount_u232, None);
    }

    #[test]
    fn scales_a_floor_quote_up_to_the_transaction_purity() {
        assert_eq!(scale_u232(1_000_000, 10, 10), 1_000_000);
        assert_eq!(scale_u232(1_000_000, 10, 5), 1_000_000);
        let up = scale_u232(1_000_000, 10, 25);
        assert!(up >= 2_500_000, "{up}");
        assert_eq!(up % protocol::SETTLEMENT_SCALE, 0);
    }

    #[test]
    fn settle_price_reports_a_round_budget_that_never_converges() {
        // IA-DEPLOY-02, synthetic: purity keyed to the amount's encoding
        // width makes the price chase across the 1-byte/2-byte mantissa
        // boundary forever. The loop must spend its budget and hand back
        // the last round's move instead of silently pinning the price.
        let scale = protocol::SETTLEMENT_SCALE;
        let base = 255 * scale;
        let purity_of = |cost: &Amount| {
            let v = cost.to_unit_u128(protocol::FEE_PRICING_UNIT).unwrap();
            Ok(if v < 256 * scale {
                100_400u64
            } else {
                99_000u64
            })
        };
        // Trace: 255e6 lifts across the 2-byte boundary to 257e6; from the
        // big side the purity is at-or-below the floor, so scale_u232 hands
        // the quote back unchanged (255e6). The loop alternates and spends
        // its budget on 255e6 with the last move pending.
        let (cost, unsettled) = settle_price(base, 100_000, 4, purity_of).unwrap();
        assert_eq!(
            cost.to_unit_u128(protocol::FEE_PRICING_UNIT).unwrap(),
            255 * scale
        );
        assert_eq!(unsettled, Some(2 * scale));
    }

    #[test]
    fn settle_price_stops_on_convergence_and_reports_no_pending_move() {
        let scale = protocol::SETTLEMENT_SCALE;
        let base = 255 * scale;
        // First round lifts the price across the 2-byte encoding boundary;
        // the second round's purity is exactly the one that reproduces it.
        let purity_of = |cost: &Amount| {
            let v = cost.to_unit_u128(protocol::FEE_PRICING_UNIT).unwrap();
            Ok(if v < 256 * scale {
                1_004_000u64
            } else {
                1_007_843u64
            })
        };
        let (cost, unsettled) = settle_price(base, 1_000_000, 4, purity_of).unwrap();
        assert_eq!(
            cost.to_unit_u128(protocol::FEE_PRICING_UNIT).unwrap(),
            257 * scale
        );
        assert_eq!(unsettled, None);
    }

    #[test]
    fn quote_field_type_errors_are_reported_as_type_errors() {
        // IA-DEPLOY-04: a wrong-typed field used to carry the same
        // `missing {key}` wording as an absent one, sending debugging in
        // the wrong direction.
        let raw = r#"{"ret":0,"periods":"ten","p_max":10000,"fee_full_u232":"10000"}"#;
        let err = parse_quote(raw).unwrap_err();
        assert!(err.contains("periods is not an integer"), "{err}");
        assert!(err.contains("\"ten\""), "{err}");
        assert!(!err.contains("missing"), "{err}");

        let raw = r#"{"ret":0,"periods":10,"p_max":10000,"fee_full_u232":10000}"#;
        let err = parse_quote(raw).unwrap_err();
        assert!(err.contains("fee_full_u232 is not a string"), "{err}");
        assert!(!err.contains("missing"), "{err}");

        let raw = r#"{"ret":0,"periods":10,"fee_full_u232":"10000"}"#;
        let err = parse_quote(raw).unwrap_err();
        assert!(
            err.contains("storage fee response is missing p_max"),
            "{err}"
        );

        let raw = r#"{"ret":0,"periods":10,"p_max":10000}"#;
        let err = parse_quote(raw).unwrap_err();
        assert!(
            err.contains("storage fee response is missing fee_full_u232"),
            "{err}"
        );
    }
}

#[cfg(all(test, feature = "simulation"))]
#[test]
fn mainnet_exports_match_development_chain_wire() {
    use crate::{txbuild, vm::contract::Contract};
    use base::types::{TxProtocol, TxSign};
    use field::Encode;
    let by = Address::default();
    let to = Address::from([1u8; Address::SIZE]);
    let fee = Amount::mei(1);
    let cost = Amount::mei(2);
    let sto = Contract::new().into_sto();
    let edit = ContractEdit::default();
    let pairs = [
        (
            assemble_deploy_tx(
                by,
                &fee,
                17,
                1000,
                cost.clone(),
                1,
                vec![1],
                sto.clone(),
                &crate::test_address_policy(),
            ),
            txbuild::assemble_deploy_tx(by, &fee, 17, 1000, cost.clone(), 1, vec![1], sto),
        ),
        (
            assemble_update_tx(
                by,
                &fee,
                17,
                1000,
                cost.clone(),
                to,
                edit.clone(),
                &crate::test_address_policy(),
            ),
            txbuild::assemble_update_tx(by, &fee, 17, 1000, cost, to, edit),
        ),
    ];
    for (export, simulated) in pairs {
        let (export, simulated) = (export.unwrap(), simulated.unwrap());
        assert_eq!(export.encode(), simulated.encode());
        assert_eq!(export.id(), simulated.id());
        assert_eq!(export.hash(), simulated.hash());
        assert_eq!(
            export.fee_purity(&crate::test_address_policy()),
            simulated.fee_purity(&crate::test_address_policy())
        );
    }
}
