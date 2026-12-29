//! Shared test adapters for the new HVM/RV64 APIs.

/// Run a verified calc container with the host AOT mount enabled. The public
/// `CalcFnObj` owns the interpreter/AOT lockstep check; callers still assert
/// their corpus-specific result and trap code.
#[cfg(all(feature = "calc-aot", target_arch = "x86_64"))]
pub fn run_aot(
    container: rv64::container::CalcContainer,
    input: &[u8],
    cycles: u64,
) -> rv64::CalcExec {
    let host = rv64::CalcHostConfig::new().with_aot_mount(true);
    let fun = rv64::CalcFnObj::build_with_host(container, host)
        .expect("verified calc container mounts AOT");
    fun.run(
        input,
        rv64::CalcRunLimits {
            cycles,
            resource: -1,
            deadline: None,
        },
    )
}
