# Ledger cross-check

Run after the primary ledger checker, frame observation and write observation.

    python3 -B tests/semantic/evidence/ledger_crosscheck.py JOURNALS CHECKS OUTPUT.tsv

The program joins all 337 frozen ledger rows to their focal record by identifier, checking the catalog, journal and witness digests from ledger-cases.tsv. It checks the following properties separately from final ledger balances.

* Outer save, commit and undo sequence, identifier lookup and staging order, previously stored heights, the number of attempts made, publication, and which regular transactions were skipped after a refusal. A committed transaction checkpoint is provisional until the enclosing block freezes. BLK-025 through BLK-036 additionally compare the miner's intermediate balances, distinguishing subsidy, transfers, deferred aggregate credit and dust loss.
* AST wire data for the complete tree, including skipped alternatives. A small evaluator derives the selection order, termination, number of charged edges and retained business events from the supplied case notation and explicit fixtures. It compares observable balance reads, surviving event order, paths, versions and bodies, and transaction gas on success. The full executor trace supplies the dynamic component of gas.
* For the AST programs involving the VM, the checker binds entries, return data, cleanup, writes to transient state and the observed restored value. AST-037 reads 3 after writing 7. AST-036 has a discarded log and storage work. Neither the internal log quota nor reads hidden by an inner cache can be recovered from outer overlay data. The tree traversal in the table is a prediction constrained by observable reads and effects, not an instruction trace of branch selection.

Admission records have no executed transaction trace. An isolated refusal has a healthy signed sibling only. The PAY sweep rows use a sampled execution and the two OPEN rows keep that designation. The signed AST-037 case does not supply the isolated credit fixture. AST-040 uses the damaged state offered in the primary and does not replace the separate recovery observation. These distinctions preserve the limitations in ledger-cases.tsv. The checker does not establish origin reach or decide unresolved policies.

Five negative checks mutate copies of the data. They cover a wire operand, a balance read, a transient-state read, the order of miner effects and a historical identifier value. A successful run requires all five changes to be detected.
