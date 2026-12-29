#[cfg(test)]
mod tests {
    use super::*;

    /// The L1 cap numbers are consensus constants: pin them.
    #[test]
    fn l1_defaults_are_pinned() {
        let cap = SpaceCap::new(0);
        assert_eq!(cap.value_size, 1280);
        assert_eq!(cap.call_data_size, 5120);
        assert_eq!(cap.tuple_length, 32);
        assert_eq!(cap.compo_length, 128);
        assert_eq!(cap.storage_period, 100);
        assert_eq!(cap.storage_live_max_periods, 30000);
        assert_eq!(cap.storage_recv_max_periods, 3000);
        assert_eq!(cap.stack_slot, 256);
        assert_eq!(cap.local_slot, 256);
        assert_eq!(cap.heap_segment, 64);
        assert_eq!(cap.heap_grow_segment, 16);
        assert_eq!(cap.global, 40);
        assert_eq!(cap.memory, 24);
        assert_eq!(cap.kv_key_size, 128);
        assert_eq!(cap.status_pure_size, 128);
        assert_eq!(cap.log_size, 9600);
        assert_eq!(cap.contract_size, 65535);
        assert_eq!(cap.function_size, 16383);
        assert_eq!(cap.inherit, 12);
        assert_eq!(cap.library, 64);
        assert_eq!(cap.reentry_level, 1);
        assert_eq!(cap.calc_mem_kib_max, 64);
        assert_eq!(cap.calc_image_max, 16383);
        assert_eq!(cap.storage_live_max_blocks(), 3_000_000);
        assert_eq!(cap.storage_recv_max_blocks(), 300_000);
    }
}

/// ```compile_fail,E0061
/// vmwire::rt::NativeFnEnv::new(&vmwire::rt::SpaceCap::new(0));
/// ```
#[allow(dead_code)]
struct DocExample1;
