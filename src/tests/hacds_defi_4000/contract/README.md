# Contract snapshot provenance

Files in this directory are copies of the buildable snapshot at
`hacash/rust/fullnode/doc/hacdsdefi4000.loc/`:

| file | source |
| --- | --- |
| `HacdsDeFi4000.loc.fitsh` | `doc/hacdsdefi4000.loc/HacdsDeFi4000.loc.fitsh` |
| `score_sum.rs` | `doc/hacdsdefi4000.loc/score_sum.rs` |
| `score_sum.hcf1` | `doc/hacdsdefi4000.loc/out/score_sum.hcf1` |

They are committed here so the suite is self-contained; the test module embeds
them with `include_str!` / `include_bytes!` and
`ContractSource::with_rv64im_kernel`, which is the in-process equivalent of

```sh
cargo run -p fitshc-cli -- build HacdsDeFi4000.loc.fitsh \
    --calc score_sum=score_sum.rs --out-dir out
```

Refresh with:

```sh
cd hacash/rust/fullnode && sh doc/hacdsdefi4000.loc/build.sh
cp doc/hacdsdefi4000.loc/HacdsDeFi4000.loc.fitsh \
   doc/hacdsdefi4000.loc/score_sum.rs \
   doc/hacdsdefi4000.loc/out/score_sum.hcf1 \
   <this repo>/src/tests/hacds_defi_4000/contract/
```

A refresh changes the compiled size; `deploy_tx_size_probe` and
`HACDS.4000.DEPLOY.ADMISSION` will fail if the contract ever shrinks enough to
fit a transaction again — that is intentional.

See `docs/hacds-defi-4000-chain-sim.md` for the test report and the defects
this snapshot currently has.