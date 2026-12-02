use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    deploy::register(registry);
    flow::register(registry);
    asset_hac::register(registry);
    stable_asset::register(registry);
}

pub mod asset_hac;
pub mod deploy;
pub mod flow;
pub mod stable_asset;
