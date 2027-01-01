# Signed continuations for ledger and asset cases

These two supplemental targets test what can be done from a specified opening or surviving tip. A record named `NEXT.<id>` refers to one frozen catalog case. Each record starts with its focal candidate, followed by one or more new attempts. The first candidate serves as the branch anchor. The tables count each subsequent block once. An anchor, its attempts and any projection IDs all refer to the same underlying prediction.

## Reproduce from the archive

Run from the fullnodetest package with Python assertions enabled and `zstd` available. The normal audit reads both the primary and supplemental journals directly. Each reader accepts a directory of `.jsonl.zst` or `.jsonl` streams and prefers the compressed file if both exist.

```sh
J=../outputs/consensus-semantics-verification/journals
O=target/continuations
python3 -B tests/semantic/evidence/ledger_next.py "$J" "$O/ledger.tsv"
python3 -B tests/semantic/evidence/assets_next.py "$J" "$O/assets.tsv"
```

To regenerate only the supplemental streams, use a fresh output directory. Each Rust binary reads its primary journal through `SEMANTIC_JOURNALS`. Without that variable, the binary emits just a standalone `SAMPLE.*` record for its smoke test.

```sh
J=../outputs/consensus-semantics-verification/journals
O=$(mktemp -d)
for group in ledger assets
do
  SEMANTIC_JOURNALS="$J/semantic_${group}.jsonl.zst" SEMANTIC_OUT="$O" \
    cargo test --locked -p fullnodetest --test "semantic_${group}_next" || exit 1
  python3 -B "tests/semantic/evidence/${group}_next.py" "$J" "$O/${group}.tsv" "$O" || exit 1
done
```

## Reading the tables

`id` and `next` identify the original case and its frozen continuation. `primary_position` is the zero-based focal block index in the primary record. `attempt` is the zero-based index in the supplemental record, starting at one because block zero is the anchor. The line numbers are one-based. Each record digest covers its uncompressed JSONL line including the newline. `checks` reports the independent byte, state, rejection or quantity assertions for that attempt. The assets table also gives the signed probe `route`, its separately predicted `expected` outcome and the original `catalog_reach` and `basis`. The ledger table uses the frozen catalog joined on `id` for those last two fields.

`reach` describes how the tested branch was constructed. `after` is the height difference from the focal attempt. Multiple attempts from one parent are alternatives. Their balances, fees and changes cannot be added together.

| Branch | Ledger attempts | Asset attempts | What was tested |
|---|---:|---:|---|
| CHILD | 81 | 186 | Exact published state and block hash from an accepted anchor |
| SIBLING | 75 | 96 | Same height, opening and previous hash as the anchor |
| AFTER_EMPTY | 2 | 0 | TX-071 and TX-072 repeat the transaction after an accepted coinbase-only candidate |
| AFTER_GRANT | 0 | 8 | Two separate probes per RBT refusal from the accepted funding block |
| REBOUND_OPENING | 11 | 0 | Identical opening at another height on a synthetic predecessor with no intervening confirmation claimed |
| SHIFTED_HISTORY | 1 | 0 | ERA-044 uses ERA-045's earlier inscription history at the same height |

All executions use strict Mainnet admission on detached histories. The ledger target retains original wire bytes for each anchor except AST. AST and all asset anchors rebind the candidate under a synthetic header, preserving every coinbase and transaction byte. The asset audit verifies each V3 receipt against its block hash and checks that the rest matches the original receipt bytes. The branch checks independently reconstruct the states, verify accepted deltas and receipts, and check that refusals leave the input state unchanged. Signature validity is exercised by Rust. The asset script separately checks the encoded supplemental requests and derives the role addresses from the recorded public keys. The scripts do not establish a chain from genesis or demonstrate live network inclusion.

## Ledger scope

The ledger audit reads `semantic_ledger` and `semantic_ledger_next`. It verifies 140 anchors and 170 additional blocks. The latter produced 83 acceptances and 87 refusals. Some block-level checks deliberately contain only a coinbase. Header or intrinsic checks can stop before any user transaction runs.

| Family | Anchors | Additional blocks | Principal observations |
|---|---:|---:|---|
| TX | 74 | 81 | Identity, reauthorization, fee and timestamp changes, duplicate markers, byte and signer boundaries, channel reuse and funding |
| AST | 13 | 15 | Retained HAC and SAT using signed balance floors on the surviving branch |
| GAS | 12 | 25 | Exact payable amounts and one-unit boundaries for HAC, assets and miner proceeds |
| BLK | 12 | 16 | Repeated transactions, payload size, author and reward checks, fee availability and precision |
| ERA | 29 | 33 | Historical activation, timing, typed return values, deadlines, sponsorship and inscription charges |

