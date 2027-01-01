# Signed continuations and canonical readbacks

[Eight histories](../../readback_history.rs) extend the [first-capture checks](ASSET_CROSSCHECK.md). The reader accepts the original and supplementary journals and writes a cross-reference with the two line numbers, full wire digests for every candidate, and the source and observer digests.

```sh
python3 -B scripts/semantic-controls.py --journals "$JOURNALS" \
  --out target/readback --only readback_history
python3 -B tests/semantic/evidence/readback_history.py "$JOURNALS" \
  target/readback/journals target/readback-check.tsv
```

For an API assertion the fixture installs the executed tip, body, height index, correct chain identity and full state image in a temporary SplitStorage. It reopens a chain reader, compares every installed state row, and dispatches an in-process GET through the account or HVM routes. The response uses the production JSON encoder. No socket, private key upload, external server, mining or legacy database is required. This checks the route result at a selected tip. A query says nothing about whether a transaction would pass admission. The stored block history before the installed tip is intentionally sparse.

| Source | Signed and observed evidence |
| --- | --- |
| STORE-008 | Reproduce the exact deployment and inherited call. On the published image, the status query at execution height 900001 returns U8(7) at A and U8(9) at L. The original code includes no public SGET method. Add one getter to L in a separate signed deployment and execute the unchanged business transaction. A inherits the getter. One signed view asserts both values at H+1. Its two siblings change one literal at a time and refuse at the corresponding assertion. |
| STORE-011 | Keep the failed Pure operation and its original parent. Invoke existing selector 13 in View mode. The host returns Nil to SSTAT before the method discards that response and returns U8(0). Verify that inner response with the passive observer. An alternate deployment adds a selector that asserts Nil itself. Both deployments reproduce the original InstDisabled(222) and have positive and false view assertions. |
| STORE-014 | Reopen the signed H+99 publication. At H+100 both the state query and the repeated route call retain ABCD as recoverable, with zero live and 100 recovery blocks remaining. The stored charge is still at H+99. |
| STORE-021 | Repeat the failed renewal at H+200 and check the exact unchanged parent through the HVM query function. The parent is a height fixture. A separate signed history supplies a reward-only tip at H+199 to the route. Repeating the renewal there also gives 553. Both queries report logical absence while the physical record remains. The additional reward belongs only to that second history. |
| ASSET-016 | Preserve the same parent, transaction body, first signature, ID and hash. Change only the signature count and append B's signature. The refusal becomes acceptance and the balance route returns the strings `80` and `20` for B and C. Full packet digests distinguish the candidates despite equal header hashes. |
| ASSET-019 | Match decimal 16, ten spaces and 32 tildes, A as issuer, the exact supply string and the full amount string for B. Compare against both account encodings. |
| ASSET-029 | After the full burn, reject the second issuance. Query the retained serial at the opening tip. Check issuer B, supply 100, metadata availability and absence from B's holdings. |
| ASSET-032 | Compare both registry responses and filtered holdings at serials 8191 and 8192, then the complete 20-entry B account against its serialized balance. |

The complete set comprises 26 block attempts and 17 route responses. Each block has two envelope controls and a passive observation. The [reader](readback_history.py) checks every original-to-supplement mapping before checking the added steps. Eight altered observations must fail, covering the exact signer, typed storage query, slot state, amount type, metadata and extra holding. Alternate deployments and dated openings keep their own qualifications.

