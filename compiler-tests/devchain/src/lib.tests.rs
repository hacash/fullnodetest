/// The fixed dev producer address (privkey version; genesis credits it).
#[cfg(all(test, feature = "mainnet"))]
const DEV_PRODUCER_HEX: &str = "006465762d70726f64756365722d30303030303100";

#[cfg(all(test, feature = "mainnet"))]
mod tests {
    use super::*;
    #[cfg(feature = "execute")]
    use std::sync::Arc;

    #[test]
    fn wire_aliases_match_the_dev_protocol() {
        let _: Option<ChainAction> = None::<Action>;
        let _: Option<DevPrelude> = None::<Prelude>;
        let _: Option<base::types::Transaction<ChainAction, DevPrelude>> = None::<Transaction>;
        let _: Option<base::types::StandardTx<ChainAction>> = None::<StandardTx>;
        let _: Option<base::types::TxRef<ChainAction, DevPrelude>> = None::<TxRef>;
        let _: Option<base::types::TxPkg<ChainAction, DevPrelude>> = None::<TxPkg>;
        let _: Option<base::types::Block<ChainAction, DevPrelude>> = None::<Block>;
        let _: Option<base::types::BlockRef<ChainAction, DevPrelude>> = None::<BlockRef>;
        let _: Option<base::types::BlockPkg<ChainAction, DevPrelude>> = None::<BlockPkg>;
    }

    #[cfg(feature = "execute")]
    #[test]
    fn execute_aliases_open_the_dev_chain() {
        let config = configured::DevConfig::new(crate::test_address_policy()).unwrap();
        let engine: Arc<Engine> =
            Engine::open(config, engine::memstore::MemStorage::new()).unwrap();
        let chain: Chain = configured::attach_chain(engine).unwrap();
        let head = chain.reader().block(None).unwrap().unwrap();
        assert_eq!(head.block().header.height, 0);
    }

    #[test]
    fn identity_constants() {
        let p = dev_producer(&crate::test_address_policy());
        assert!(crate::test_address_policy().is_signer(&p));
        assert_eq!(sys::ToHex::to_hex(p.as_ref()), DEV_PRODUCER_HEX);
        assert_eq!(DEV_CHAIN_ID, 0x0000de00);
        assert_eq!(DEV_MAGIC, 0xDE007A6E);
        assert_eq!(PRELUDE_AMOUNT, 1_000_000);
    }
}

#[cfg(test)]
pub(crate) fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
