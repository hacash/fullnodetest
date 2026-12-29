/// ```ignore
/// base::chain_types! {
///     config: Mainnet,
///     action: MainnetAction,
///     prelude: CoinbaseTx,
///     engine,
///     #[cfg(feature = "chain")]
///     chain: MainnetChain,
///     node("node"): node_config::MainnetNetworkConfig,
/// }
/// ```
#[allow(dead_code)]
struct DocExample0;
