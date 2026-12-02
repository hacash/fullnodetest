pub fn fullnode(cnfpath: &str) {
    use std::path::Path;
    use std::sync::Arc;

    let path = Path::new(cnfpath);
    let config = match app::fullnode::config::load(path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("[Fullnode] load config failed: {error}");
            return;
        }
    };
    let registry = match app::standard_registry_with_params(&crate::minter::TESTNET_PARAMS) {
        Ok(registry) => Arc::new(registry),
        Err(error) => {
            eprintln!("[Fullnode] build execution registry failed: {error}");
            return;
        }
    };
    let mut mint_conf = config.mint;

    mint_conf.chain_id = base::ChainId::new(1);
    let consensus = match crate::minter::TestnetConsensus::create(
        registry.as_ref(),
        mint_conf,
        config.miner,
    ) {
        Ok(consensus) => Arc::new(consensus),
        Err(error) => {
            eprintln!("[Fullnode] build testnet consensus failed: {error}");
            return;
        }
    };
    let fullnode = match app::fullnode::Fullnode::open_with(
        path,
        None,
        registry,
        consensus,
    ) {
        Ok(fullnode) => fullnode,
        Err(error) => {
            eprintln!("[Fullnode] assemble failed: {error}");
            return;
        }
    };
    if let Err(error) = fullnode.run() {
        eprintln!("[Fullnode] run failed: {error}");
    }
}
