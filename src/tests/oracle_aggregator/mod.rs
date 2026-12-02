use crate::testing::*;

pub mod flow;

pub fn register(registry: &mut TestRegistry) {
    flow::register(registry);
}
