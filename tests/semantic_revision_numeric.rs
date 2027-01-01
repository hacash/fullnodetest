//! Independent signed NUM continuations, including alternate deployments
//! when the original PayableHAC or pure routine must change.
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/contracts/revision_numeric.rs"]
mod numeric;
#[path = "semantic/observer.rs"]
mod observer;
#[path = "semantic/support.rs"]
mod s;
