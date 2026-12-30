#!/usr/bin/env bash
# Static dependency, execution-boundary and native-code checks.
set -u
cd "$(dirname "$0")/../.."
FAIL=0

say()  { printf '%s\n' "$*"; }
bad()  { printf 'FAIL: %s\n' "$*"; FAIL=1; }
good() { printf 'ok:   %s\n' "$*"; }

# --- helper: deps of a crate manifest (normal + dev) -----------------------
deps_of() { # $1 = Cargo.toml path
    python3 - "$1" <<'PY'
import sys, re
path = sys.argv[1]
text = open(path).read()
# crude but sufficient: collect every  name = { path = ... } / name = "..." in
# [dependencies] and [dev-dependencies] sections
section = None
out = []
for line in text.splitlines():
    s = line.strip()
    if s.startswith('['):
        section = s.strip('[]')
        continue
    if section in ('dependencies', 'dev-dependencies', 'build-dependencies'):
        m = re.match(r'([A-Za-z0-9_-]+)\s*=', s)
        if m:
            out.append(m.group(1))
print('\n'.join(out))
PY
}

have() { grep -q "^name = \"$1\"" "$2" 2>/dev/null; }

dep_set() { # $1 = crate dir -> prints dep names
    deps_of "$1/Cargo.toml"
}

assert_no_deps() { # crate dir, forbidden deps...
    local dir="$1"; shift
    local deps; deps=$(dep_set "$dir")
    for f in "$@"; do
        if echo "$deps" | grep -qx "$f"; then
            bad "$dir depends on $f (forbidden)"
        fi
    done
}

assert_deps() { # crate dir, required deps...
    local dir="$1"; shift
    local deps; deps=$(dep_set "$dir")
    for r in "$@"; do
        if ! echo "$deps" | grep -qx "$r"; then
            bad "$dir missing required dependency $r"
        fi
    done
}

say "== Rust targets must compile without Markdown files =="
if ! python3 - <<'PY'
from pathlib import Path
import os
import re
import tomllib

repos = [*tomllib.loads(Path("fullnodetest/workspace.toml").read_text()), "fullnodetest"]
# Check literal paths and concat! fragments, including multiline macro calls.
embedded = re.compile(
    r'\binclude(?:_str|_bytes)?!\s*[({\[]\s*(?:concat!\s*\([^;]*?)?'
    r'(?:r#*)?"[^"\n]*\.(?:md|mdx|markdown|mdown|mkd)"', re.I)
failed = False
for repo in repos:
    for root, dirs, files in os.walk(repo):
        dirs[:] = [d for d in dirs if d not in {".git", "target", "node_modules", "legacy-source"}]
        for name in files:
            if not name.endswith(".rs"):
                continue
            path = Path(root) / name
            text = path.read_text()
            for hit in embedded.finditer(text):
                if text[text.rfind("\n", 0, hit.start()) + 1:hit.start()].lstrip().startswith("//"):
                    continue
                print(f"{path}:{text.count(chr(10), 0, hit.start()) + 1} embeds Markdown")
                failed = True
raise SystemExit(failed)
PY
then
    bad "Keep documentation separate from Rust source and test inputs"
fi

say "== layer edges =="
[ ! -f Cargo.toml ] || bad "Keep the repository parent free of a top-level Cargo workspace"
assert_deps    base/field sys field-derive
assert_deps    protocol/sys hacash-sys
assert_deps    protocol/field hacash-field
# The data-only HVM wire package and parameters are selected by the chain.
assert_deps    hvm/wire sys field
assert_deps    hvm/exec vmwire
assert_deps    fullnodetest/hvm-tests/test-backend hvm-exec
assert_no_deps protocol/base protocol hacash-params sdk hvm
assert_no_deps protocol/protocol hacash-params hvm x16rs mint fullnode db
assert_no_deps mainnet/params mint fullnode db
assert_deps    mainnet/params vmwire protocol mainnet-mint-params
assert_deps    mainnet/headers mainnet-mint-params x16rs
assert_deps    mainnet/x16rs hacash-x16rs
[ "$(dep_set mainnet/mint-params)" = base ] || bad "mint parameters require only protocol/base"
assert_no_deps mainnet/params hvm mainnet-exec-params
assert_deps    mainnet/exec-params hacash-params hvm
assert_deps    mainnet/tx hacash-params
assert_no_deps mainnet/tx vmwire mainnet mainnet-headers
assert_deps    fullnode/hvm-api api-service hvm
assert_no_deps fullnode/hvm-api api node-api node txpool mainnet
assert_deps    kit/api api-service
assert_deps    fullnode/mainnet hvm hacash-params mainnet-headers
assert_no_deps fullnode/mainnet vmwire mainnet-tx
assert_deps    fullnode/api hvm-api mainnet-tx
assert_deps    sdk/core mainnet-tx
assert_deps    sdk sdk-core
assert_no_deps sdk mainnet-tx
assert_no_deps sdk/core chain hvm db mint fullnode fitshc desktop devchain assemble node server api simcore testkit
assert_no_deps hvm protocol hacash-params sdk fitshc
assert_deps    kit/engine sys field base protocol
assert_no_deps kit/engine hvm assemble chain node server api simcore testkit devchain mainnet-kit fullnode mint x16rs sdk desktop tokio oldblocks replay-host
assert_deps    kit/chain engine
assert_no_deps kit/chain hvm mint fullnode hacash-params devchain mainnet-kit
assert_deps    fullnode/mainnet chain engine protocol x16rs
assert_no_deps fullnode/mainnet fullnode api db devchain sdk server
assert_no_deps fitshc/devchain api db mint fullnode hacash-params sdk
assert_deps    fitshc/devchain chain protocol
assert_deps    kit/node chain
assert_no_deps kit/node db mint fullnode hvm
assert_no_deps kit/api db mint fullnode hacash-params
assert_no_deps base/api db chain mint fullnode app protocol
assert_no_deps kit/api-service node txpool mainnet hvm db
assert_deps    fullnode mainnet db fullnode-api
assert_no_deps fullnode hacash-params devchain worker worker-opencl supply-audit ocl
assert_no_deps fullnode/apps/worker fullnode fullnode-api chain engine node db miner hvm api sdk
assert_no_deps fullnode/apps/worker/gpu fullnode fullnode-api chain engine node db miner hvm api sdk mainnet protocol worker
assert_no_deps kit/db chain mainnet protocol vmwire
assert_no_deps fitshc/compiler chain engine devchain sdk
assert_no_deps fitshc fullnode mint x16rs
assert_no_deps hvm/rv64 base protocol hvm hacash-params fitshc
# No chain assembly in desktop, including build dependencies and tests.
for dir in desktop desktop/app; do
    assert_no_deps "$dir" mainnet chain chain-legacy hvm db engine node txpool hacash-net app devchain fitshc fullnodetest desktop-tests
