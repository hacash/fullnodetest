pub mod errors;
pub mod limits;
pub mod overflow;

use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    overflow::register(registry);
    limits::register(registry);
    errors::register(registry);
}
