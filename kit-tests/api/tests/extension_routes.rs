//! Compile check: all shared routes must accept the same arbitrary network extension.
use base::{action::ActionDescribe, ActionOf};
use chain::ChainConfig;
use node::{
    network::{BlockAnnouncements, ExtensionObject},
    transactions::NodeTransactions,
    LocalChain, Node, NodeConfig,
};
use node_api::{EventProfile, TxInput, Wallet};
use std::sync::Arc;

#[allow(dead_code)]
fn register<C, N, X>(
    node: Arc<Node<N>>,
    txs: Arc<NodeTransactions<C, X>>,
    blocks: BlockAnnouncements<LocalChain<C, X>>,
    input: Arc<TxInput<C>>,
    wallet: Wallet<C, X>,
) where
    C: ChainConfig + 'static,
    ActionOf<C::Engine>: ActionDescribe,
    X: ExtensionObject,
    N: NodeConfig<Chain = LocalChain<C, X>> + 'static,
{
    let mut routes = node_api::routes();
    let events = EventProfile::default();
    node_api::status(
        &mut routes,
        node.clone(),
        1,
        events,
        100,
        || 0,
        |_, _, _| Ok(Default::default()),
    );
    node_api::pool(&mut routes, txs.clone(), 100);
    node_api::submit_block(&mut routes, node.clone(), Some(blocks), None);
    node_api::transactions::register(
        &mut routes,
        node.reader().clone(),
        txs.clone(),
        |_, _| {},
        100,
        events,
    );
    node_api::operations::register(
        &mut routes,
        node,
        txs,
        input,
        wallet,
        events,
        |_, _| {},
        |_, run| run(None),
    );
}
