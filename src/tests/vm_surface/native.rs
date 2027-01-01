//! Fixed VM input/output vectors, shared by sandbox and signed MainCall.
use super::*;

fn contract() -> ContractSource {
    make_contract_source("VmNativeVectors", include_str!("native.fitsh"))
}

pub(super) fn register(registry: &mut TestRegistry) {
    for (id, function, name) in [
        (
            "CHNAT.PARTS",
            "parts",
            "Canonical HAC parts through maximum whole coins",
        ),
        (
            "CHNAT.PRECISION",
            "precision",
            "Fractional zhu and four transfer payloads",
        ),
        (
            "CHNAT.FOLD",
            "fold_edges",
            "First and last values for each Fold64 width",
        ),
        (
            "CHNAT.INTENT",
            "intent_edits",
            "Intent edits preserve the remaining key and close the scope",
        ),
        ("CHNAT.HASH", "digests", "Empty and abc digest vectors"),
        (
            "CHNAT.PREFIX",
            "prefix_fields",
            "Big-endian hash prefixes and final buffer window",
        ),
        (
            "CHNAT.SCRIPT",
            "script_address",
            "Script address classification for bytes and addresses",
        ),
        (
            "CHNAT.ASCII",
            "base58_ascii",
            "Base58 alphabet and exact error tuples",
        ),
    ] {
        chain::success(registry, id, name, name, contract(), function);
    }
    for (id, function, name, error) in [
        (
            "CHNAT.PARTS.REJECT",
            "parts_overflow",
            "Reject a full HAC in the zhu remainder",
            "NativeFuncError(601): hac_from_parts zhu part must be below 10^8 (one HAC) but got 100000000",
        ),
        (
            "CHNAT.PRECISION.REJECT",
            "reject_dust",
            "Refuse loss of precision in checked conversion",
            "NativeFuncError(601): amount 13:239 has precision below unit 240",
        ),
        (
            "CHNAT.SCRIPT.REJECT",
            "short_address",
            "Reject a truncated script address",
            "NativeFuncError(601): native func 'is_scriptmh' requires address address argument",
        ),
    ] {
        chain::rejection(registry, id, name, name, contract(), function, error);
    }
}
