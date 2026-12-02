use super::*;
use crate::testing::contracts::vm_amount_unit_contract;

const CONTRACT: &str = "VmAmountUnit";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_amount_unit_contract())]
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.1.1",
            "amount unit table",
            "hac_to_unit reads 1 HAC at every chain unit and hac_to_mei/zhu agree",
            "unit_table",
        ),
        (
            "VMS.1.2",
            "unit_to_hac round trip",
            "unit_to_hac canonicalizes trailing zeros and hac_to_unit folds them back out",
            "unit_round_trip",
        ),
        (
            "VMS.1.3",
            "shuo unit replaces legacy pair",
            "hac_to_unit(232, ..) / unit_to_hac(232, ..) cover the removed hac_to_shuo and shuo_to_suo rows",
            "shuo_unit_replaces_legacy_pair",
        ),
        (
            "VMS.1.4",
            "sub-unit dust is detected",
            "truncating readers floor dust while hac_is_exact_* reports it",
            "dust_truncates_and_is_detected",
        ),
        (
            "VMS.1.5",
            "checked readers accept exact amounts",
            "hac_to_{unit,mei,zhu}_checked accept every amount exact at the requested unit",
            "checked_accepts_exact",
        ),
        (
            "VMS.1.6",
            "exact predicate matches written value",
            "hac_is_exact_* holds for every value produced by unit_to_hac",
            "exact_predicate_matches_written_value",
        ),
        (
            "VMS.1.7",
            "fold64 codec",
            "u64_to_fold64 / fold64_to_u64 round trip across the stage boundaries",
            "fold64_codec",
        ),
        (
            "VMS.1.8",
            "patches canonical bytes",
            "patches() emits the documented patch_set encoding for one, two and zero-length records",
            "patches_canonical_bytes",
        ),
    ];

    for (id, name, description, function) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmAmountUnit");
        steps.extend(assert_returns_one(CONTRACT, &function, description));
        register_success(registry, id, name, description, contract(), steps);
    }

    let revert_cases: Vec<(&str, &str, &str, &str, &str)> = vec![
        (
            "VMS.1.9",
            "patches rejects overlapping records",
            "a patch record that starts inside the previous record's deleted span reverts",
            "patches_rejects_overlap",
            "NativeFuncError(92): patches offsets must be strictly increasing and non-overlapping",
        ),
        (
            "VMS.1.10",
            "patches rejects a ragged list",
            "a patch list whose length is not a multiple of three reverts",
            "patches_rejects_ragged_list",
            "NativeFuncError(92): patches list length 4 is not a multiple of 3",
        ),
        (
            "VMS.1.11",
            "checked reader rejects MEI dust",
            "hac_to_mei_checked refuses an amount carrying sub-HAC digits",
            "checked_rejects_mei_dust",
            "NativeFuncError(92): amount 100000001:240 has precision below unit 248",
        ),
        (
            "VMS.1.12",
            "checked reader rejects zhu dust",
            "hac_to_zhu_checked refuses an amount carrying sub-zhu digits",
            "checked_rejects_zhu_dust",
            "NativeFuncError(92): amount 1000000001:239 has precision below unit 240",
        ),
        (
            "VMS.1.13",
            "checked reader rejects MEI from ten239",
            "10:239 is exactly one zhu, so the MEI reader is the one that refuses it",
            "checked_rejects_mei_from_ten239",
            "NativeFuncError(92): amount 10:239 has precision below unit 248",
        ),
        (
            "VMS.1.14",
            "fold64 rejects a truncated encoding",
            "fold64_to_u64 requires a canonical length header",
            "fold64_rejects_truncated",
            "NativeFuncError(92): [normal] Fold64 parse length 1 < 2",
        ),
        (
            "VMS.1.15",
            "amount reader rejects a bare integer",
            "a bare integer is not a canonical Amount encoding",
            "amount_rejects_bare_integer",
            "NativeFuncError(92): [normal] buffer too short: need 1 got 0",
        ),
    ];

    for (id, name, description, function, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmAmountUnit");
        steps.push(sandbox_step(CONTRACT, function, description));
        register_revert(registry, id, name, description, contract(), steps, expected);
    }
}
