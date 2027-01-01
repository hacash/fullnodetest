# IR · Block exits, entry decisions and pure computation

[36 cases](IR.tsv) distinguish function admission, executed instructions, caller-visible values and the candidate block's final writes. These are unexecuted derivations. Limits, error classes, rates and ordering beyond the documents are current assumptions. Artificial call budgets are marked MODEL.

## Inputs and ledger

Each row starts independently at H=900000 with one otherwise valid Type 3 transaction in the stated order. A is a funded ordinary primary signer, D another ordinary address, C a contract and L its library 0. D and C start with zero HAC. C and L lack status key k=0x6b. Predeployed versions were active before H−1. Deployment rows use fresh addresses. Read subsequent state at H+1 by default or on a replacement chain from the same parent after rejection. Unmentioned fields stay unchanged. Compare receipts when enabled. Traces and local metering need no on-chain record.

- Main is kind 44, marks zero, codeconf=1. M(x) means Main body RET(x). Explicit statement sequences have no extra wrapper. Numeric expression literals use U8, P0 through P3 for 0–3 and PU8 otherwise. T and F are Bool. B, R, LST denote IRBLOCK, IRBLOCKR, IRLIST. X means IRBYTECODE. Ed means IRLEAVE at depth d, with an optional value in parentheses. IF, IFR and WH denote IRIF, IRIFR, IRWHILE. Z(x,n) executes AST(EQ(x,n)) then END. NOP^n repeats at one level. S and S2 mean AstSelect with min=max of 1 and 2 respectively. P transfers 2 HAC A→C, D1 transfers 1 HAC A→D.
- BASE covers transaction record, block reward, fee, net gas and statistics. G sums the actual path within BASE. Charge 48 compute per Main entry, 80 per Abst and ⌈raw IR bytes/20⌉ per IR frame activation. Add executed instructions and dynamic costs including actual loads, arguments and copying. Charge the first cold load per contract version per transaction. Warm frames still pay IR. Each attempted AST child adds 40 transaction gas. Rollback retains spending. Rejections show only local deltas and cost zero on chain. c,r,s denote HVM compute, resource and storage. When listed separately compare only those buckets and charge outer actions normally. Use G for omitted costs without double-counting instruction prices.

## Depth-indexed early exits

**IR-R01** Start parsing each function with an empty block stack. Explicit B and R push result arities 0 and 1. With stack length m, Ed is valid in statement position for 0≤d<m and selects entry m−1−d. Arity 1 consumes one expression tree. After arity 0 the next bytes belong to the following node. Root, list, IF and WH add no layer. Ed cannot directly occupy an R tail, IFR arm or list tail. Validate position and target before selecting a branch. Functions have separate block stacks.

**IR-R02** Node depth ranges from 0 through 32 including instruction operands. Although d encodes up to 255, a valueless exit inside 32 consecutive B reaches at most d=31. A valued exit needs another level for its expression. B, R, LST and IRLISTR encode opcode plus a two-byte big-endian child count. LST (0xFA) and IRLISTR (0xF1) preserve intermediate stack values. A normal exit must leave zero or one value respectively, without consuming the surrounding stack. X uses a two-byte payload length. F9 is valid only as an IR exit opcode or ordinary data. The whole function needs a legal terminator. A local block end may have a successor. The end of a standalone program is no extra instruction.

**IR-R03** Treat target block entry as an empty relative stack. Update height on every reachable edge by consumed and produced values, preserving the outer prefix. Reject relative underflow, unequal merge heights, wrong result counts and unknown arity. Terminating edges have no ordinary successor. A cross-level Ed must satisfy its chosen target. Relative jumps add signed displacement to instruction end. Land on an instruction start and never enter a block's interior directly from outside. Invalid instruction targets raise JumpInDataSeg or JumpOverflow. Invalid block entry raises StackError.

**IR-R04** M(R[E0(0),NOP^k,1]) has raw length 8+k. At k=0 the raw hex is `EE F3 00 02 F9 00 24 25` and executable sequence `24 E2 00 02 42 25 EE`. Evaluate the value first, then JMPSL skips cleanup POP and suffix by k+2. P0, JMPSL, RET cost 3c total. B[E0,P0^n,NOP^q] END has executable length 4+2n+q because each ordinary statement value gets a POP. Mainnet caps executable function bytes at 16383 and the entire transaction at 16384 bytes. A +32768 displacement can give CompileError in an expanded input domain but lies outside mainnet-admissible functions. It cannot stand in for the 16383 boundary.

**IR-R05** A local exit ends only its target block. When an IF false arm resumes at the end of its own block it must still skip the true arm. Loop template U(p) allocates two U8 locals i,j in Main, initializes both to zero, uses PUT and GET to evaluate the following expression, asserts its result and j separately, then END. Increment with ADD. Reread the condition on every back edge.

    R[WH(i<4,B[i=i+1,IF(i==1,IRCONTINUE,NOP),IF(i==2,p,NOP),j=j+1]),9]

| p | Condition reads | Final i | j | R result |
| --- | --- | --- | --- | --- |
| E0 | 5 | 4 | 2 | 9 |
| BREAK | 2 | 2 | 0 | 9 |
| E1(i) | 2 | 2 | 0 | 2 |

## Values at different boundaries