done
if grep -Eq '^name = "(devchain|fitshc|fitsh-[^"]+|fullnodetest|desktop-tests|hacash-desktop-gui)"' desktop/Cargo.lock; then
    bad "desktop lockfile includes a test-chain or compiler package"
fi
for dir in base/api mainnet/{params,tx,exec-params,mint-params,headers,x16rs} kit/{engine,chain,node,api,api-service,app,db,net,txpool} \
    fullnode fullnode/{api,mainnet,miner} fitshc fitshc/{compiler,devchain}; do
    assert_no_deps "$dir" chain-legacy assemble simcore testkit
done
prod_deps_of() { # $1 = Cargo.toml path -> deps from [dependencies] only
    python3 - "$1" <<'PY'
import sys, re
path = sys.argv[1]
text = open(path).read()
section = None
out = []
for line in text.splitlines():
    s = line.strip()
    if s.startswith('['):
        section = s.strip('[]')
        continue
    if section == 'dependencies':
        m = re.match(r'([A-Za-z0-9_-]+)\s*=', s)
        if m:
            out.append(m.group(1))
print('\n'.join(out))
PY
}

# Disk fixtures are dev-dependencies. The deployed libraries and the
# default fitshc CLI are also checked transitively below.
for d in kit/engine kit/chain fitshc; do
    if prod_deps_of "$d/Cargo.toml" | grep -qx db; then
        bad "$d directly depends on db in production"
    fi
done

# Node's integration fixtures open an Engine to assemble their own Chain.
if prod_deps_of kit/node/Cargo.toml | grep -qx engine; then
    bad "kit/node directly depends on engine in production"
fi

say "== proc-macro crates depend only on syn/quote/proc-macro2 =="
for d in protocol/action-derive base/field/field-derive; do
    deps=$(prod_deps_of "$d/Cargo.toml")
    bad_deps=$(echo "$deps" | grep -vE '^(syn|quote|proc-macro2)$' | grep -v '^$')
    if [ -n "$bad_deps" ]; then
        bad "$d may depend only on syn/quote/proc-macro2 (prod), found: $deps"
    else
        good "$d proc-macro prod deps within allowance"
    fi
done
say "== Only the desktop wallet uses the SDK compatibility layer =="
for m in $(find base protocol hvm kit mainnet fullnode fitshc desktop hascan -name target -prune -o -name Cargo.toml -print); do
    case "$m" in
        desktop/app/Cargo.toml) continue ;;
    esac
    if deps_of "$m" | grep -qx 'sdk'; then bad "$m depends on sdk"; fi
done

say "== resolved dependency boundaries =="
if command -v cargo >/dev/null 2>&1; then
    # Cargo metadata exposes the actual package name behind aliases and
    # includes optional/target-specific declarations inactive on this host.
    if desktop_meta=$(cargo metadata --manifest-path desktop/Cargo.toml --no-deps --locked --format-version 1); then
        if ! printf '%s' "$desktop_meta" | python3 -c '
