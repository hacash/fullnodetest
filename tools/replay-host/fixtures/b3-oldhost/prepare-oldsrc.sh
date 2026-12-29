#!/usr/bin/env bash
# Extract the last legacy commit from the retained fullnode history.
set -euo pipefail
cd "$(dirname "$0")"
repo=../../../../../fullnode
rev=050a724e7f49ce7eb2836057593f9dd1f068804a
stamp="$rev $(git hash-object diagnostic-chunk.patch)"
if [[ -e legacy-source ]]; then
    if [[ -f legacy-source/.prepared && $(cat legacy-source/.prepared) == "$stamp" ]] &&
       grep -q 'fn diagnostic_chunk' legacy-source/base/src/chain/gate.rs; then
        exit 0
    fi
    echo "Move the stale legacy-source directory aside before preparing the fixture." >&2
    exit 1
fi
git -C "$repo" cat-file -e "$rev^{commit}" || {
    echo "The legacy fixture needs fullnode history through $rev. Use a non-shallow clone." >&2
    exit 1
}
stage=$(mktemp -d .legacy-XXXXXXXX)
trap 'rm -r -- "$stage"' EXIT
mkdir "$stage/source"
git -C "$repo" archive "$rev" | tar -xf - -C "$stage/source"
patch --fuzz=0 -d "$stage/source" -p1 < diagnostic-chunk.patch
printf '%s\n' "$stamp" > "$stage/source/.prepared"
mv -T "$stage/source" legacy-source
