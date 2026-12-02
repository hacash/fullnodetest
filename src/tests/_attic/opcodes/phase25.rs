use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
mod unit_tests {
    use vm::rt::SpaceCap;

    #[test]
    fn mach_4_ir_vs_bytecode() {

        let src =
            "pragma fitsh 1.0.0\ncontract C{\nfunction external ircode f()->u64{return 42}\n}";
        let (contract, _, _) = crate::testing::compile_fitsh_contract(src).expect("compile");
        let sto = contract.into_sto();
        let codes = sto.userfuncs.as_list();
        eprintln!(
            "MACH.4: {} functions, code_type check via compile",
            codes.len()
        );
        assert!(codes.len() > 0, "should have at least one function");
    }

    #[test]
    fn mach_4b_non_ircode_contract() {

        let src = "pragma fitsh 1.0.0\ncontract C{\nfunction external bytecode f(a:u64)->u64{return a}\n}";
        match crate::testing::compile_fitsh_contract(src) {
            Ok(_) => eprintln!("MACH.4b: bytecode function compiles"),
            Err(e) => eprintln!("MACH.4b: {}", e),
        }
    }

    #[test]
    fn mach_5_spacecap_defaults() {
        let cap = SpaceCap::new(1);
        eprintln!(
            "MACH.5: value_size={} stack_slot={} local_slot={} call_depth={} kv_key_size={}",
            cap.value_size, cap.stack_slot, cap.local_slot, cap.call_depth, cap.kv_key_size
        );
        assert!(cap.value_size > 0);
        assert!(cap.stack_slot >= 256);
        assert!(cap.local_slot >= 256);
    }

    #[test]
    fn mach_5b_spacecap_limits() {

        let cap = SpaceCap::new(1);
        assert!(
            cap.call_depth <= 64,
            "call_depth should be <= 64, got {}",
            cap.call_depth
        );
        assert!(cap.storage_period >= 100, "storage_period should be >= 100");
        eprintln!("MACH.5b: all limits within expected ranges");
    }

    #[test]
    fn mach_6_gas_extra_limits() {
        use vm::rt::GasExtra;
        let gx = GasExtra::new(1);
        eprintln!(
            "MACH.6: compute_limit={} resource_limit={} storage_limit={}",
            gx.compute_limit, gx.resource_limit, gx.storage_limit
        );
        assert!(gx.compute_limit > 0);
        assert!(gx.resource_limit > 0);
    }

    #[test]
    fn mach_7_large_function() {

        let mut ops = String::new();
        for i in 0..100 {
            ops.push_str(&format!("var x{} = {} as u64; ", i, i));
        }
        ops.push_str("return 0");
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C{{\nfunction external ircode f()->u64{{{}}}\n}}",
            ops
        );
        match crate::testing::compile_fitsh_contract(&src) {
            Ok(_) => eprintln!("MACH.7: 100-var function compiled"),
            Err(e) => eprintln!("MACH.7: {}", e),
        }
    }

    #[test]
    fn mach_8_zero_code_body() {

        let src1 = "pragma fitsh 1.0.0\ncontract C{\nfunction external ircode f()->u64{}\n}";
        match crate::testing::compile_fitsh_contract(src1) {
            Ok(_) => eprintln!("MACH.8a: empty ircode body compiled"),
            Err(e) => eprintln!("MACH.8a: {}", e),
        }
    }

    #[test]
    fn mach_8b_minimal_body() {

        let src = "pragma fitsh 1.0.0\ncontract C{\nfunction external ircode f()->u64{return 0}\n}";
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "minimal body must compile"
        );
    }

    #[test]
    fn mach_runtime_pool() {
        let pool = vm::global_runtime_pool();
        let stats = pool.contract_cache().stats();
        eprintln!(
            "Machine: cache_enabled={} max_bytes={} used_bytes={}",
            stats.enabled, stats.max_bytes, stats.used_bytes
        );

    }

    #[test]
    fn mach_cache_configure() {

        vm::configure_contract_cache(vm::machine::ContractCacheConfig {
            max_bytes: 1024 * 1024,
            ..vm::machine::ContractCacheConfig::default()
        });
        let pool = vm::global_runtime_pool();
        let stats = pool.contract_cache().stats();
        eprintln!(
            "Machine: after configure: enabled={} max_bytes={}",
            stats.enabled, stats.max_bytes
        );

        assert!(stats.max_bytes > 0);
    }
}
