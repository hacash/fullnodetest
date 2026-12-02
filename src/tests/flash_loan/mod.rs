use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    deploy::register(registry);
    flow::register(registry);
}

pub mod deploy;
pub mod flow;
