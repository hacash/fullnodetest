use super::*;

#[test]
fn shared_transfers_and_chain_actions_form_one_enum() {
    let kinds: Vec<u16> = Action::BINDINGS
        .iter()
        .map(|binding| binding.kind)
        .collect();
    assert_eq!(
        &kinds[..13],
        &[1, 5, 6, 7, 8, 10, 11, 12, 13, 14, 17, 18, 19],
    );
    assert_eq!(
        &kinds[13..19],
        &[0x0401, 0x0402, 0x0411, 0x0412, 0x0413, 0x0414],
    );

    let extra = Action::Extra9Probe(Extra9Probe::new(Uint1::from(7)));
    let encoded = extra.encode();
    let (decoded, used) = Action::decode(
        &encoded,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )
    .unwrap();
    assert_eq!(used, encoded.len());
    assert!(matches!(decoded, Action::Extra9Probe(_)));
    assert_eq!(decoded.binding().kind, 0x0501);
}

#[test]
fn default_prelude_tx_wire_and_execute() {
    let a = addr_of(&acc(5));
    let tx = protocol::prelude::DefaultPreludeTx::new(
        a,
        Amount::mei(2),
        field::Fixed16::DEFAULT,
        Hash::DEFAULT,
    );
    let wire = tx.encode();
    assert_eq!(wire[0], base::types::TX_TYPE_PRELUDE, "type 0 body");
    let (back, used) = protocol::prelude::DefaultPreludeTx::decode(
        &wire,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )
    .unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(back.encode(), wire);

    // Execute credits the reward to the address.
    let mut ctx = flow_ctx(&a, 0);
    protocol::exec::execute_prelude_default(&tx, &mut ctx).unwrap();
    assert_eq!(balance(&mut ctx, &a), Amount::mei(2));
}

/// The three locked mainnet vectors (old `std_tx_golden_vectors`): decode the
/// full wire with the real action enum (kind dispatch, AddrOrPtr, Amount wire,
/// SignW2), check both hash mirrors and re-encode byte-for-byte.
#[test]
fn golden_std_tx_vectors_roundtrip_through_the_real_action_enum() {
    use base::types::{Transaction as BTrans, TxProtocol as _, TxSign as _};
    use fixtures::tx::STD_TX_VECTORS;
    use fixtures::{hex_decode, hex_encode};

    assert_eq!(STD_TX_VECTORS.len(), 3);
    for v in STD_TX_VECTORS {
        for (hex, label) in [(v.unsigned_hex, "unsigned"), (v.signed_hex, "signed")] {
            let bytes = hex_decode(hex);
            let (decoded, used) = <BTrans<Action, PreludeNoAction> as field::Decode<
                chain_policy::DecodeContext,
            >>::decode(
                &bytes,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap_or_else(|e| panic!("{} {label}: decode failed: {}", v.name, e.msg));
            assert_eq!(used, bytes.len(), "{} {label}: exact consumption", v.name);
            match &decoded {
                BTrans::Standard(std) => {
                    assert_eq!(std.ty(), v.tx_type, "{} {label}: ty", v.name);
                    assert_eq!(
                        hex_encode(&std.encode()),
                        hex,
                        "{} {label}: re-encode equals wire",
                        v.name
                    );
                    assert_eq!(
                        hex_encode(std.id().as_ref()),
                        v.id_hex,
                        "{} {label}: hash()",
                        v.name
                    );
                    assert_eq!(
                        hex_encode(std.hash().as_ref()),
                        v.hash_hex,
                        "{} {label}: hash()",
                        v.name
                    );
                }
                BTrans::Prelude(_) => panic!("{}: expected a standard tx", v.name),
            }
        }
    }
}
