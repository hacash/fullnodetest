# Script calls across a library upgrade

Does the same script using the same library address observe a different quote after an upgrade? These ASSUMED, MODEL cases apply current address-based resolution. The script and arguments stay fixed unless a row changes the script explicitly.

## Inputs

Height 900000. Ordinary P pays fees and fallback. Script S holds 9 HAC, B and ordinary F have 0. Library L at r0 inherits locked Q, which has no parents or libraries. Q.f takes no arguments and returns U8(1). L has no local f. Its Change and Append both approve unless overridden. B inherits PayableHAC from another locked parent R independent of L. R's code writes B.k=7 from absent, registers B's own Deferred and returns Nil. Cleanup writes B.d=8. R.k=27 and Q.k=31 never change.

T is type 3. Register S's witness at top level with library table [L]. Select(1,1) first tries Main root ACTION for S→B 3 HAC, then P→F 11 zhu. S calls L.f through Ext(View), compares the data to U8(1), and returns Bool(false) on equality or Bool(true) otherwise. Main returns Nil on completion. Signatures, budgets and fees suffice.

U is a separate update of L from r0 to r1 adding local f with the same signature and result type, now returning U8(2). The old lookup domain already included f and its provider changes from Q to L, requiring old Change. Adding unrelated g alone keeps f's provider and uses old Append.

D denotes delivery, with S=6, B=3, F=0, B.k=7 and B.d=8. F denotes fallback, with S=9, B=0, F credited 11 zhu and both B keys absent. N rejects the focal block, preserving its parent with no current fees or business changes.

| ID | Order or variation | Decisive point | Outcome | Final revision |
|---|---|---|---|---|
| L01 | T alone | Q returns 1 via L. Script returns false | D | 0 |
| L02 | T then U in one block | Q first, old Change then authorizes the override | D, no reselection | 1 |
| L03 | U then T in one block | L returns 2, script returns true | F, B.Payable never reached | 1 |
| L04 | L03 but U only adds g | Old Append approves. Q still supplies f | D | 1 |
| L05 | L03 with old Change returning true and Append approving | Cannot substitute Append for Change | N, skip T | 0 |
| L06 | L02 but old Change returns true | T already completed cleanup when U fails | N, neither B key survives | 0 |
| L07 | T alone, script uses Use(View) | Only L itself searched. CallNotExist | N, unavailable fallback | 0 |
| L08 | U then T, script as in L07 | Use finds L.f returning 2 | F | 1 |
| L09 | L01 with script forwarding U8(1) as status | Valid ordinary result, invalid entry status | N | 0 |
| L10 | L03 with Ext(Edit) in script | P2SH rejects before target lookup | N including U | 0 |
| L11 | L10 but U confirmed in prior block | Same script error | N for T block alone | 1 |
| L12 | L01 with cleanup returning true after writing | No active AST after delivery | N | 0 |

Use independently valid addresses and parent funding for changed scripts. With D, T entry bases sum to 48+64+80+80=272 plus one 40-unit attempt. With F they sum to 48+64=112 plus 80 for attempts. In N record the actual prefix, including both cleanup paths in L06 and L12, without committing the charges. U has separate update and authorization costs. Ordinary f has no entry base. Probe lookup of f and B, R, Q and F from the surviving head.

## Design review

Address binding alone cannot promise identical business decisions across revisions. A script relying on a fixed quote needs an explicit stability condition or a suitably immutable dependency. Upgrades that change existing lookup results warrant stronger approval even if they only add a function to the local table. L03 and L04 isolate that distinction. See HOOK-R03–07, CODE-R03–09, [permissions](PERMISSIONS.md) and `hvm/src/action/p2sh.rs`.
