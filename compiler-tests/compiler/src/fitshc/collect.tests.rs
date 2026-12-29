#[cfg(test)]
mod collect_tests;

// Test-side glob (`use super::*` in collect_tests) picks up the pre-scan
// vocabulary through these imports.
#[cfg(test)]
use crate::lang::Tokenizer;

#[cfg(test)]
use crate::rt::{FnParamShape, TokenSpan, calc_func_sign};

#[cfg(test)]
use std::collections::HashMap;

#[cfg(test)]
pub(crate) use decl_scan::scan_func_shapes_with_rv64im;

// --- block structure + cross-contract check tables ---
#[cfg(test)]
pub(crate) use headers::contract_block_ranges;
