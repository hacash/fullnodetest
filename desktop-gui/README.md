# Desktop chain acceptance

Run from the `fullnodetest` directory. The headless suite is a regular
workspace member. It needs neither GTK nor a desktop checkout.

```sh
export CARGO_TARGET_DIR="$(realpath -m "${CARGO_TARGET_DIR:-target}")"
cargo test --locked -p desktop-tests --lib
cargo build --locked -p desktop-tests --bin p2-test-node --example next-sandbox
```

The [CI runner](../scripts/desktop-regression.sh) combines these steps.
Use `--headless` for the Rust-only suite or `--wallet` (default) to include
the application tests. Use `--native` on Linux to also build and run
WebKit tests after installing the UI dependencies. Set `P2_SUPPORT` if
the native runner needs a separate sysroot. The CI script accepts either
`/path/to/p2-env` or `/path/to/p2-env/sysroot` (as exported by `env.sh`).

## Wallet tests

Use Python 3.11+, the sibling desktop checkout and its native build
prerequisites. On Linux these include GTK 3 and WebKitGTK 4.1.
The app tests below include the normal application tests, the real-chain
profile vectors and asset probes, the registry and node adapter tests,
and end-to-end signing, submission and recovery.

```sh
python3 desktop-gui/run.py check
python3 desktop-gui/run.py test
```

The runner prepares a temporary, standalone Cargo workspace. The wallet and headless node share the mainnet address policy.
It resolves the application's dependency paths relative to the original manifest,
links to the real Rust sources and frontend, and appends test module
declarations to private copies of the relevant module roots. Only the
wallet transport is substituted. The test provider delegates HTTP
requests to the original implementation. The product tree is never
patched. The wallet's private APIs stay private.

Use `python3 desktop-gui/run.py update-lock` after dependency changes and
review the separate GUI lockfile. Other actions pass `--locked`. Test
filters and additional Cargo options follow the action. For example, to
generate the synthetic T09 handoffs in a new temporary directory:

```sh
T09_FIXTURE_DIR="$(mktemp -d)" python3 desktop-gui/run.py test harness_fixtures -- --nocapture
```

## Isolated native GUI

Use disposable synthetic accounts, Xvfb, xdotool, Node.js and an isolated
network namespace. No external node or wallet data is required. Run the
following after building the headless tools above. The debug executable
has a distinct name and must never be distributed or launched against a
user profile. The harness allocates independent XDG directories.

```sh
npm --prefix ../desktop/ui ci
npm --prefix ../desktop/ui run build
python3 desktop-gui/run.py build
run="$(mktemp -d /tmp/wallet-gui.XXXXXX)"
unshare --user --map-root-user --net sh -c \
  'ip link set lo up && exec python3 -B desktop-gui/ui/wallet-p2-real-ui.py "$@"' sh \
  --binary "$CARGO_TARGET_DIR/debug/hacash-desktop-gui" \
  --test-node "$CARGO_TARGET_DIR/debug/p2-test-node" \
  --output "$run/gui" --peer --extended
```

For direct Python calls use `--support /path/to/p2-env`, the directory
containing `sysroot/usr/bin/Xvfb`. The independent
A/B harness is available as `desktop-gui/ui/wallet-p2-linux.py`.
The [Next payment test](../../desktop/docs/NEXT-RANKING-INTEGRATION.md)
uses the regular payment candidate binary and takes `next-sandbox` as an
explicit executable path. It never uses the DevKit GUI transport.
