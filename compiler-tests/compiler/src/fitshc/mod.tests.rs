#[cfg(test)]
mod burn_tests;

#[cfg(test)]
mod c2_checks_tests;

#[cfg(test)]
mod c3_fold_tests;

#[cfg(test)]
mod c8_const_tests;

#[cfg(test)]
mod c9_wire_tests;

#[cfg(test)]
mod characterization_assert_lines_runtime_tests;

#[cfg(test)]
mod container_type_tests;

#[cfg(test)]
mod grammar_consistency_tests;

#[cfg(test)]
mod guard_level_tests;

#[cfg(test)]
mod header_gate_tests;

#[cfg(test)]
mod keyword_byte_stability_tests;

#[cfg(test)]
mod keyword_gate_tests;

#[cfg(test)]
mod l1_modeling_tests;

#[cfg(test)]
mod min_cast_tests;

#[cfg(test)]
mod struct_value_tests;

/// Shared test-helper layer for the suites above (see the module doc).
#[cfg(test)]
pub(crate) mod tests_common;

#[cfg(test)]
mod unit_splice_tests;

#[cfg(test)]
mod untyped_params_tests;

#[cfg(test)]
mod var_pin_tests;

#[cfg(test)]
mod wp5_assert_lines_tests;

#[cfg(test)]
mod diagnostics;
