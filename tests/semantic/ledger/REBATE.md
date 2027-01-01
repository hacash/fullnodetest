# Gross exhaustion and rebate settlement

Run `cargo test --locked -p fullnodetest --test semantic_rebate` from fullnodetest with a fresh `SEMANTIC_OUT`. The ordinary and derived histories live in `semantic_rebate.jsonl` under distinct identifiers. The original GAS-030 and GAS-031 model rows are unchanged.

## Reach on the ordinary network

GAS-R08 stipulates U=100 and Q=120 before the last debit. Only three HVM storage operations currently add positive rebates. An effective SDEL credits the key cost 1024 plus unused live credit divided by 100 and rounded down. A miss or fully expired slot gives zero. Thus a surviving deletion already exceeds 120. SEDIT and SPATCH each cost at least 64 compute plus 4 × (20 + payload bytes) storage. Even one such step costs at least 144 before paying for the operands and the entry base. Its rebate posts only after a successful charge. Reverting a scope restores its prior rebate and retains spent gas. These cases exclude exact simultaneous U=100 and Q=120 under the installed rules.

The relevant paths are `hvm/src/backend/services/storage.rs`, `hvm/src/state/storage/write.rs`, `hvm/src/gas/settlement.rs`, `protocol/base/src/execution/exec_session/session.rs` and `protocol/base/src/execution/tx_view/gas.rs`.

## Exact model blocks

`REBATE.GAS-030` and `REBATE.GAS-031` have level MODEL_BLOCK. They use an independent DerivedEngine with chain ID 61002 and its own genesis. The test-only wire kind 61002 supplies the specified charge, rebate and optional last debit. The closed action set has only that kind. The ordinary Mainnet decoder rejects every such candidate. Production code handles the signed transaction, gas initialization, prepayment, settlement, fees, block receipts, storage batch and reopen. The model uses a detached opening with A holding 10 HAC, an empty B and an empty M at candidate height 810000.

Each `REBATE_MODEL ` note contains one JSON packet. In order these are `focal` and either `next_height` or `replacement`. The ordinary `blocks` array remains empty for these records. Parse the suffix as JSON and pass it to `journals.block(packet, stats, full=True)` for independent publication, receipt and accounting checks. The packet includes `configuration`, `chain_id`, `genesis`, `params_digest`, `kind`, `last`, `role`, `mainnet_decode_error`, `meter`, `txid` and the usual block fields. The receipt encodes gross and net usage. The diagnostic replay reports Q and the remaining counter. After settlement the remaining accessor returns zero. The running meter is separately checked inside the action and recorded in `remaining_before_settlement`.

| Record | Role | Last debit | Gross | Q | Remaining before settlement | Outcome | Net | Gas burn and refund, u238 |
|---|---|---:|---:|---:|---:|---|---:|---|
| REBATE.GAS-030 | focal | 0 | 100 | 120 | 47 | ACCEPT | 0 | 0 and 7350000 |
| REBATE.GAS-030 | next_height | 0 | 100 | 120 | 47 | ACCEPT | 0 | 0 and 7350000 |
| REBATE.GAS-031 | focal | 48 | 100 | 120 | 47 | REJECT | — | No settlement or publication |
| REBATE.GAS-031 | replacement | 47 | 147 | 120 | 0 | ACCEPT | 27 | 1350000 and 6000000 |

The next-height request starts with A down exactly the fee of 1000000 u238. The replacement uses the original parent of the refusal. All admissions verify the marker, miner, payer, fee totals, gas burn, reconciliation and exact escrow receipt. The model's block publisher commits and reopens the accepted child. The rejected attempt leaves the entire published parent unchanged.

## Signed ordinary controls

These use the standard action catalog and appear in `blocks`.

- `REBATE.MAIN-030` and `REBATE.MAIN-031` use SNEW at H−1 followed by SDEL at H. The surviving credit is 2079, giving Q=1044. In block 1, `P1 SDEL`, 22 NOPs and END plus the 48-compute entry base consume 100 and settle for zero. With 70 NOPs the body alone spends 100. The base fails against 47 remaining and restores the original physical slot. Its sibling with 69 NOPs uses all 147 and settles for zero. A separate next-height signer checks A's exact balance.
- `REBATE.MAIN-EDIT` obtains Q=120 with different gross costs. Seven signed setup transactions buy 3142 live periods on a 171-byte value at H−1. At H its remaining credit is 60012200 − 191 = 60012009. Editing to empty Bytes trims 12009 units against the new cap 60000000. The rebate is floor(12009/100) = 120. At budget 147 the body uses 147 and cannot pay the entry base. At budget 207 the body with 13 NOPs leaves 47 and fails. With 12 NOPs it pays 207 gross and 87 net. Without NOPs it pays 195 gross and 75 net.

The controls separately realize the gross boundary and the exact rebate. Only the derived model combines all frozen inputs. The supplied parent, independent chain identity and discarded diagnostic replay carry no historical Mainnet claim.