import json, sys
from pathlib import Path
for package in json.load(sys.stdin)["packages"]:
    if "wallet-test-fixture" in package["features"]:
        sys.exit("desktop must not expose a synthetic node feature")
    for dep in package["dependencies"]:
        path = Path(dep.get("path", "")).parts
        if dep["name"] == "hascan-fullnode" and (
            dep["uses_default_features"] or {"host", "leveldb", "redb"} & set(dep["features"])
        ):
            sys.exit("desktop must use the Hascan adapter without its standalone host")
        if dep["name"] in {"mainnet", "chain", "chain-legacy", "hvm", "db", "engine", "node", "txpool", "hacash-net", "app", "devchain", "fitshc", "fullnodetest", "desktop-tests"} or {"fitshc", "fullnodetest"} & set(path):
            sys.exit("forbidden desktop dependency: " + dep["name"])
'; then
            bad "desktop direct dependency boundary"
        fi
    else
        bad "cannot resolve desktop manifests"
    fi
    check_desktop_tree() {
        local package="$1"; shift
        local tree
        if ! tree=$(cargo tree --locked --manifest-path desktop/Cargo.toml -p "$package" "$@" \
            --edges normal,build,dev --prefix depth --format '{p} features={f}'); then
            bad "cannot resolve tree for $package $*"
            return
        fi
        # Prefix depth uses 0 for the root, 1 for its direct dependencies.
        # Fullnode legitimately pulls in kit and hvm transitively.
        local direct='^1(mainnet|chain|chain-legacy|hvm|db|engine|node|txpool|hacash-net|app|devchain|fitshc|fullnodetest|desktop-tests)[[:space:]]'
        local fixture='(^[0-9]+(devchain|fitshc|fitsh-[^[:space:]]+|fullnodetest|desktop-tests)[[:space:]]|/(fitshc|fullnodetest)[/)])'
        local host='^[0-9]+hascan-fullnode[[:space:]].* features=([^ ,]+,)*host(,|[[:space:]]|$)'
        if grep -Eq "$direct|$fixture|$host" <<< "$tree"; then
            grep -E "$direct|$fixture|$host" <<< "$tree" >&2
            bad "$package $* has a forbidden dependency"
        else
            good "$package $* stays behind fullnode and excludes the fixture graph"
        fi
    }
    check_desktop_tree desktop
    check_desktop_tree desktop --all-features
    check_desktop_tree hacash-desktop --all-features
    check_desktop_tree hacash-desktop
    check_desktop_tree hacash-desktop --features custom-protocol
    check_desktop_tree hacash-desktop --features mainnet-candidate
    check_desktop_tree hacash-desktop --features custom-protocol,mainnet-candidate

    if base_meta=$(cargo metadata --manifest-path base/Cargo.toml --format-version 1); then
        if printf '%s' "$base_meta" | python3 -c '
import json
from pathlib import Path
import sys

metadata = json.load(sys.stdin)
root = Path(metadata["workspace_root"]).resolve()
assert root == Path("base").resolve()
for package in metadata["packages"]:
    if package["source"] is None and not Path(package["manifest_path"]).resolve().is_relative_to(root):
        print(package["manifest_path"], file=sys.stderr)
        sys.exit(1)
'; then
            good "base resolves with all local crates inside its own workspace"
        else
            bad "base resolves local dependencies outside its workspace"
        fi
    else
        bad "could not resolve base workspace"
    fi
    # Cargo reports the package behind any alias, for every workspace member
    # and every dependency kind, including inactive targets and optional deps.
    if python3 - <<'PY'
import json
import subprocess
import sys

forbidden = {"hvm-address", "hvm", "hvm-api", "hvm-exec", "hvm-test-backend", "hvm-codegen", "rv64", "vmwire", "hacash-params", "mainnet-tx", "mainnet-exec-params"}
errors = []
for workspace in ("base", "protocol", "kit"):
    manifest = workspace + "/Cargo.toml"
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--no-deps", "--format-version", "1",
        "--manifest-path", manifest,
    ]))
    for package in metadata["packages"]:
        for dep in package["dependencies"]:
            if dep["name"] in forbidden:
                kind = dep["kind"] or "normal"
                alias = dep["rename"] or dep["name"]
                errors.append(f"{package['manifest_path']}: forbidden {kind} dependency {alias} ({dep['name']})")
    # Also reject an indirect dependency on execution through a helper crate.
    graph = subprocess.check_output([
        "cargo", "tree", "--locked", "--manifest-path", manifest, "--workspace",
        "--all-features", "--edges", "normal,build,dev", "--prefix", "none",
        "--format", "{p}",
    ], text=True)
    for name in sorted(forbidden & {line.split()[0] for line in graph.splitlines() if line.strip()}):
        errors.append(f"{workspace}: forbidden resolved dependency {name}")
if errors:
    sys.exit("\n".join(errors))
