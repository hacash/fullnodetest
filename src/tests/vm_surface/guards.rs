use super::*;
use crate::testing::contracts::vm_guards_contract;

const CONTRACT: &str = "VmGuards";

fn contract() -> ContractSource {
    // The signed caller owns the genesis diamonds. Use a distinct, unfunded
    // signing address for the two-entry set in both the sandbox and MainCall.
    let outsider = sys::Account::create_by_password("vm_surface_outsider").unwrap();
    let address = field::Address::from(*outsider.address()).to_readable();
    let source = vm_guards_contract().replace(
        "var outsider_1 = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
        &format!("var outsider_1 = {address}"),
    );
    make_contract_source(CONTRACT, &source)
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.7.1",
            "asset metadata fields",
            "asset_meta_fields decomposes the frozen 30 byte layout into decimal, supply and issuer",
            "asset_meta_fields_match_layout",
        ),
        (
            "VMS.7.2",
            "asset metadata require",
            "asset_meta_require compares decimal, supply and issuer in one call",
            "asset_meta_require_matches_all_fields",
        ),
        (
            "VMS.7.3",
            "address set accepts signing tables",
            "check_addr_set accepts unique private-key tables inside the requested size range",
            "addr_set_accepts_unique_privkeys",
        ),
        (
            "VMS.7.4",
            "address set rejects bad tables",
            "a repeated entry, a contract or system address, a size outside [min, max] or a partial entry all answer false",
            "addr_set_rejects_invalid_tables",
        ),
        (
            "VMS.7.5",
            "diamond wire accepts real names",
            "check_hacd_wire validates a wire diamond list read back from the chain",
            "hacd_wire_accepts_real_names",
        ),
        (
            "VMS.7.6",
            "diamond wire rejects bad lists",
            "a length that does not match the count, a repeat, a byte outside the name alphabet or a count above the cap all answer false",
            "hacd_wire_rejects_invalid_lists",
        ),
        (
            "VMS.7.7",
            "zhu tail keeps the residue",
            "hac_zhu_tail drops the whole-zhu part and keeps the precision below it",
            "zhu_tail_keeps_only_residue",
        ),
        (
            "VMS.7.8",
            "fee rounds up to the next unit",
            "fee_add_bps_ceil charges one extra unit whenever the basis-point fee leaves a remainder",
            "fee_add_rounds_up",
        ),
        (
            "VMS.7.9",
            "fungible amount serial layout",
            "pack_fungible_amount writes HAC as exact zhu, SAT/HACD as u64 and assets as the asset wire form",
            "pack_fungible_serial_layout",
        ),
    ];

    for (id, name, description, function) in cases {
        chain::success(registry, id, name, description, contract(), function);
    }

    let revert_cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.7.10",
            "asset_meta_fields rejects a short blob",
            "asset_meta_fields_rejects_short_blob",
            "NativeFuncError(601): asset metadata length 29 is not 30",
        ),
        (
            "VMS.7.11",
            "pack_fungible_amount rejects a reserved serial",
            "pack_fungible_rejects_reserved_serial",
            "NativeFuncError(601): fungible serial 4 is not hac, sat, hacd, or an asset above 10",
        ),
        (
            "VMS.7.12",
            "pack_fungible_amount rejects serial zero",
            "pack_fungible_rejects_zero_serial",
            "NativeFuncError(601): fungible serial 0 is not hac, sat, hacd, or an asset above 10",
        ),
        (
            "VMS.7.13",
            "fee_add_bps_ceil rejects a repayment past u64",
            "fee_add_rejects_u64_overflow",
            "NativeFuncError(601): repayment exceeds u64",
        ),
        (
            "VMS.7.14",
            "hac_zhu_tail rejects a truncated amount",
            "zhu_tail_rejects_short_amount",
            "NativeFuncError(601): buffer too short: need 1 got 0",
        ),
    ];

    for (id, name, function, expected) in revert_cases {
        chain::rejection(registry, id, name, name, contract(), function, expected);
    }
}
