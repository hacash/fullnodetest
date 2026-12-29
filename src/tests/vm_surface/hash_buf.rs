use super::*;
use crate::testing::contracts::vm_hash_buf_contract;

const CONTRACT: &str = "VmHashBuf";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_hash_buf_contract())]
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.6.1",
            "hash prefix agrees with sha2",
            "sha2_prefix_u64 and sha2_prefix_u160 are the leading bytes of the full digest",
            "hash_prefix_agrees_with_sha2",
        ),
        (
            "VMS.6.2",
            "buffer uint fields",
            "buf_u16 / buf_u32 / buf_u64 read a big-endian field at a byte offset",
            "buf_uint_fields",
        ),
        (
            "VMS.6.3",
            "buffer address body",
            "buf_address reads a raw 21 byte address body out of a mixed buffer",
            "buf_address_reads_raw_body",
        ),
        (
            "VMS.6.4",
            "buffer scan finds a record",
            "buf_scan_u32 reports the byte offset of the first record whose leading u32 matches",
            "buf_scan_finds_first_match",
        ),
        (
            "VMS.6.5",
            "buffer scan misses are answers",
            "a missing key and a zero count answer (0, false) instead of reverting",
            "buf_scan_misses_are_answers",
        ),
    ];

    for (id, name, description, function) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmHashBuf");
        steps.extend(assert_returns_one(CONTRACT, function, description));
        register_success(registry, id, name, description, contract(), steps);
    }

    let revert_cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.6.6",
            "buf_u16 rejects a window past the end",
            "buf_u16_offset_past_end",
            "NativeFuncError(601): buf_u16 range out of bounds",
        ),
        (
            "VMS.6.7",
            "buf_u32 rejects a window past the end",
            "buf_u32_offset_past_end",
            "NativeFuncError(601): buf_u32 range out of bounds",
        ),
        (
            "VMS.6.8",
            "buf_u64 rejects a window past the end",
            "buf_u64_offset_past_end",
            "NativeFuncError(601): buf_u64 range out of bounds",
        ),
        (
            "VMS.6.9",
            "buf_address rejects a short body",
            "buf_address_short_body",
            "NativeFuncError(601): buf_address range out of bounds",
        ),
        (
            "VMS.6.10",
            "buf_scan_u32 rejects a key above u32",
            "buf_scan_key_above_u32",
            "NativeFuncError(601): buf_scan_u32 key does not fit u32",
        ),
        (
            "VMS.6.11",
            "buf_scan_u32 rejects a stride below the key width",
            "buf_scan_stride_below_four",
            "NativeFuncError(601): buf_scan_u32 stride 3 is below 4",
        ),
        (
            "VMS.6.12",
            "buf_scan_u32 rejects a count above the cap",
            "buf_scan_count_above_cap",
            "NativeFuncError(601): buf_scan_u32 count 65 exceeds 64",
        ),
        (
            "VMS.6.13",
            "buf_scan_u32 rejects a window past the end",
            "buf_scan_window_past_end",
            "NativeFuncError(601): buf_scan_u32 window exceeds buffer",
        ),
    ];

    for (id, name, function, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmHashBuf");
        steps.push(sandbox_step(CONTRACT, function, name));
        register_revert(registry, id, name, name, contract(), steps, expected);
    }
}