PY
    then
        good "all base, protocol and kit packages are independent of HVM and chain parameters"
    else
        bad "generic workspace dependency boundary"
    fi

    check_sdk_tree() {
        local package="$1" tree
        shift
        if ! tree=$(cargo tree --locked --manifest-path sdk/Cargo.toml -p "$package" "$@" \
            --edges normal,build --prefix none --format '{p}|{f}|'); then
            bad "cannot resolve $package"
            return
        fi
        if ! awk -F'\|' '
            {
                split($1, package, " ")
                if (("," $2 ",") ~ /,(execute|execution),/ ||
                    package[1] ~ /^(hvm|hvm-api|hvm-exec|hvm-test-backend|hvm-codegen|rv64|engine|node|chain|devchain|fullnode|fullnode-api|mainnet|mint|fitshc|fitsh-compiler|desktop|db)$/) {
                    print
                    bad = 1
                }
            }
            END { exit bad }
        ' <<< "$tree" >&2; then
            bad "$package pulls in an execution feature or runtime"
        else
            good "$package stays codec-only"
        fi
    }
    # Resolve features separately. A workspace-wide build unifies feature sets.
    check_normal_tree() {
        local project="$1" package="$2" forbidden="$3" tree
        shift 3
        if ! tree=$(cargo tree --locked --manifest-path "$project/Cargo.toml" -p "$package" \
                -e normal,build --prefix none --format '{p}' "$@"); then
            bad "cannot resolve $project/$package $*"
        elif grep -E "^($forbidden) v" <<< "$tree" >&2; then
            bad "forbidden transitive dependency in $project/$package $*"
        else
            good "$project/$package $* dependency boundary"
        fi
    }
    # Check each product separately so default features cannot mask a heavy edge.
    local_runtime='fullnode|fullnode-api|engine|chain|node|hvm|hvm-exec|rv64|hvm-codegen|mainnet-exec-params|miner|db'
    check_normal_tree desktop hacash-desktop "$local_runtime|hascan-fullnode" --no-default-features
    check_normal_tree desktop hacash-mainnet-rpc "$local_runtime|mainnet|hascan|vmwire|sdk"
    check_normal_tree hascan/adapters/projection hascan-projection "$local_runtime|hascan-fullnode"
    # Verify the lightweight header consumer separately from the node facade.
    header_forbidden="$local_runtime|mainnet|protocol|hacash-params|vmwire|action-derive|mainnet-tx|redb|leveldb"
    check_normal_tree mainnet mainnet-headers "$header_forbidden|x16rs-sys"
    check_normal_tree mainnet mainnet-mint-params "$header_forbidden|x16rs|x16rs-sys"
    if ! tree=$(cargo tree --locked --manifest-path mainnet/Cargo.toml -p mainnet-headers \
            -e normal --prefix none --format '{p}|{f}|'); then
        bad "cannot resolve standalone header verifier"
    elif grep -E '^base .*\|[^|]*execute' <<< "$tree" >&2; then
        bad "standalone verifier enables the execution interfaces"
    fi
    if rustc --print cfg | grep -qx 'target_pointer_width="64"' &&
       rustc --print cfg | grep -qx 'target_endian="little"'; then
        check_normal_tree mainnet mainnet-headers "$header_forbidden" --features cx16rs
        if ! tree=$(cargo tree --locked --manifest-path mainnet/Cargo.toml -p mainnet-headers \
                --features cx16rs -e normal --prefix none) || ! grep -q '^x16rs-sys v' <<< "$tree"; then
            bad "cx16rs did not select the native hash backend"
        fi
    fi
    for profile in default host leveldb redb; do
        options=()
        if [ "$profile" != default ]; then options=(--no-default-features --features "$profile"); fi
        if ! tree=$(cargo tree --locked --manifest-path hascan/adapters/fullnode/Cargo.toml \
                -e normal --prefix none --format '{p}|{f}|' "${options[@]}"); then
            bad "cannot resolve Hascan $profile"
        elif grep -E '^miner v|^fullnode(-api)? .*\|[^|]*mining' <<< "$tree" >&2; then
            bad "Hascan $profile enables mining"
        elif ! grep -E '^fullnode .*\|[^|]*http-api' <<< "$tree" >/dev/null; then
            bad "Hascan $profile is missing node HTTP"
        else
            good "Hascan $profile includes node HTTP without mining"
        fi
    done
    if ! tree=$(cargo tree --locked --manifest-path fullnode/Cargo.toml -p fullnode \
            -e normal --prefix none) || ! grep -q '^miner v' <<< "$tree"; then
        bad "standard fullnode lost its default mining service"
    fi
    for project in mainnet/tx fullnode/mainnet; do
        if ! tree=$(cargo tree --locked --manifest-path "$project/Cargo.toml" \
                -e normal --prefix none --format '{p}|{f}|') ||
           ! grep -Eq '^hacash-params .*\|[^|]*actions' <<< "$tree" ||
           ! grep -Eq '^vmwire .*\|[^|]*actions' <<< "$tree"; then
            bad "$project must enable the shared mainnet action groups"
        fi
    done
    check_normal_tree fullnode mainnet "$local_runtime" --features headers
    check_normal_tree sdk hacash-sdk 'fitsh-view|fitsh-compiler' --no-default-features
    check_normal_tree sdk sdk "$local_runtime|hvm-address|mainnet-tx|hacash-params|vmwire|fitsh-view" --no-default-features
    for package in kit-test-chain hacash-net node-api; do
        tree_cmd=(cargo tree --manifest-path kit/Cargo.toml)
        if [[ "$package" == kit-test-chain ]]; then
            tree_cmd=(python3 fullnodetest/scripts/test-workspace.py kit tree)
        fi
        if ! tree=$("${tree_cmd[@]}" --locked -p "$package" \
                -e normal --prefix none --format '{p}|{f}|'); then
            bad "cannot resolve $package"
        elif grep -E '^protocol .*\|[^|]*mainnet' <<< "$tree" >&2; then
            bad "$package enables mainnet actions"
        else
            good "$package excludes mainnet actions"
        fi
    done
    check_normal_tree mainnet hacash-params 'vmwire|hvm|chain|node|sdk|mainnet-tx'
    check_normal_tree mainnet mainnet-tx 'hvm|rv64|chain|engine|node|sdk|fitsh-view|mainnet-exec-params'
    check_normal_tree mainnet mainnet-exec-params 'vmwire|hvm-exec|hvm-test-backend|rv64|hvm-codegen|chain|node|sdk|mainnet-tx'
    check_normal_tree hvm hvm 'chain|engine|node|api-service|node-api|hacash-api' --features execute
    check_normal_tree hvm hvm-exec 'hvm|base|protocol|engine|chain|rv64|hvm-codegen' --features builtin
    if ! backend_tree=$(python3 fullnodetest/scripts/test-workspace.py hvm tree --locked \
            -p hvm-test-backend -e normal,build --prefix none --format '{p}'); then
        bad "could not resolve the independent test backend"
    elif grep -E '^(hvm|base|protocol|engine|chain|rv64|hvm-codegen) v' <<< "$backend_tree" >&2; then
        bad "forbidden transitive dependency in hvm-test-backend"
    else
        good "independent HVM backend dependency boundary"
    fi
    # Concrete schedulers and HTTP servers belong to host workspaces.
    drivers='p2p|tokio|axum|runtime-tokio|runtime-async|http-axum|async-std|async-executor|smol|futures-executor'
    check_normal_tree base hacash-api "$drivers" --all-features
    check_normal_tree kit/adapters/http1 http1 "$drivers" --all-features
    check_normal_tree kit/adapters/runtime-async runtime-async 'tokio|axum|runtime-tokio|http-axum' --all-features
    check_normal_tree hascan hascan "$drivers" --all-features
    check_normal_tree explorer explorer "$drivers" --all-features
    check_normal_tree explorer explorer-http "$drivers" --all-features
    check_normal_tree fullnode fullnode 'http-axum|axum' --no-default-features --features tokio-host
    check_normal_tree fullnode fullnode "$drivers" --no-default-features --features http-api
    for package in runtime transport hacash-net app node-api api-service; do
        check_normal_tree kit "$package" "$drivers" --all-features
    done
    check_normal_tree kit api-service 'node|txpool|hvm|node-api|mainnet|tokio|axum'
    check_normal_tree fullnode hvm-api 'node|txpool|node-api|mainnet|fullnode-api|miner'
    check_normal_tree fullnode fullnode 'sdk|hacash-sdk|fitsh-view|fitsh-compiler|fitshc'
    check_normal_tree fullnode fullnode "$drivers" --no-default-features --features http-api,mining,redb
    check_normal_tree fullnode fullnode 'fullnode-api|hvm-api|api-service|node-api|miner|hacash-api|mainnet-tx' --no-default-features
    check_normal_tree fullnode fullnode 'miner' --no-default-features --features http-api
    check_normal_tree fullnode fullnode 'fullnode-api|hvm-api|node-api|hacash-api' --no-default-features --features mining
    check_normal_tree fitshc fitshc 'fullnode|mainnet|sdk|node|fullnode-api|miner'
    check_sdk_tree sdk
    check_sdk_tree hacash-sdk
    check_sdk_tree hacash-sdk-wasm --target wasm32-unknown-unknown
    bash fitshc/scripts/check-ir-graph.sh || bad "IR dependency boundaries"
    tree_fitshc=$(cargo tree --manifest-path fitshc/Cargo.toml -p fitshc -e normal --prefix none)
    for f in fullnode '^mint' '^db' x16rs; do
        if echo "$tree_fitshc" | grep -qE "$f v"; then bad "fitshc tree contains $f"; fi
    done
    tree_chain=$(cargo tree --manifest-path kit/chain/Cargo.toml 2>/dev/null)
    for f in '^db v' '^mint v' fullnode x16rs; do
        if echo "$tree_chain" | grep -qE "$f"; then bad "chain tree contains $f"; fi
    done
    if engine_tree=$(cargo tree --manifest-path kit/Cargo.toml -p engine --all-features --edges normal --prefix none --format '{p}'); then
        engine_forbidden=$'\n''(hvm|assemble|chain|node|server|api|simcore|testkit|devchain|mainnet-kit|fullnode|mint|x16rs|db|sdk|desktop|tokio|oldblocks|replay-host)[[:space:]]'
        if [[ $'\n'"$engine_tree" =~ $engine_forbidden ]]; then
            bad "engine all-feature normal tree contains a forbidden dependency: ${BASH_REMATCH[1]}"
        else
            good "engine all-feature normal tree stays below Chain and Node"
        fi
    else
        bad "could not resolve engine all-feature dependency tree"
    fi
    # Check package names so the protocol's sys wrapper cannot hide behind the sys alias.
    if leveldb_tree=$(cargo tree --locked --manifest-path kit/Cargo.toml -p hacash-leveldb \
        --features native --edges normal --prefix none --format '{p}'); then
        if grep -qE '^(engine|base|protocol|vmwire|field|sys) v' <<< "$leveldb_tree"; then
            bad "native LevelDB depends on the engine or protocol workspace"
        else
            good "native LevelDB stays independent of engine and protocol"
        fi
    else
        bad "could not resolve native LevelDB dependencies"
    fi
    # Production nodes must not depend on development or retired crates.
    for entry in 'fullnode fullnode' 'kit node'; do
        read -r workspace package <<< "$entry"
        if production_tree=$(cargo tree --manifest-path "$workspace/Cargo.toml" -p "$package" \
            --all-features --edges normal --prefix none --format '{p}'); then
            if echo "$production_tree" | grep -qE '^(devchain|chain-legacy|assemble|simcore|testkit) v'; then
                bad "$package normal dependency tree contains a development or compatibility crate"
            else
                good "$package normal tree excludes development and retired crates"
            fi
        else
            bad "could not resolve $package all-feature dependency tree"
        fi
    done
    for workspace in 'base hacash-sys hacash-field field-derive hacash-api' \
        'protocol base protocol action-derive' 'hvm hvm hvm-exec vmwire hvm-codegen rv64' \
        'kit runtime transport hacash-net app engine chain node txpool node-api api-service' 'mainnet hacash-params mainnet-tx mainnet-exec-params mainnet-headers mainnet-mint-params x16rs' 'fitshc fitshc fitsh-compiler fitsh-view devchain' 'fullnode fullnode runtime-tokio http-axum fullnode-api hvm-api mainnet miner worker worker-opencl' \
        'fullnodetest/tools/replay-host replay-host'; do
        read -r -a members <<< "$workspace"
        manifest="${members[0]}/Cargo.toml"
        if ! meta=$(cargo metadata --manifest-path "$manifest" --no-deps --format-version 1); then
            bad "could not read workspace: $manifest"
            continue
        fi
        for c in "${members[@]:1}"; do
            if printf '%s' "$meta" | python3 -c 'import json,sys; names=[p["name"] for p in json.load(sys.stdin)["packages"]]; sys.exit(0 if sys.argv[1] in names else 1)' "$c"; then
                good "workspace member present: $c"
            else
                bad "workspace member missing: $c"
            fi
        done
    done
