# Integrated reference · Evidence boundary

This is the English review edition of the Hacash consensus derivations. The earlier working directory was `outputs/consensus-semantics-01` in the shared workspace. The English edition is self-contained. Paths inside the tables starting with a repository name are relative to that workspace, where `fullnodetest` and `hvm` are siblings.

## Source snapshots

[versions.tsv](versions.tsv) records the original six repository heads, working tree status counts and indexed file counts. [worktree.tsv](worktree.tsv) records the 787 selected files by path, byte count and SHA-256 at that time. It is a selective inventory. A checkout of the recorded heads alone cannot reproduce uncommitted files. These records do not identify a built node, historical network deployment or execution result.

At English review time 11 of those files differed. [source-delta.tsv](source-delta.tsv) records both digests and the new byte count for each. All 11 are in HVM, covering the guide, code generation, wire definitions and IR. Apply the delta to the original inventory to identify the reviewed files. Rounds 2 and 3 checked all 787 paths against this reviewed profile with no additional differences. A matching digest says nothing about the behavior of a program. Recheck the inventory when using a later checkout. Files outside the original selection have no such comparison.

## Profile 04

In round 4, 16 of those 787 paths differed from the round 3 profile. [profile-04.tsv](profile-04.tsv) lists each previous digest, new digest and new byte count. Apply this second overlay after source-delta.tsv. Some paths changed twice. The resulting inventory differs from the original on 21 paths. The 16 changes concern IR, code generation, validation and the input supplied by Main, raw code and prepared frames. The named opcode inventory is unchanged.

[ENT](../topics/ENT.md) explicitly assumes this profile for its IR examples. Earlier predictions retain their original scope. The 416 case reviews address those predictions under their stated premises. They do not establish compatibility of all older IR with profile 04. For any movement of payloads between profiles, identify the configured engine and entry, deployment time and calling height. An edited working file does not establish activation on any network.

Round 5 rechecked all 787 paths against both cumulative overlays. All matched profile 04. [The five new topics](ROUND5.md) assume those declarations and program-specific premises. This check does not identify code outside the inventory, a historical build or a network activation.

Round 6 rechecked the same 787 paths with the two overlays. All matched profile 04. [The six new models](ROUND6.md) add application agreements and explicit hypothetical programs. These agreements are local premises for review. They do not define new Hacash rules.

Round 7 found the same profile 04 after applying both overlays across the selected 787 paths. The [transition systems](CLOSURE7.md) describe conditional programs and fixed alphabets. Their reachability claims do not extend the source inventory.

Round 8 rechecked the 787 selected paths against profile 04 with both overlays. All matched. The [composition rules](ORDER8.md) add fixed transaction alphabets and explicit funding and observation assumptions. They leave source scope unchanged.

Round 9 rechecked the 787 selected paths against profile 04 with both overlays. All matched. The [interval rules](METER9.md) add declared program shapes, tariffs and account premises. Meter calculations are prospective and keep the prior source scope.

Round 10 rechecked the same 787 paths against profile 04 with both overlays. All matched. The [funding derivation](CASH10.md) varies opening balances and three independent gas bytes under the stated invariance assumptions.

Round 11 rechecked the same 787 paths with the profile 04 overlays. All matched. [Live balances](READS11.md) retains those premises and varies the effective funds read by the program before refund.

The integrated review rechecked all 787 tracked paths against the profile 04 overlays. All matched. The primary tables through edition 11 are unchanged. New derivations are conditional on this same source scope. See [the scope statement](REFERENCE.md).

## Byte meaning and IR scope

The [original inventory](opcodes-original.tsv) named 189 bytes, with IRLIST at 0xf1. The [review inventory](../catalog/opcodes.tsv) names 190, with IRLISTR at 0xf1 and IRLIST at 0xfa. [IR-R02](../topics/IR.md) uses the review declarations. IR-005 uses LST as a statement list. Preserve the byte profile when binding a scenario. The name alone cannot identify old bytes or establish whether any chain used them.

For the reviewed 190-byte inventory assume well-formed operands, normal fallthrough, a valid enclosing function and a list starting above a pre-existing stack prefix. Predict the following local results before using a list inside a larger transaction.

| ID | Net values left by the body | 0xfa IRLIST | 0xf1 IRLISTR | Reason |
|---|---:|---|---|---|
| V1 | 0 | legal statement | reject | missing expression value |
| V2 | 1 | reject | legal expression | statement leaked a value |
| V3 | 2 | reject | reject | excess values on both contracts |
| V4 | 0 or 1 after consuming the outer prefix | reject | reject | a matching final height cannot justify a read below the list's floor |

Neither list adds a target for IRLEAVE. In a nonfinal statement under one explicit block, changing the list form leaves the enclosing target at depth 0. Depth 1 still lacks a target. Check list arity on normal exits independently. Inspect `hvm/README.md`, `hvm/wire/src/rt/ir/position.rs` and `hvm/codegen/src/exits.rs` for the reviewed definitions.

These are conditional review examples. Do not reinterpret a historical payload merely because a local declaration changed. Before treating stored code as compatible, identify its actual validation and execution profile, and any height or version rule for old code invoked after activation.

