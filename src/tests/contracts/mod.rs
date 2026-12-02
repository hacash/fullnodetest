pub mod call;
pub mod deploy;
pub mod hacd_protocol;
pub mod string_map_parser;
pub mod update;

use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    deploy::register(registry);
    update::register(registry);
    call::register(registry);
    hacd_protocol::register(registry);
    string_map_parser::register(registry);
}
