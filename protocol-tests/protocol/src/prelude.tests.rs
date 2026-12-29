#[cfg(test)]
mod tests {
    use super::*;

    /// Wire shape of spec §5.2: ty(0) ‖ address(21) ‖ reward ‖ Fixed16 ‖ 32.
    #[test]
    fn wire_shape_and_roundtrip() {
        let tx = DefaultPreludeTx::default();
        assert_eq!(tx.ty, 0);
        let bytes = tx.encode();
        assert_eq!(bytes[0], 0);
        assert_eq!(bytes.len(), 1 + 21 + tx.reward.size() + 16 + 32);
        let (back, used) =
            DefaultPreludeTx::decode(&bytes, crate::test_policy().context()).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(back, tx);

        let mut wrong_ty = bytes.clone();
        wrong_ty[0] = 1;
        assert!(DefaultPreludeTx::decode(&wrong_ty, crate::test_policy().context()).is_err());
    }

    /// Hash mirrors: hash = sha3(full encoding), hash = id
    /// (spec §7.1 type 0 row).
    #[test]
    fn hash_mirrors() {
        let tx = DefaultPreludeTx::new(
            Address::default(),
            Amount::mei(2),
            Fixed16::DEFAULT,
            Hash::DEFAULT,
        );
        assert_eq!(tx.id().as_array(), &sys::calculate_hash(tx.encode()));
        assert_eq!(tx.hash(), tx.id());
        assert!(tx.verify_signature(&crate::test_policy()).is_err());
        assert_eq!(
            tx.verify_signature(&crate::test_policy()).unwrap_err().msg,
            "cannot verify signature on prelude tx"
        );
        assert!(tx.req_sign(&crate::test_policy()).unwrap().is_empty());
        assert!(tx.is_block_prelude());
        assert_eq!(tx.mempool_policy(), MempoolPolicy::Forbidden);
        assert_eq!(tx.block_reward().unwrap(), &Amount::mei(2));
        assert_eq!(tx.reward, Amount::mei(2));
        assert_eq!(
            DefaultPreludeTx::default().reward,
            Amount::mei(1),
            "default reward is 1 mei"
        );
        assert_eq!(tx.fee_got(), Amount::zero());
        assert_eq!(tx.author(), Some(tx.address));
    }
}
