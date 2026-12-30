#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_decoder_applies_the_consumer_policy_and_requires_exact_bytes() {
        let reward = EventData::Reward {
            receiver: Address::from([3; 21]),
            amount: Amount::mei(1),
        };
        let mut event = Event::new(ActionPath::default(), reward.clone());
        let narrow =
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
        let wide =
            chain_policy::ChainPolicy::from_bits(9, chain_policy::Signer::Version(0)).unwrap();
        assert!(EventData::decode(&event, narrow.context()).is_err());
        assert_eq!(EventData::decode(&event, wide.context()).unwrap(), reward);
        event.data.push(0);
        assert!(EventData::decode(&event, wide.context()).is_err());
        event.kind.version += 1;
        assert_eq!(
            EventData::decode(&event, narrow.context()).unwrap(),
            EventData::Extension {
                kind: event.kind,
                data: event.data
            }
        );
    }

    #[test]
    fn standard_events_round_trip_without_external_dictionaries() {
        let address = Address::from([0; 21]);
        let asset = TransferAsset::Hac(Amount::mei(4));
        let policy =
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
        for value in [
            EventData::AstIf { condition: false },
            EventData::AstIf { condition: true },
            EventData::AstSelect {
                count: 256,
                selected: vec![1; 32],
            },
            EventData::Transfer {
                transfer: ResolvedTransfer {
                    from: address,
                    to: address,
                    asset: asset.clone(),
                    action_kind: 1,
                },
            },
            EventData::TexDirected {
                kind: 4,
                repeat: 1,
                cell: 258,
                from: address,
                to: address,
                asset: asset.clone(),
            },
            EventData::TexEscrow {
                kind: 5,
                repeat: 2,
                cell: 3,
                owner: address,
                pay: true,
                value: TexValue::DiamondCount(8192),
            },
            EventData::TexEscrow {
                kind: 6,
                repeat: 1,
                cell: 2,
                owner: address,
                pay: false,
                value: TexValue::Asset(asset.clone()),
            },
            EventData::TexDelivery {
                from: address,
                to: address,
                asset: asset.clone(),
            },
            EventData::Fee {
                payer: address,
                paid: Amount::mei(5),
                received: Amount::mei(1),
            },
            EventData::GasFee {
                payer: address,
                escrow: Amount::mei(6),
                refund: Amount::mei(2),
                burned: Amount::mei(4),
            },
            EventData::Burn {
                owner: address,
                asset,
                kind: 0xfffe,
            },
            EventData::FeeCredit {
                receiver: address,
                amount: Amount::mei(1),
            },
            EventData::Log(LogEntry {
                topic: "application".into(),
                data: vec![0, 255],
            }),
        ] {
            let event = Event::new(ActionPath::from_slice(&[0, 1]), value.clone());
            assert_eq!(EventData::decode(&event, policy.context()).unwrap(), value);
        }
    }

    #[test]
    fn miner_burn_classifies_and_preserves_wide_amounts() {
        let policy =
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
        let mut addr = [0; 21];
        addr[20] = 1;
        let miner = Address::from(addr);
        let dust = Amount::small(1, 0);
        let gross = Amount::mei(25).add_exact(&dust).unwrap();
        for kind in [BURN_REWARD_KIND, BURN_FEE_CREDIT_KIND] {
            assert!(EventData::miner_burn(miner, &gross, Amount::zero(), kind).is_none());
            for (owner, loss, expected_kind, expected_amount) in [
                (miner, dust.clone(), BURN_MINER_PRECISION_KIND, dust.clone()),
                (base::BLACKHOLE_ADDR, Amount::zero(), kind, gross.clone()),
            ] {
                let burn = EventData::miner_burn(owner, &gross, loss, kind).unwrap();
                let event = Event::new(ActionPath::default(), burn);
                assert_eq!(
                    EventData::decode(&event, policy.context()).unwrap(),
                    EventData::Burn {
                        owner,
                        kind: expected_kind,
                        asset: TransferAsset::Hac(expected_amount)
                    }
                );
            }
        }
    }
}

#[test]
fn gas_settlement_checks_explicit_and_derived_refunds_in_exact_units() {
    let policy = chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
    let decode = |escrow, burned, refund| {
        let event = Event::new(
            ActionPath::default(),
            EventData::GasFee {
                payer: Address::default(),
                escrow,
                burned,
                refund,
            },
        );
        EventData::decode(&event, policy.context())
    };
    let one = Amount::mei(1);
    assert!(decode(one.clone(), one.clone(), Amount::mei(3)).is_err());
    assert!(decode(one.clone(), Amount::mei(2), Amount::zero()).is_err());
    assert!(decode(one.clone(), Amount::zero(), Amount::zero()).is_err());
    assert!(decode(Amount::from("-1").unwrap(), Amount::zero(), Amount::zero()).is_err());
    assert!(decode(one.clone(), one.clone(), Amount::zero()).is_ok());
    assert!(decode(
        one,
        Amount::from("0.999999999999999999").unwrap(),
        Amount::from("0.000000000000000001").unwrap()
    )
    .is_ok());
}
