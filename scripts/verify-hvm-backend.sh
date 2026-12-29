#!/usr/bin/env bash
# Check that an independent executor runs with the built-in sources absent,
# and that this exact deletion breaks the production binding.
set -euo pipefail
cd "$(dirname "$0")/../.."
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
parts=(base protocol kit hvm mainnet fullnode
       fullnodetest/scripts/test-workspace.py fullnodetest/hvm-tests)
tar --exclude=.git --exclude=target --exclude=node_modules -cf - "${parts[@]}" |
    tar -xf - -C "$scratch"
cd "$scratch"
unset HARDENING_FULLNODE_ROOT
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$scratch/target}"
check_chain() (
    cd fullnode
    cargo check --locked -p mainnet --features execute "$@"
)
check_chain "$@"
test -f hvm/exec/src/builtin/mod.rs
rm -rf hvm/exec/src/builtin
touch hvm/exec/src/lib.rs
python3 fullnodetest/scripts/test-workspace.py hvm test --locked -p hvm \
    --no-default-features --features execute --test backend "$@"
if check_chain "$@" >"$scratch/mainnet.log" 2>&1; then
    echo "mainnet compiled without its required executor" >&2
    exit 1
fi
if ! grep -q 'file not found for module `builtin`' "$scratch/mainnet.log"; then
    cat "$scratch/mainnet.log" >&2
    exit 1
fi
echo "Independent backend passed. Mainnet requires the built-in executor."
