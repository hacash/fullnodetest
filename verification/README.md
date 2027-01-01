# Frozen consensus verification

The archived results below predate the [revised inheritance rule](inheritance.md). The frozen predictions remain unchanged. Current HVM refuses CODE-014 and accepts CODE-017. HOOK-046 now uses separate single-provider controls. The [corrected IR-015 test](../tests/semantic/contracts/EDITIONS.md#editionir-015) requires JumpOverflow (206) on the original candidate. The archived mismatch below records the earlier expectation of 205.

[Read the findings](findings.md) · [Inspect all 5,212 observations](results.tsv) · [See the 72 exceptions](exceptions.tsv) · [Understand the evidence](evidence.md) · [Compare schedules](reproduction.md)

The campaign binds the [frozen predictions](../semantics/catalog/cases.tsv) to concrete inputs and runs the current execution engine. **The run is red.** Both the prediction and execution refuse IR-015. The observed first error is 206, while the frozen prediction requires 205. No bound primary with a definite accept or refuse prediction exhibited the opposite decision. Another 71 primary claims remain blocked or incomplete.

| Domain | Primary cases | Match | Mismatch | Blocked | Incomplete |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ledger and admission | 337 | 334 | 0 | 0 | 3 |
| Assets and storage | 1,260 | 1,251 | 0 | 0 | 9 |
| Contracts and calls | 1,555 | 1,495 | 1 | 58 | 1 |
| Receivers and reentry | 2,060 | 2,060 | 0 | 0 | 0 |
| **Total** | **5,212** | **5,140** | **1** | **58** | **13** |

A match applies to the chosen input and checked fields. Among the 5,140 matches, 61 have SPEC support, 746 derive from stated premises and 4,333 depend on assumptions awaiting independent approval. The four OPEN rows remain undecided. A successful execution on an artificial parent establishes a conditional result. It cannot prove that the parent occurred on mainnet or that every possible state is covered.

## Start with one case

1. Search [the exceptions](exceptions.tsv) or choose one of the [76 topics](topics.tsv). The [results](results.tsv) identify the exact journal, one-based line, focal block, outcome, code and opening and closing digests. The observation must be selected by the fixture's structure before examining the outcome.
2. Look up the ID in [assurance.tsv](assurance.tsv). It records which fields the domain checker compared, how the input was reached, the relevant frame, portfolio and probe references, and any weaker premises. [Claims](claims.tsv) provides rollback counts and the authority of the conclusion.
3. Use [supplements.tsv](supplements.tsv) to find extra controls for special premises. [Decision sites](decision-sites.tsv) covers every expected or observed refusal, including local aborts and two unmatched premises. [Refusals](refusals.tsv) gives the transaction stop, last exit, host wrapping and explicit error prediction when present. The alternate experiments retain separate identities. Interpret the outcome with [the frozen criteria](../semantics/ACCEPTANCE.md).
4. In a generated report, open `index.html` locally in a modern browser with gzip DecompressionStream support. A fragment such as `#IR-015` selects a case. The file embeds its data. The full signed packets, intermediate effects, controls and per-check logs are in the companion `journals` and `checks` directories.

To extract a complete record after the evidence checks have finished, run the following from `fullnodetest`. A successful extraction means the files and indexes agree. The verdict stays in `review.json`.

```sh
python3 -B scripts/semantic-case.py --root target/baseline-run \
  --out target/selected-cases IR-015 RCL-023 AST-040 INS-032

# Materialize one directory per primary case, including the exceptions.
python3 -B scripts/semantic-case.py --root target/baseline-run \
  --out target/all-cases --all
```

The [extractor](../scripts/semantic-case.py) writes the original JSON lines without changing the packets. Each directory includes the frozen row and scope, source coordinates, full history hashes, signed probes, passive trace and any indexed controls. For a bound packet it also exports its wire bytes and, when available, receipts and a key-by-key `state.tsv`. Use the two presence indicators to distinguish an absent key from an empty value. The [evidence map](evidence.md) explains the model and admission cases.

## Reproduce

Use the full Hacash workspace with its sibling crates. From the `fullnodetest` directory use the workspace Rust toolchain and lockfile, Python 3.10 or newer with assertions enabled, a POSIX filesystem with FIFOs, Zstandard and either a Z3 executable or libz3. The large release run needs space for compiled binaries, compressed journals and temporary inputs. Use a new output directory for every command that captures or audits evidence.

```sh
sha256sum --check --quiet tests/semantic/baseline.sha256
python3 -B scripts/semantic-campaign.py --plan --with-controls

# Reproduce the four precedence controls and the separate edition probes.
python3 -B scripts/semantic-campaign.py --only semantic_editions --out target/edition-controls

# Reproduce the original discrepancy with all ordinary contract histories.
python3 -B scripts/semantic-campaign.py --only semantic_contracts --out target/contract-observations

# Run the full release matrix, disk readback, evidence checks and signed controls.
python3 -B scripts/semantic-campaign.py --parallel 5 --threads 2 --build-jobs 3 --with-controls \
  --out target/baseline-run

# Repeat the evidence checks on completed captures, without executing the node.
python3 -B scripts/semantic-campaign.py --parallel 4 --audit target/baseline-run/journals \
  --audit-controls target/baseline-run/controls/journals \
  --out target/baseline-audit

# Alternatively run the extra controls separately on completed primary captures.
python3 -B scripts/semantic-controls.py --journals target/baseline-run/journals \
  --parallel 3 --threads 2 --out target/extra-signed

# Independently execute and reopen the additional candidates with full openings.
python3 -B scripts/semantic-heads.py --root target/baseline-run --parallel 3 \
  --out target/additional-heads

# Recheck the saved redb records without executing the node.
python3 -B scripts/semantic-heads.py --root target/baseline-run \
  --audit target/additional-heads --out target/rechecked-heads
```

The control target should finish successfully. For this edition the original contract target fails its IR-015 assertion after writing the journal. The complete command continues through dependent jobs and the audit. Its exit status remains nonzero. The audit-only command also returns nonzero because the results reader reports the discrepancy. Inspect `failures.json`, `checks/audits.tsv` and `checks/logs`. Treat any additional failing test, missing stream, changed hash or audit failure as a separate finding. Blocked and incomplete rows remain visible even if the Rust process for that family succeeds.

The campaign schedules 100 capture jobs. It checks [233 compiled Rust tests](tests.tsv) across 30 targets against 292 test assignments. It includes explicitly ignored sweeps, independent origins, sensitivity controls, ordered state transitions and the two envelope modes where applicable. A separate integration target exercises durable storage. A regular unfiltered Cargo invocation alone omits the large domains. [The fixture guide](../tests/semantic/API.md) describes single-target development and evidence capture.

With `--with-controls` the runner adds [19 tests](control-tests.tsv) in seven targets and 21 captures. Each group has signed histories, envelope rechecks and VM traces. The [control summary](controls.tsv) covers all 564 histories and 2,784 submitted blocks. Running the audit on a completed set with `--audit-controls` reads the existing logs. Running the separate command with `--journals` executes those seven targets again.

The [additional redb command](../scripts/semantic-heads.py) selects full opening images outside the normal physical run. Use `--plan` on the same command to see each group and its partition count. The run is large. `--temporary /dev/shm` uses a memory-backed filesystem for disposable databases on a Linux host with adequate free memory. The compressed reports remain under `--out`.

The first schedule reopened 1,774,192 candidate heads across the [disk group](physical.tsv) and [additional streams](additional-heads.tsv). The [partition records](additional-parts.tsv) identify the executable and input digests. The [auxiliary checks](auxiliary.md) bring the total to **2,043,138 reopens** before the second schedule. The [evidence guide](evidence.md) gives counts, exclusions and storage limits.

## Read the reports

| Question | Index |
| --- | --- |
| Which files and rules were frozen? | [356-file manifest](../tests/semantic/baseline.sha256), [233 table treatments](tables.tsv), [runtime sources and Profile 04](sources.tsv) |
| How do results vary by scope and evidence? | [Dimensions](dimensions.tsv), [topics](topics.tsv), [per-case qualifications](assurance.tsv) |
| Which inputs and calculations actually ran? | [Capture inventory](campaign.tsv), [category totals](categories.tsv), [receipt and admission pairs](paired.tsv), [per-case execution paths](path-checks.tsv), [disk heads](physical.tsv), [state operations](state-effects.tsv) |
| Which cases need a decision or more evidence? | [Findings](findings.md), [exception list](exceptions.tsv), [policy choices](policy-choices.tsv), [special controls](supplements.tsv) |
| Where are the trace, cost and publication data? | [Evidence map](evidence.md), [cost interpretation](../tests/semantic/evidence/COSTS.md), [attempted charges](attempt-costs.tsv), [HVM program selection](../tests/semantic/evidence/DISPATCH_TRACE.md), [refusals and aborts](../tests/semantic/evidence/REFUSALS.md) |
| What did the auxiliary HVM and ledger cases exercise? | [Signed probes and typed exits](auxiliary.md), [56 family totals](auxiliary.tsv), [176 abstract hook entries](abst-entries.tsv), [420 reentry combinations](reentry.tsv) |
| Which tests ran and what changed on repetition? | [Rust results](executed-tests.tsv), [auxiliary executions](auxiliary-tests.tsv), [repeated decisions](repeat-primary.tsv), [comparison rules and totals](reproduction.md) |
| Do the exported packets and database images agree? | [Per-case file hashes and key counts](artifacts.tsv), [export checks](reproduction.md#comparing-the-exported-cases) |

The primary count is fixed. Grid points, alternate controls, false assertions, observation passes, disk checks and a second execution schedule never create additional primary predictions. This campaign concerns the current node. It does not compare the legacy and current nodes.

