#!/usr/bin/env bash
# A compilation failure counts only when every expected diagnostic appears.
set -euo pipefail
runner="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/test-workspace.py"
cargo_args=("$@")
check_negative() {
    local name="$1" output message
    shift
    if output=$(RUSTFLAGS="${RUSTFLAGS:-} --cfg ${name}_test" \
        python3 "$runner" protocol check --locked -p action-derive --test "$name" "${cargo_args[@]}" 2>&1); then
        printf 'Expected %s to fail compilation\n' "$name" >&2
        exit 1
    fi
    for message in "$@"; do
        if ! grep -Fq -- "$message" <<< "$output"; then
            printf '%s\nMissing diagnostic in %s: %s\n' "$output" "$name" "$message" >&2
            exit 1
        fi
    done
    printf 'Verified expected compiler diagnostics for %s\n' "$name"
}
check_negative dup_kind 'E0080' 'duplicate action kind in central list Action'
check_negative neg_scope 'E0080' 'central list scope annotation mismatch' 'is CALL_ONLY but carries no'
check_negative neg_grammar 'AstSelect is a generated container' 'ast AstIf requires an ast AstSelect item' 'type Twice is listed more than once'
