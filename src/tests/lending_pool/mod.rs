use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    flow::register(registry);
}

pub mod flow;
