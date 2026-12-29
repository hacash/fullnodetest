#[cfg(test)]
mod amount_literal_tests;

#[cfg(test)]
mod c8_section_const_tests;

#[cfg(test)]
mod parse_tests;

#[cfg(test)]
mod tests;

// `binding_hits_fold` has no release-face consumer (only the burn_wire_tests
// pin reaches it through this path), so it re-exports under `cfg(test)` only.
#[cfg(test)]
pub(crate) use resolve::binding_hits_fold;
