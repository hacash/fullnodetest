# DeFi test suite

Self-contained fitsh contract test corpus for the fullnode. It does not depend
on or mirror any external contract repository; all sources, locks, and state
fixtures live here.

## Layout

- `<group>/<name>.test.fitsh` — test entry (test DSL; embeds `debug <section> { }`)
- `<group>/<name>.test.fitsh.lock` — locked expectations
- `<group>/state*.json` — world/state fixtures
- `<group>/*.fitsh` — contract sources used by the entries
- `run-all.sh` — single acceptance gate

## Run

```bash
bash defi-tests/run-all.sh
```

The gate runs every entry in two modes (default and `--locked`) plus preflight,
old-asset/testvariant leftover checks, and a zero-write check over `defi-tests/`.

Run one entry directly:

```bash
cargo run --release --locked -p fitshc-tests --bin fitshc --offline -- \
  test defi-tests/<group>/<name>.test.fitsh \
  --state defi-tests/<group>/state.json --locked
```

## Conventions

- Every expected failure names its expected diagnostic; "any error" is not
  acceptable, and the failure must come from the case's own last step.
- Use the test DSL (`test.*` hooks) rather than the retired step DSL.
- `--locked` must be read-only; update locks only with an explicit bless.