else
    bad "cargo not available"
fi

say "== CORE-TYPES structural guards: static lists, no dyn action, no block trailer =="
SCAN_DIRS="protocol kit mainnet fullnode fitshc desktop hvm"
# Removed transitional exec-map / dyn-dispatch symbols must not reappear in code.
removed_pat='\b(register_exec|register_exec_fallback|register_action_exec|replace_action_exec|disable_action_exec|exec_of|ActionExecFn|ExecEntry|gas_wrapped|RegistryActionRunner|roundtrip_exec|dispatch_top|dispatch_genesis|dispatch_call|dispatch_from|ActionDecodeFn|WireActionBinding|VmFactory|NoContractVm|EngineBridge|VmSlot|SandboxHost)\b'
removed_hits=$(grep -RnE "$removed_pat" $SCAN_DIRS --include='*.rs' --exclude-dir=target 2>/dev/null \
    | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' || true)
if [ -n "$removed_hits" ]; then
    bad "removed transitional action dispatch/registry-exec symbols still present in code"
    printf '%s\n' "$removed_hits" | head -n 8
fi

# Spec 1.2: the baseline action/tx/block types carry no dynamic action dispatch.
dyn_pat='\bas_any\b|Box<dyn[[:space:]]+Action>|&dyn[[:space:]]+Action\b|Arc<dyn[[:space:]]+Action>'
dyn_hits=$(grep -RnE "$dyn_pat" protocol/base/src protocol/protocol/src fitshc/devchain/src fullnode/src fullnode/mainnet/src --include='*.rs' 2>/dev/null \
    | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' || true)
if [ -n "$dyn_hits" ]; then
    bad "dynamic Action dispatch present in baseline/leaf crates (spec 1.2 forbids)"
    printf '%s\n' "$dyn_hits" | head -n 8
fi

# Removed base::context::Context alias must not be used or re-declared.
# The GPU worker imports opencl3::context::Context in a grouped use statement.
context_pat='(^|[^A-Za-z0-9_])(base::)?context::Context\b|\bdyn[[:space:]]+Context\b|pub[[:space:]]+trait[[:space:]]+Context\b'
context_hits=$(grep -RnE "$context_pat" $SCAN_DIRS --include='*.rs' --exclude-dir=target 2>/dev/null \
    | grep -vE '^fullnode/apps/worker/gpu/src/lib[.]rs:[0-9]+:[[:space:]]*context::Context as ClContext,$' \
    | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' || true)
if [ -n "$context_hits" ]; then
    bad "removed Context trait alias still referenced in code"
    printf '%s\n' "$context_hits" | head -n 8
fi

# A dependency tree cannot detect executor paths embedded in macro tokens.
if grep -nE '(^|[^[:alnum:]_])hvm::|[[:space:]](exec|extended|metered)[[:space:]]*=' hvm/wire/src/action_sets.rs; then
    bad "vmwire action groups must leave execution bindings to the chain"
fi
if grep -RnE '^[[:space:]]*pub (struct (ExecCtx|FrameBindings)|type IntentScope|fn (check_params|check_output|check_vm_boundary_(argv|retv)))\b' hvm/wire/src --include='*.rs'; then
    bad "live frames and runtime argument checks belong to HVM"
fi

# All mainnet consumers must share the same typed action groups, even when
# built from separate repositories. Development chains may choose a subset.
for list in fullnode/mainnet/src/actions.rs mainnet/tx/src/lib.rs; do
    if ! grep -qE '^[[:space:]]*hacash_params::mainnet_actions!' "$list"; then
        bad "$list must expand the shared hacash_params::mainnet_actions! groups"
    fi
    if grep -qE '^[[:space:]]*([^/ ]+::)?baseline_types_from_manifest!' "$list"; then
        bad "$list uses a file path instead of importing action groups"
    fi
done
if ! grep -qE '^[[:space:]]*profile:[[:space:]]*sdk,' mainnet/tx/src/lib.rs; then
    bad "SDK must request the wire-only SDK profile"
fi
if ! grep -qE '^[[:space:]]*([^/ ]+::)?(baseline_types|compose_actions)!' fitshc/devchain/src/actions.rs; then
    bad "devchain must use a static action enum"
fi
if grep -Rn 'assemble_actions!' kit fullnode mainnet sdk/core --include='*.rs' --exclude-dir=target 2>/dev/null | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' | grep -q .; then
    bad "legacy chain::assemble_actions! still referenced"
fi
for list in fitshc/devchain/src/actions.rs fullnode/mainnet/src/actions.rs; do
    if grep -qE 'fn[[:space:]]+(run_one|run_on_session|run_concrete|execute_ast_if)\b' "$list"; then
        bad "$list hand-writes shared leaf dispatch (belongs in the list macro)"
    fi
done

# Block wire is base::types (handwritten); the old assemble block trailer and
# the Registry BlockCodec slot must not come back (spec 6, spec 12).
trailer_hits=$(grep -RnE '\b(BlockCodec|MAX_BLOCK_EXTRA_LEN|extra_data)\b' kit/chain/src fullnode/src --include='*.rs' 2>/dev/null \
    | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' || true)
if [ -n "$trailer_hits" ]; then
    bad "block trailer/BlockCodec references present (removed by CORE-TYPES spec 12)"
    printf '%s\n' "$trailer_hits" | head -n 8
fi

# Consensus registries carry wire codecs/catalog/block codec only.
for reg_file in fitshc/devchain/src/lib.rs fullnode/mainnet/src/execution/mod.rs; do
    if grep -qE 'register_action_exec|register_exec|replace_action_exec|disable_action_exec|exec_of' "$reg_file"; then
        bad "$reg_file installs transitional action exec rows (forbids)"
    fi
done

# SDK binding artifact stays codec-only: no registry/execution crates or APIs.
if [ -f mainnet/tx/src/bindings.rs ]; then
    if ! grep -q 'action_bindings' mainnet/tx/src/bindings.rs || grep -q 'HOST_ROW_BINDINGS' mainnet/tx/src/bindings.rs; then
        bad "mainnet/tx/src/bindings.rs must expose action bindings without demo host rows"
    fi
else
    bad "mainnet/tx/src/bindings.rs missing (SDK codec-only binding artifact)"
fi
sdk_exec_hits=$(grep -RnE '\b(Registry|register_action_[a-z_]+|ActionExecute|ExecSession|ExecFrom|execute_in|dispatch_[a-z_]+)\b' mainnet/tx/src sdk/core/src --include='*.rs' 2>/dev/null \
    | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' || true)
if [ -n "$sdk_exec_hits" ]; then
    bad "SDK source references execution/registry APIs (must stay codec-only)"
    printf '%s\n' "$sdk_exec_hits" | head -n 8
fi
if [ -z "$removed_hits$dyn_hits$context_hits$sdk_exec_hits" ]; then
    good "no removed dispatch symbols / dyn Action / Context alias / SDK execution references"
fi

say "== native code restricted to the private x86-64 backend =="
if grep -RnE '(^|[^a-z_])unsafe([^a-z_]|$)' hvm/rv64/src --include='*.rs' --exclude='aot.rs' | grep -vE ':[0-9]+:\s*//'; then
    bad "unsafe outside hvm/rv64/src/aot.rs"
fi
cnt_hvm=$(grep -Rn 'unsafe' hvm/src --include='*.rs' | grep -vE ':[0-9]+:\s*(//|//!)' | wc -l)
cnt_vmw=$(grep -Rn 'unsafe' hvm/wire/src --include='*.rs' | grep -vE ':[0-9]+:\s*(//|//!)' | wc -l)
[ "$cnt_hvm" -le 0 ] || bad "hvm has unsafe occurrences: $cnt_hvm (whitelist empty in skeleton)"
[ "$cnt_vmw" -le 0 ] || bad "vmwire has unsafe occurrences: $cnt_vmw (whitelist empty in skeleton)"
has_forbid() { # crate dir: source attribute OR manifest [lints.rust]
    grep -rq 'forbid(unsafe_code)' "$1/src" 2>/dev/null && return 0
    grep -q 'unsafe_code = "forbid"' "$1/Cargo.toml" 2>/dev/null && return 0
    return 1
}
for d in base/sys base/field base/field/field-derive protocol/sys protocol/field protocol/action-derive protocol/base protocol/protocol mainnet/params mainnet/tx mainnet/exec-params sdk/core kit/chain fitshc/devchain kit/node base/api kit/api-service kit/api fullnode/hvm-api fullnode fullnode/api kit/db mainnet/mint-params mainnet/headers mainnet/x16rs fitshc desktop; do
    src=$(ls "$d/src" 2>/dev/null)
    if [ -n "$src" ]; then
        if ! has_forbid "$d"; then
            bad "$d missing forbid(unsafe_code) (source attribute or Cargo.toml lints table)"
        fi
    fi
done

say "== execution uses injected upgrade flags =="
# Fee schedules compare heights against chain-provided activation points.
# The hard-coded height guard below covers the entire HVM, including schedules.
if grep -RnE 'height\s*(>|<|>=|<=)' hvm/src --include='*.rs' --exclude-dir=contract_vm | grep -vE ':[0-9]+:\s*(//|//!|\*)' | grep -q .; then
    bad "HVM execution compares heights (must consume injected UpgradeFlags)"
fi

# CONTRACTS §14: mainnet heights / magic must not live in lower layers.
# Chain identity (magic, chain id) and upgrade height windows belong in
# devchain / fullnode (and mint consensus), never in
# base / protocol / node / hvm.
#
# Patterns (practical, avoid false-positive hell):
# - hard-coded skeleton chain magics 0xDE007A6E / 0xB5007A6E (dev / sample)
# - `magic = 0x…` / `MAGIC: u32 = 0x…` assignments
# - height compared to a decimal literal >= 1000 (mainnet-scale gates)
# Allowed: comment / doc lines. Test *code* that embeds a forbidden magic
# still fails (lower layers must not grow "just for tests" chain constants).
say "== lower layers forbid mainnet-ish magic / hard-coded height gates =="
# Chain-specific values belong to the mainnet profile. Wire constants and the
# parameter types themselves remain part of the protocol.
if grep -REn 'pub const MAINNET_(INSCRIPTION|DIAMOND_MINT|ASSET)_RULES\b' protocol/protocol/src --include='*.rs'; then
    bad "mainnet parameter instances belong in mainnet/params"
fi
if grep -REn '"(bid_window|pool_rejected|transaction_not_found|side_branch)"' base/api/src --include='*.rs'; then
    bad "node response codes belong in node-api"
fi
scan_magic_height() {
    local dir="$1"
    local hits
    hits=$(grep -RnE '0xDE00_?7A6E|0xB500_?7A6E|0xDE007A6E|0xB5007A6E' "$dir" --include='*.rs' 2>/dev/null \
        | grep -vE ':[0-9]+:\s*(//|//!|\*)' || true)
    if [ -n "$hits" ]; then
        bad "$dir embeds leaf/network magic (belongs in chain-spec crates)"
        printf '%s\n' "$hits" | head -n 5
    fi
    # Only flag const/static MAGIC bindings (field writes in tests are ok;
    # production code must read magic from ChainSpec, not invent consts).
    hits=$(grep -RnE '(const|static)\s+[A-Za-z0-9_]*MAGIC[A-Za-z0-9_]*\s*:\s*u32\s*=\s*0x[0-9A-Fa-f_]+' \
        "$dir" --include='*.rs' 2>/dev/null \
        | grep -vE ':[0-9]+:\s*(//|//!|\*)' || true)
    if [ -n "$hits" ]; then
        bad "$dir hard-codes network magic const (read from ChainSpec instead)"
        printf '%s\n' "$hits" | head -n 5
    fi
    hits=$(grep -RnE 'height\s*(>|<|>=|<=|==|!=)\s*[0-9]{4,}' "$dir" --include='*.rs' 2>/dev/null \
        | grep -vE ':[0-9]+:\s*(//|//!|\*)' || true)
    if [ -n "$hits" ]; then
        bad "$dir compares height to a hard-coded mainnet-scale constant"
        printf '%s\n' "$hits" | head -n 5
    fi
}
for d in protocol/base protocol/protocol kit/node hvm; do
    scan_magic_height "$d"
done

if [ "$FAIL" -eq 0 ]; then say "ALL CHECKS PASSED"; else say "CHECKS FAILED"; exit 1; fi
