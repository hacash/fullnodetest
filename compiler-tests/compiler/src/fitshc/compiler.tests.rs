#[cfg(test)]
mod compiler_tests;

#[cfg(test)]
mod t2_external_body_tests;

#[cfg(test)]
mod t3_header_call_tests;

#[cfg(test)]
mod t5_only_fn_tests;

#[cfg(test)]
mod t6m_multi_contract_header_tests;

#[cfg(test)]
mod wp2_defensive_tests;

/// ```compile_fail,E0061
/// fitsh_compiler::fitshc::compile("contract C {}");
/// ```
#[allow(dead_code)]
struct DocExample6;
