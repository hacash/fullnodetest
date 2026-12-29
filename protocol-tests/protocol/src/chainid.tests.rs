#[cfg(test)]
mod tests {
    use super::*;

    /// Identity types are plain newtype wrappers; the tx domain is 0x01.
    #[test]
    fn identity_shape() {
        let id = ChainId(0x0000_de00);
        let dom = SignatureDomain(SIGN_DOMAIN_TX);
        assert_eq!(id.0, 0x0000de00);
        assert_eq!(dom.0, 1);
        assert_ne!(ChainId(1), ChainId(2));
    }
}
