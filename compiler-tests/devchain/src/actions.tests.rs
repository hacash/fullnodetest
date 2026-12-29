#[cfg(test)]
use protocol::guard::Message;

#[cfg(test)]
use protocol::transfer::TransferHacTo;

#[cfg(test)]
mod tests {
    use super::*;
    use base::action::ActionConf;
    use base::action::AddrOrPtr;
    use field::Address;
    use field::Amount;
    use field::{Decode, Encode};

    #[test]
    fn listed_kinds_decode_and_roundtrip() {
        let mut b = [2u8; 21];
        b[0] = 0u8;
        let to = AddrOrPtr::Addr(Address::from(b));
        let pay = TransferHacTo::new(to, Amount::mei(4));
        let encoded = pay.encode();
        let (decoded, used) =
            ChainAction::decode(&encoded, crate::test_address_policy().context()).unwrap();
        assert_eq!(used, encoded.len());
        assert_eq!(decoded.encode(), encoded, "re-encode roundtrip");
        assert!(matches!(&decoded, ChainAction::TransferHacTo(_)));
        assert_eq!(decoded.kind(), protocol::consts::KIND_TRANSFER_HAC_TO);
        assert_eq!(decoded.scope(), base::action::ActScope::CALL);

        // Guard actions share the same wire dispatch.
        let msg = Message::new(field::BytesW1::from(b"dev-message-0001".to_vec()).unwrap());
        let (m, _) =
            ChainAction::decode(&msg.encode(), crate::test_address_policy().context()).unwrap();
        assert_eq!(m.kind(), 0x0401);
        assert!(
            ChainAction::decode(&[0x77, 0x77, 0x00], crate::test_address_policy().context())
                .is_err(),
            "unlisted kind"
        );
    }
}
