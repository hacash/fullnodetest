#[cfg(test)]
mod tests {
    use super::*;
    use crate::mainnet::state::{MintState, MintStateRead};
    use base::state::{LayeredState, MemState, StateRead as _};
    use std::sync::Arc;

    fn addr(n: u8) -> field::Address {
        let mut bytes = [0u8; 21];
        bytes[0] = 1;
        bytes[20] = n;
        field::Address::from(bytes)
    }

    fn record(left_amount: u64, right_amount: u64) -> ChannelSto {
        opening_channel(
            (addr(1), field::Amount::mei(left_amount)),
            (addr(2), field::Amount::mei(right_amount)),
            7,
            field::Uint4::from(1),
        )
    }

    /// The channel key prefix byte is 0x0C (byte-exact old namespace).
    #[test]
    fn channel_key_prefix_is_0x0c() {
        let id = ChannelId::from([1u8; 16]);
        let key = ChannelView::key(&id);
        assert_eq!(key[0], 0x0C);
        assert_eq!(key.len(), 17);
        assert_eq!(CHANNEL_KEY_PREFIX, 0x0C);
        // The state module writes the same key.
        let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
        ChannelView::new(&mut st).set(&id, &record(4, 0)).unwrap();
        assert!(st.get(&channel_key(&id)).unwrap().is_some());
        assert_eq!(
            MintStateRead::wrap(&st).channel(&id).unwrap().unwrap(),
            record(4, 0)
        );
    }

    #[test]
    fn open_then_closed_hides_the_record() {
        let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
        let id = ChannelId::from([1u8; 16]);
        let record = record(4, 0);
        {
            let mut view = ChannelView::new(&mut st);
            assert_eq!(view.get_open(&id).unwrap(), None);
            view.set(&id, &record).unwrap();
            assert_eq!(view.get_open(&id).unwrap(), Some(record.clone()));
            assert_eq!(view.get(&id).unwrap(), Some(record.clone()));
            view.set_closed(&id, record.clone(), 9);
            assert_eq!(view.get_open(&id).unwrap(), None);
        }
        // The closed record survives with its status and close height.
        let raw = st.get(&ChannelView::key(&id)).unwrap().unwrap();
        let (closed, used) = ChannelSto::decode(&raw, crate::test_policy().context()).unwrap();
        assert_eq!(used, raw.len());
        assert_eq!(closed.status, CHANNEL_STATUS_AGREEMENT_CLOSED);
        assert_eq!(closed.close_height.uint(), 9);
        assert_eq!(closed.left_bill.balance.hacash, field::Amount::mei(4));
        // Visible through the mint state read half too.
        assert_eq!(MintStateRead::wrap(&st).channel(&id).unwrap(), Some(closed));
    }

    #[test]
    fn short_record_is_state_decode_failed() {
        let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
        let id = ChannelId::from([2u8; 16]);
        st.set(&ChannelView::key(&id), vec![0u8; 5]);
        let e = ChannelView::new(&mut st).get_open(&id).unwrap_err();
        assert!(e.is(codes::STATE_DECODE_FAILED), "got {:?}", e);
        // Deletion empties the table slot.
        MintState::wrap(&mut st).channel_del(&id);
        assert!(ChannelView::new(&mut st).get(&id).unwrap().is_none());
    }
}