**IR-R06** C's ordinary external function f(v) performs W then returns R[B[E1(v),ABT],0]. W means SPUT(k,7) and LOG1(1,7), together 148c base, 66s dynamic and two log bytes. Embed v as an expression. C.f() uses CALLEXT to C in the transaction address list with explicit Nil argument. Ordinary functions f, q and L's function omit forced output typing. q only reads SGET(k), asserts Nil and returns F.

Ordinary calls return data. Entry status accepts Nil, F, zero integers and scalars made entirely of zero bytes. T permits Revert only from Main, scripts and synchronous asset hooks. Other nonzero scalars cause Fault. Containers cannot be entry status. S skips only Revert, stops at its maximum and returns Revert to its parent below minimum. Rollback removes ledger changes and events and restores volatile snapshots, while gas spent, cumulative log bytes and cache remain.

**IR-R07** P's PayableHAC receives A and the encoded amount. It executes W then RET(R[B[E1(v),ABT],0]). u denotes CALLUSEPURE to a pure L function, e denotes CALLEXTVIEW to the same function. L returns R[E0(x),0]. Use retains C context. Abst rejects Ext before target resolution. If Ed first skips that call, dynamic permissions are never checked, but deployment still requires a valid static target. Construct returning T lacks synchronous transfer Revert semantics.

## RV64IM boundaries and metering

**IR-R08** An ordinary external wrapper in C invokes private K via CALLSELFPURE and uses the result as E0's value in R with empty Bytes as tail. Main passes b zero bytes to the wrapper, which forwards the argument unchanged to K and returns its result unchanged to Main. K is a userfunc with codeconf=2, fncnf=0 and Bytes→Bytes. Legacy calcfuncs is empty. Static checking requires pure even for a skipped suffix. K(b,n,m,t) uses valid profile 0, 8 KiB, input cap 17, output cap m and b zero input bytes. In the admission counterexample CALLSELFVIEW explicitly supplies 17 zero bytes to K(17,16,16,0). The single basic block has three single-cycle ADDI setting a0=t, a1=n, a7=0, then ECALL. Output memory stays zero. Normally return n zero bytes. Nonzero t or excess n gives CalcTrap. Nonzero kernel exit cannot represent entry T.

**IR-R09** Let I=⌈b/16⌉ and reserve Rmax=I+16+⌈m/16⌉. Check input and resources before startup. With remaining transaction gas g, compute c and resource r at the call, require min(g,r)≥Rmax. Allow 56×min(c,max(0,g−Rmax)) cycles. Startup costs 64+16×8=192 cycles. Successful K costs 196 cycles and 4c per invocation. Resource increments agree when declared and actual outputs occupy the same tier. Dual engines should agree on results, exit, cycles, registers and memory. Charge once. Artificial call-site balances need not be directly encodable by a mainnet gas field and are MODEL.

**IR-R10** Short-output settlement remains OPEN. CalcExec.resource and calc_exec describe actual output. The budget comment in CalcFnObj::run says declared maximum output is charged. Both reserve the maximum at admission. Different output tiers can change the next call's resource balance. Engine disagreements and deadlines are node execution conditions. Artificial disagreement is outside mainnet transaction construction.

## Local references

- IR-R01–05 use structured exits in `fitshc/IR-ARCHITECTURE.md`, result declarations in `docs/HVM-STACK-EFFECTS.md`, position, depth, jump and relative-stack rules in `hvm/wire/src/rt/ir/{position.rs,parse/mod.rs,build.rs}` and `hvm/codegen/src/{emit,exits}.rs`. Limits and prices are in `hvm/wire/src/rt/{cap,gas,bytecode/mod}.rs`, `hvm/src/gas/schedule.rs` and `mainnet/mint-params/src/lib.rs`.
- IR-R06–07 use lifecycle and settlement in `hvm/README.md`, status classification in `hvm/src/machine/entry/{invoke,returns}.rs`, permissions in `hvm/src/backend/contract_calls.rs`, select in `protocol/base/src/action_runtime.rs` and AST_SNAPSHOT_TRY_GAS in `mainnet/params/src/lib.rs`.
- IR-R08–10 use RV64 execution in `hvm/README.md`, verify_user_func_code in `hvm/codegen/src/contract/admission.rs`, cycles in `hvm/wire/src/rt/calc/{mod,decode/weights}.rs`, budgets in `hvm/src/calc.rs` and CalcRunLimits, CalcExec and CalcFnObj::run in `hvm/rv64/src/lib.rs`.

## Design review

- **Reservation and settlement need separate definitions.** For IR-036, input 17, 8 KiB memory and declared 17 reserve 2+16+2=20r. Actual 16 returns in one tier for 19r. After subtracting intervening δ from an opening 39+δ, the next call has 20r or 19r. Only 20r admits it. In the current source calc_exec uses actual output length and `hvm/src/calc.rs` passes exec.resource to charge_and_commit_buckets. This conflicts with the charging comment inside CalcFnObj::run. Recommend explicitly reserving maximum and settling actual output, including a separate rule for aborted calls. Keep IR-R10 and IR-036 OPEN pending protocol choice. The observed source alone cannot resolve it.
- **Skipped code still affects admission and activation cost.** For IR-001–002 an extra unreachable NOP at 20 raw bytes makes activation 1c more expensive. For IR-016–017 an extra NOP at 16383 executable bytes causes rejection. The two thresholds measure separate work under IR-R04. Show both raw and expanded lengths in compiler diagnostics and retain the distinction between per-frame IR charging and per-executed-instruction pricing.
