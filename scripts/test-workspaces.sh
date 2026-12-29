#!/usr/bin/env bash
# Run the six source workspaces independently, avoiding feature unification.
# Extra Cargo arguments (e.g. --offline, -j 4) apply to check and test.
set -euo pipefail
scripts="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd -- "$scripts/../.." && pwd)"
runner="$scripts/test-workspace.py"

for name in base protocol hvm kit fitshc; do
    for mode in default all; do
        features=()
        if [[ "$mode" == all ]]; then
            features+=(--all-features)
        fi
        printf '\nTesting %s (%s)\n' "$name" "$mode"
        # Check the unmodified source tree separately from the test build.
        (cd "$root/$name" && cargo check --locked --workspace "${features[@]}" "$@")
        python3 "$runner" "$name" test --locked --workspace "${features[@]}" "$@"
    done
    case "$name" in
        protocol) bash "$scripts/check-action-derive.sh" "$@" ;;
        hvm)
            for feature in execute builtin; do
                python3 "$runner" hvm test --locked -p hvm --no-default-features --features "$feature" "$@"
            done
            ;;
        fitshc)
            python3 "$runner" fitshc test --locked -p fitsh-compiler --no-default-features "$@"
            python3 "$runner" fitshc test --locked -p fitsh-compiler --no-default-features --features syntax "$@"
            python3 "$runner" fitshc test --locked -p fitshc --no-default-features --features offline-cli --test offline_cli "$@"
            ;;
    esac
done