Read these ledger routes with the following limits.

* A repair or renewed signature demonstrates a specific alternative transaction. Full byte identity is claimed only where the probe checks it. TX-052 removes a guard and reaches a diamond-number failure. It provides no valid mint proof. TX-060 records the implementation's accepted empty selection and the subsequent duplicate check. Its policy question remains OPEN.
* TX-069 through TX-071 use model assumptions about an earlier transaction marker. TX-072 supplies a separate historical duplicate check. These exercise marker rules on prepared histories. The coinbase-only steps of TX-071 and TX-072 are counted among the 170 additional attempts.
* AST-041 uses a healthy execution control for a case whose local restoration failure is injected separately. Its floor probe uses the original opening. The control cannot reproduce a failed backend restoration. AST-021 and AST-042 also retain their model classification. The two BLK precision probes BLK-034 and BLK-035 use model balances.
* ERA-011, 015, 017, 018, 019, 025, 026, 029, 032 and 050 move the untouched opening to another height. ERA-026 has two such trials. This isolates height-dependent rules without proving availability through each intervening block. ERA-044 instead takes ERA-045's opening, where one inscription history occurred a block earlier.
* Balance floors attest to a threshold at the time of the action. A zero-balance check combines the recorded zero with failure of the first positive threshold. Sponsorship demonstrates spending rights when a separate witness covers the fee. The beneficiary's ability to pay that fee is a different condition.

## Asset scope

The asset audit reads `semantic_assets` and `semantic_assets_next`. It chooses the first row in catalog order for each selected combination of frozen attributes. The supplement contains 117 anchors and 290 additional signed blocks, with 156 acceptances and 134 refusals among the latter. The remaining asset cases retain their primary evidence. Matching a representative's final attributes does not establish additional executions for other cases.

| Family | Anchors | Additional blocks | Selection and signed test |
|---|---:|---:|---|
| CHN and ASSET | 2 | 4 | CHN-008 and ASSET-011 prepend a grant one zhu short or exactly sufficient and then submit the original signed transaction |
| FRC | 17 | 34 | Distinct A and B tick balances and channel states. Sponsor P covers the fee for spending one tick too much or exactly A's balance |
| TTL | 20 | 60 | Ordered ownership partitions, release state, settlement result and contract choice. Verify names and choice, then falsify order or ownership and choice separately |
| HLD | 6 | 18 | Retained IDs, owner, ordered names and inscription. Verify the public reads and falsify owner and inscription separately |
| NET | 17 | 43 | Program, recorded quote, P's residual atoms and decision. Compare the public quote with a false neighbor and retry outstanding even lots |
| RXP | 30 | 90 | Distinct projected triples for keys 01, 02 and 03. Try renewal, issuance and check-in separately through the existing selectors |
| RDM | 13 | 13 | Profile and decision. Request one zhu through the cash permit and check the surviving key, creation conflict and deletion rebate |
| RBT | 12 | 28 | Age, decision, physical key and projected live credit. Compare signed storage reads and allocation attempts at height 900001 |

The following conditions determine what the additional evidence can establish.

* TTL, RXP and RDM retain catalog reach MODEL. Real signed transactions exercise these prepared contracts and states. Their earlier histories are assumptions. A title probe at the surviving tip cannot observe a discarded transition. TTL uses the public choice together with a separate typed check of the stored close and release flags. HLD tests the retained title and content, with cooldown covered by the primary cases.
* NET's public function casts a missing key to unsigned zero. The audit checks the stored value separately to distinguish absence from an actual zero. The remaining-lot probe uses a single even deposit followed by a quote read. FRC's open-channel case first reuses the signed close before spending the released balance. A tick is one tenth of a zhu.
* RXP's extra calls exercise future permissions. The projected key values are independently reconstructed from storage bytes with one-byte value rent. RDM uses a new one-zhu request to isolate the permit path under a fresh budget. When the vault is empty the issuer first deposits one zhu in the same transaction. This does not extend the original budget sweep.
* RBT uses a signed one-HAC transfer from the setup miner. For a committed anchor the grant precedes the probe inside its child. For a refusal it occupies a sibling block at height 900000, followed by two independent children. This provides gas funds while keeping the storage timeline fixed. CHN and ASSET also change liquidity explicitly through signed grants.

The supplemental results never change a frozen decision, turn a model premise into a historical proof, or supply missing diamond work.
