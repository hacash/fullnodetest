pub mod asset;
pub mod hac;
pub mod hacd;
pub mod sat;
pub mod tex;

use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    hac::register(registry);
    sat::register(registry);
    hacd::register(registry);
    asset::register(registry);
    tex::register(registry);
}
