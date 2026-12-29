//! replay-host library: the E-B2 acceptance executor. The `replay-host`
//! binary is a thin CLI over [`run::run`]; the library surface exists so
//! the integration tests drive the same paths.

#![forbid(unsafe_code)]

pub mod compare;
pub mod history;
pub mod run;
pub mod source;
pub mod store;
pub mod test_support;
