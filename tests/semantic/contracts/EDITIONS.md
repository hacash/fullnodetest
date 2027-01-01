# Signed controls for CODE-052, HOOK-037 and IR-015

Run `cargo test --locked -p fullnodetest --test semantic_editions` with a fresh `SEMANTIC_OUT` directory. The output file is `semantic_editions.jsonl`. Each ID below identifies one additional observation. The original records, assumptions and discrepancy are retained. All indices into arrays are zero based.

## EDITION.CODE-052

The signed deployment at block 0 creates A at revision zero and nineteen peers. An Append hook authorizes two alternative signed edits on this exact parent. Each branch appends the same selector and sets revision one, with a different single-byte constant. The wrapper visits nineteen distinct peers. Replacing the redundant twentieth peer lookup from the original model with the approval hook and inert padding preserves A's size of 613 bytes and its load charge of 42. The records are independently encoded and checked against the stored image, edition digest and revision.

| Branch | Append | Read at next height | Fresh check | Values resumed into Main |
|---|---:|---:|---:|---|
| 8 | 1 | 2 | 3 | 0, 8, 8, 0 |
| 3 | 4 | 5 | 6 | 0, 3, 3, 0 |

The ordinary signed transaction is byte identical in blocks 2 and 5. Its first Main fills the table with A and nineteen peers. Two further Mains read the constant. A fourth Main revisits every peer. The 1897 units include a single cold charge per image and two one-unit comparisons. The fresh check costs 80 compute and 43 resource. It loads A again. The two Append calls each cost 81 compute and 42 resource before their separate storage fee.

These observations establish the behavior of fresh siblings under identical signed reads. A signed update advances the revision. The same-revision hot replacement in CODE-R10 still requires the original CODE-052 draft. Table occupancy follows from peer lookups and the cold charges.

## EDITION.HOOK-037

This group has level MODEL_BLOCK. The ordinary `blocks` array contains Mainnet deployments and requests. Each `HOST_MODEL ` note contains JSON for a separate strict execution of the same request on the same opening under HostPolicyModel. The engine delegates all parameters, consensus data, address rules, lifecycle, handlers and transaction rules to Mainnet. Its HVM binding changes only the policy for host kind 14 from TopOnly to EditOnly. The chain ID and parameter digest therefore remain identical. The policy label and distinct model packet identify the modified engine. These results are conditional on that change.

| Model role | Mainnet block | Ordinary result | HostPolicyModel result | Model C/R |
|---|---:|---|---|---|
| focal | 1 | ActDisabled 223 | OutOfCallDepth 407 | 226/43 |
| depth_one | 2 | ACCEPT 218 | ACCEPT 218 | 179/39 |
| no_permit | 4 | ActDisabled 223 | ACCEPT 271 | 228/43 |

Blocks 0 and 1 reproduce HOOK-037's signed setup and candidate. The setup funds A with 9 HAC. The supplied candidate opening sets P to 100 HAC. Main pays B 3 HAC and B's Payable attempts a payment of 1 HAC from A to U. Both errors are enclosed by ActCallError 604. Under EditOnly the depth checker refuses entry to A.Permit at active depth 2 and limit 1. The independent local replay sees exactly two frames and both unrecovered ACTION calls. Two entry bases of 48 and 80 plus two PBUF/ACTION pairs of 1 and 48 account for all 226 compute. No third entry base or published charge survives. Resource includes four additional units for dispatch of the inner action.

The depth_one request executes that same inner code directly from Main. A.Permit runs and A ends with 8 HAC, U with 1 HAC. Both engines publish identical receipts and child IDs. Block 3 deploys a second B whose nested transfer uses authorized P instead of A. The unchanged outer call then needs no third entry. Under EditOnly B keeps 3 HAC and U receives 1 HAC. The unchanged ordinary host refuses the same call. This isolates depth from host access.

The model JSON contains the usual wire, parent, height, hash, outcome, publication and either error or child, changes, gas and receipts. Additional fields include configuration, role, chain_id, params_digest, kind, policy, reentry_level, txid, local, frames and action_sites. Feed the parsed suffix to `journals.block(packet, stats, full=True)` for an independent reconstruction. The local array comes from a disposable instrumented replay. The verdict comes from strict block execution. Publication uses the same isolated storage and reopen procedure as the ordinary controls.

## EDITION.IR-015

Each sibling keeps the same signed transaction fields outside the action and signature. The six-byte IR body is `IRBLOCK 0 n IRLEAVE 0 last`. Changing n moves the destination by one instruction. Changing last separately controls the terminal opcode.

| Block | n | last | Jump target | Installed execution |
|---|---:|---|---|---|
| 0 | 1 | END | PC 3 | ACCEPT 51 |
| 1 | 1 | NOP | PC 3 | CodeNotWithEnd 205 |
| 2 | 2 | END | PC 4 | JumpOverflow 206 |
| 3 | 2 | NOP | PC 4 | JumpOverflow 206 |

The lowered sequence has a three-byte JMPSL and one terminal byte. PC 4 lies just outside that sequence. Jump validation preempts the terminal check in both PC 4 cases. The refusals occur before any frame or gas debit. Block 3 exactly reproduces block 2 of the original IR-015 record. The frozen 205 prediction assumed that a resolved block label must identify a valid instruction. The current primary test requires 206 for that same signed candidate and retains 205 for the sibling without a jump. The archived report preserves the original discrepancy.
