#!/usr/bin/env bash
# Linux development build. Keep per-project lockfiles and feature resolution.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
export CARGO_TARGET_DIR="$(realpath -m "${CARGO_TARGET_DIR:-$root/target/workspace}")"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
scratch=$(mktemp -d)
trap 'rm -r -- "$scratch"' EXIT

desktop_env() {
    if ! pkg-config --exists webkit2gtk-4.1 gtk+-3.0 && [[ -f "$root/../p2-env/env.sh" ]]; then
        local cache=$CARGO_TARGET_DIR
        source "$root/../p2-env/env.sh"
        export CARGO_TARGET_DIR=$cache
    fi
}

bash fullnodetest/tools/replay-host/fixtures/b3-oldhost/prepare-oldsrc.sh
python3 fullnodetest/scripts/workspace-map.py --native > "$scratch/native"
bash fullnodetest/scripts/check-deps.sh
bash sdk/check-wasm-graph.sh
# npm ci and fixture generation run on disposable copies.
for folder in desktop/ui explorer/tools/assets explorer/assets/source; do
    mkdir -p "$scratch/$folder"
    rsync -a --exclude=node_modules --exclude=dist "$folder/" "$scratch/$folder/"
done
for folder in desktop/ui explorer/tools/assets; do
    (cd "$scratch/$folder" && npm ci --no-audit --no-fund --ignore-scripts && npm run build)
done
for folder in generated static/jscss; do
    diff -qr "explorer/assets/$folder" "$scratch/explorer/assets/$folder"
done
# Tauri custom-protocol embeds the bundled UI.
mkdir -p desktop/ui/dist
rsync -a "$scratch/desktop/ui/dist/" desktop/ui/dist/
SDK_DIST_DIR="$CARGO_TARGET_DIR/sdk-dist" bash sdk/build.sh all

while IFS= read -r project; do
    echo "Building $project"
    (
        case "$project" in desktop|fullnodetest) desktop_env ;; esac
        cd "$project"
        cargo build --workspace --locked
        case "$project" in
            sdk|fullnodetest/tools/derived/wallet|fitshc|fullnodetest) cargo build --workspace --examples --locked ;;
        esac
        case "$project" in
            fullnodetest|fullnodetest/runtime-consumer) cargo test --workspace --locked --no-run ;;
        esac
    )
done < "$scratch/native"
for name in base protocol hvm kit fitshc; do
    python3 fullnodetest/scripts/test-workspace.py "$name" test --workspace --locked --no-run
done
(desktop_env && python3 fullnodetest/desktop-gui/run.py build)
for folder in src/tests/calc_conformance/three_way/kernel_bins vm-tests/tests/fixtures/{calckernel,sha256kernel,workloads}; do
    mkdir -p "$scratch/$folder"
    rsync -a --exclude=target --exclude='*.elf' "fullnodetest/$folder/" "$scratch/$folder/"
    bash "$scratch/$folder/build.sh"
done
for folder in src/tests/calc_conformance/three_way/fixtures vm-tests/tests/fixtures/workloads/elf; do
    diff -qr "fullnodetest/$folder" "$scratch/$folder"
done
for name in calckernel sha256kernel; do
    folder="vm-tests/tests/fixtures/$name"
    for artifact in image_{code,init,rodata}.bin entry.txt; do
        cmp "fullnodetest/$folder/$artifact" "$scratch/$folder/$artifact"
    done
done
echo "Workspace builds passed"
