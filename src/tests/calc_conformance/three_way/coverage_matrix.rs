pub type CovItem = (&'static str, &'static str, &'static str);

pub const SITE_ITEMS: [&str; 47] = [
    "s:bank-int:ImcRemap",
    "s:bank-bytes:ImcRemap",
    "s:frame-slot:Im",
    "s:frame-slot:Imc",
    "s:frame-slot:ImcRemap",
    "s:pool-active:Im",
    "s:pool-active:Imc",
    "s:pool-active:ImcRemap",
    "s:ref-mv:ImcRemap",
    "s:join-u64:Im",
    "s:join-u64:Imc",
    "s:join-u64:ImcRemap",
    "s:join-bytes:Im",
    "s:join-bytes:Imc",
    "s:join-bytes:ImcRemap",
    "s:choose-eager-int:Im",
    "s:choose-eager-int:Imc",
    "s:choose-eager-int:ImcRemap",
    "s:choose-eager-bytes:Im",
    "s:choose-eager-bytes:Imc",
    "s:choose-eager-bytes:ImcRemap",
    "s:xop-bank:ImcRemap",
    "s:xop-frame:Im",
    "s:xop-frame:Imc",
    "s:xop-frame:ImcRemap",
    "s:nil-arm-eqneq",
    "s:nil-arm-ord",
    "s:nil-arm-arith",
    "s:nil-arm-bytes",
    "s:nil-arm-cbytes",
    "s:nil-arm-xopold",
    "s:nil-arm-param72",
    "s:nil-arm-req76",
    "s:thunk-90",
    "s:thunk-71",
    "s:thunk-91",
    "s:thunk-72",
    "s:thunk-76",
    "s:thunk-user",
    "s:output-copy-wide",
    "s:needs-zero",
    "s:mul-merge-applied",
    "s:list-frame-block",
    "s:list-rodata",
    "s:len-shadow",
    "s:byte-fuse-wide",
    "s:pair-fuse-sd",
];

pub const UNREACHABLE: &[(&str, &str)] = &[
    (
        "op:POP:Im",
        "POP is a bytecodegen artifact (compile.rs compile_if/compile_while push POP during code emission, vm/src/ir/compile.rs:35,206,232,240) - never an IRNode, so no fitsh body lowers through it. The only route to a POP in HVM bytecode is the bytecode{} splice, which rv64 rejects as IRBYTECODE (a denominator rx: item).",
    ),
    (
        "op:POP:Imc",
        "Same bytecodegen-artifact argument as op:POP:Im - POP never appears as an IRNode in any fitsh body, in any lowering mode.",
    ),
    (
        "op:POP:ImcRemap",
        "Same bytecodegen-artifact argument as op:POP:Im - POP never appears as an IRNode in any fitsh body, in any lowering mode.",
    ),
    (
        "t:poolld:Im",
        "The literal-pool scheme is constructed ONLY inside the ImcRemap block (rv64.rs:2077, pool_base_reg at :2141-2145 when lit_sites >= 4) - Im/Imc never activate a pool, so no PoolLd/PoolOff emission can exist in them.",
    ),
    (
        "t:poolld:Imc",
        "Pool scheme is ImcRemap-only (rv64.rs:2077,2141-2145).",
    ),
    (
        "t:pooloff:Im",
        "Pool scheme is ImcRemap-only (rv64.rs:2077,2141-2145).",
    ),
    (
        "t:pooloff:Imc",
        "Pool scheme is ImcRemap-only (rv64.rs:2077,2141-2145).",
    ),
    (
        "s:pool-active:Im",
        "Pool scheme is ImcRemap-only (rv64.rs:2077,2141-2145).",
    ),
    (
        "s:pool-active:Imc",
        "Pool scheme is ImcRemap-only (rv64.rs:2077,2141-2145).",
    ),
];

pub const DENOMINATOR_LEN: usize = 371;

pub static COVERAGE_ITEMS: &[CovItem] = &[
    (
        "op:P0:Im",
        "Lowering path of IR opcode P0 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P0:Imc",
        "Lowering path of IR opcode P0 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P0:ImcRemap",
        "Lowering path of IR opcode P0 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P1:Im",
        "Lowering path of IR opcode P1 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P1:Imc",
        "Lowering path of IR opcode P1 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P1:ImcRemap",
        "Lowering path of IR opcode P1 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P2:Im",
        "Lowering path of IR opcode P2 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P2:Imc",
        "Lowering path of IR opcode P2 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P2:ImcRemap",
        "Lowering path of IR opcode P2 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P3:Im",
        "Lowering path of IR opcode P3 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P3:Imc",
        "Lowering path of IR opcode P3 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:P3:ImcRemap",
        "Lowering path of IR opcode P3 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU8:Im",
        "Lowering path of IR opcode PU8 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU8:Imc",
        "Lowering path of IR opcode PU8 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU8:ImcRemap",
        "Lowering path of IR opcode PU8 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU16:Im",
        "Lowering path of IR opcode PU16 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU16:Imc",
        "Lowering path of IR opcode PU16 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PU16:ImcRemap",
        "Lowering path of IR opcode PU16 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUF:Im",
        "Lowering path of IR opcode PBUF under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUF:Imc",
        "Lowering path of IR opcode PBUF under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUF:ImcRemap",
        "Lowering path of IR opcode PBUF under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUFL:Im",
        "Lowering path of IR opcode PBUFL under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUFL:Imc",
        "Lowering path of IR opcode PBUFL under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PBUFL:ImcRemap",
        "Lowering path of IR opcode PBUFL under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PNBUF:Im",
        "Lowering path of IR opcode PNBUF under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PNBUF:Imc",
        "Lowering path of IR opcode PNBUF under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PNBUF:ImcRemap",
        "Lowering path of IR opcode PNBUF under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PTRUE:Im",
        "Lowering path of IR opcode PTRUE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PTRUE:Imc",
        "Lowering path of IR opcode PTRUE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PTRUE:ImcRemap",
        "Lowering path of IR opcode PTRUE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PFALSE:Im",
        "Lowering path of IR opcode PFALSE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PFALSE:Imc",
        "Lowering path of IR opcode PFALSE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PFALSE:ImcRemap",
        "Lowering path of IR opcode PFALSE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU8:Im",
        "Lowering path of IR opcode CU8 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU8:Imc",
        "Lowering path of IR opcode CU8 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU8:ImcRemap",
        "Lowering path of IR opcode CU8 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU16:Im",
        "Lowering path of IR opcode CU16 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU16:Imc",
        "Lowering path of IR opcode CU16 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU16:ImcRemap",
        "Lowering path of IR opcode CU16 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU32:Im",
        "Lowering path of IR opcode CU32 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU32:Imc",
        "Lowering path of IR opcode CU32 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU32:ImcRemap",
        "Lowering path of IR opcode CU32 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU64:Im",
        "Lowering path of IR opcode CU64 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU64:Imc",
        "Lowering path of IR opcode CU64 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CU64:ImcRemap",
        "Lowering path of IR opcode CU64 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CBYTES:Im",
        "Lowering path of IR opcode CBYTES under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CBYTES:Imc",
        "Lowering path of IR opcode CBYTES under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CBYTES:ImcRemap",
        "Lowering path of IR opcode CBYTES under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ADD:Im",
        "Lowering path of IR opcode ADD under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ADD:Imc",
        "Lowering path of IR opcode ADD under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ADD:ImcRemap",
        "Lowering path of IR opcode ADD under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SUB:Im",
        "Lowering path of IR opcode SUB under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SUB:Imc",
        "Lowering path of IR opcode SUB under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SUB:ImcRemap",
        "Lowering path of IR opcode SUB under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MUL:Im",
        "Lowering path of IR opcode MUL under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MUL:Imc",
        "Lowering path of IR opcode MUL under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MUL:ImcRemap",
        "Lowering path of IR opcode MUL under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIV:Im",
        "Lowering path of IR opcode DIV under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIV:Imc",
        "Lowering path of IR opcode DIV under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIV:ImcRemap",
        "Lowering path of IR opcode DIV under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MOD:Im",
        "Lowering path of IR opcode MOD under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MOD:Imc",
        "Lowering path of IR opcode MOD under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MOD:ImcRemap",
        "Lowering path of IR opcode MOD under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:POW:Im",
        "Lowering path of IR opcode POW under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:POW:Imc",
        "Lowering path of IR opcode POW under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:POW:ImcRemap",
        "Lowering path of IR opcode POW under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MAX:Im",
        "Lowering path of IR opcode MAX under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MAX:Imc",
        "Lowering path of IR opcode MAX under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MAX:ImcRemap",
        "Lowering path of IR opcode MAX under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MIN:Im",
        "Lowering path of IR opcode MIN under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MIN:Imc",
        "Lowering path of IR opcode MIN under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:MIN:ImcRemap",
        "Lowering path of IR opcode MIN under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CLAMP:Im",
        "Lowering path of IR opcode CLAMP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CLAMP:Imc",
        "Lowering path of IR opcode CLAMP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CLAMP:ImcRemap",
        "Lowering path of IR opcode CLAMP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABSDIFF:Im",
        "Lowering path of IR opcode ABSDIFF under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABSDIFF:Imc",
        "Lowering path of IR opcode ABSDIFF under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABSDIFF:ImcRemap",
        "Lowering path of IR opcode ABSDIFF under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVUP:Im",
        "Lowering path of IR opcode DIVUP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVUP:Imc",
        "Lowering path of IR opcode DIVUP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVUP:ImcRemap",
        "Lowering path of IR opcode DIVUP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVEXACT:Im",
        "Lowering path of IR opcode DIVEXACT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVEXACT:Imc",
        "Lowering path of IR opcode DIVEXACT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:DIVEXACT:ImcRemap",
        "Lowering path of IR opcode DIVEXACT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHL:Im",
        "Lowering path of IR opcode BSHL under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHL:Imc",
        "Lowering path of IR opcode BSHL under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHL:ImcRemap",
        "Lowering path of IR opcode BSHL under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHR:Im",
        "Lowering path of IR opcode BSHR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHR:Imc",
        "Lowering path of IR opcode BSHR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BSHR:ImcRemap",
        "Lowering path of IR opcode BSHR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BXOR:Im",
        "Lowering path of IR opcode BXOR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BXOR:Imc",
        "Lowering path of IR opcode BXOR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BXOR:ImcRemap",
        "Lowering path of IR opcode BXOR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BOR:Im",
        "Lowering path of IR opcode BOR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BOR:Imc",
        "Lowering path of IR opcode BOR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BOR:ImcRemap",
        "Lowering path of IR opcode BOR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BAND:Im",
        "Lowering path of IR opcode BAND under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BAND:Imc",
        "Lowering path of IR opcode BAND under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BAND:ImcRemap",
        "Lowering path of IR opcode BAND under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:EQ:Im",
        "Lowering path of IR opcode EQ under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:EQ:Imc",
        "Lowering path of IR opcode EQ under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:EQ:ImcRemap",
        "Lowering path of IR opcode EQ under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NEQ:Im",
        "Lowering path of IR opcode NEQ under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NEQ:Imc",
        "Lowering path of IR opcode NEQ under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NEQ:ImcRemap",
        "Lowering path of IR opcode NEQ under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LT:Im",
        "Lowering path of IR opcode LT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LT:Imc",
        "Lowering path of IR opcode LT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LT:ImcRemap",
        "Lowering path of IR opcode LT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GT:Im",
        "Lowering path of IR opcode GT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GT:Imc",
        "Lowering path of IR opcode GT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GT:ImcRemap",
        "Lowering path of IR opcode GT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LE:Im",
        "Lowering path of IR opcode LE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LE:Imc",
        "Lowering path of IR opcode LE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LE:ImcRemap",
        "Lowering path of IR opcode LE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GE:Im",
        "Lowering path of IR opcode GE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GE:Imc",
        "Lowering path of IR opcode GE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GE:ImcRemap",
        "Lowering path of IR opcode GE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOT:Im",
        "Lowering path of IR opcode NOT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOT:Imc",
        "Lowering path of IR opcode NOT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOT:ImcRemap",
        "Lowering path of IR opcode NOT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AND:Im",
        "Lowering path of IR opcode AND under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AND:Imc",
        "Lowering path of IR opcode AND under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AND:ImcRemap",
        "Lowering path of IR opcode AND under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:OR:Im",
        "Lowering path of IR opcode OR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:OR:Imc",
        "Lowering path of IR opcode OR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:OR:ImcRemap",
        "Lowering path of IR opcode OR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CHOOSE:Im",
        "Lowering path of IR opcode CHOOSE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CHOOSE:Imc",
        "Lowering path of IR opcode CHOOSE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CHOOSE:ImcRemap",
        "Lowering path of IR opcode CHOOSE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CAT:Im",
        "Lowering path of IR opcode CAT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CAT:Imc",
        "Lowering path of IR opcode CAT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CAT:ImcRemap",
        "Lowering path of IR opcode CAT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BYTE:Im",
        "Lowering path of IR opcode BYTE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BYTE:Imc",
        "Lowering path of IR opcode BYTE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:BYTE:ImcRemap",
        "Lowering path of IR opcode BYTE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CUT:Im",
        "Lowering path of IR opcode CUT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CUT:Imc",
        "Lowering path of IR opcode CUT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:CUT:ImcRemap",
        "Lowering path of IR opcode CUT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LEFT:Im",
        "Lowering path of IR opcode LEFT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LEFT:Imc",
        "Lowering path of IR opcode LEFT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LEFT:ImcRemap",
        "Lowering path of IR opcode LEFT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RIGHT:Im",
        "Lowering path of IR opcode RIGHT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RIGHT:Imc",
        "Lowering path of IR opcode RIGHT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RIGHT:ImcRemap",
        "Lowering path of IR opcode RIGHT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LDROP:Im",
        "Lowering path of IR opcode LDROP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LDROP:Imc",
        "Lowering path of IR opcode LDROP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:LDROP:ImcRemap",
        "Lowering path of IR opcode LDROP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RDROP:Im",
        "Lowering path of IR opcode RDROP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RDROP:Imc",
        "Lowering path of IR opcode RDROP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RDROP:ImcRemap",
        "Lowering path of IR opcode RDROP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SIZE:Im",
        "Lowering path of IR opcode SIZE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SIZE:Imc",
        "Lowering path of IR opcode SIZE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:SIZE:ImcRemap",
        "Lowering path of IR opcode SIZE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET:Im",
        "Lowering path of IR opcode GET under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET:Imc",
        "Lowering path of IR opcode GET under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET:ImcRemap",
        "Lowering path of IR opcode GET under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET0:Im",
        "Lowering path of IR opcode GET0 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET0:Imc",
        "Lowering path of IR opcode GET0 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET0:ImcRemap",
        "Lowering path of IR opcode GET0 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET1:Im",
        "Lowering path of IR opcode GET1 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET1:Imc",
        "Lowering path of IR opcode GET1 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET1:ImcRemap",
        "Lowering path of IR opcode GET1 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET2:Im",
        "Lowering path of IR opcode GET2 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET2:Imc",
        "Lowering path of IR opcode GET2 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET2:ImcRemap",
        "Lowering path of IR opcode GET2 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET3:Im",
        "Lowering path of IR opcode GET3 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET3:Imc",
        "Lowering path of IR opcode GET3 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:GET3:ImcRemap",
        "Lowering path of IR opcode GET3 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PUT:Im",
        "Lowering path of IR opcode PUT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PUT:Imc",
        "Lowering path of IR opcode PUT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:PUT:ImcRemap",
        "Lowering path of IR opcode PUT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:XOP:Im",
        "Lowering path of IR opcode XOP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:XOP:Imc",
        "Lowering path of IR opcode XOP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:XOP:ImcRemap",
        "Lowering path of IR opcode XOP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLIST:Im",
        "Lowering path of IR opcode IRLIST under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLIST:Imc",
        "Lowering path of IR opcode IRLIST under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLIST:ImcRemap",
        "Lowering path of IR opcode IRLIST under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLISTR:Im",
        "Lowering path of IR opcode IRLISTR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLISTR:Imc",
        "Lowering path of IR opcode IRLISTR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRLISTR:ImcRemap",
        "Lowering path of IR opcode IRLISTR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCK:Im",
        "Lowering path of IR opcode IRBLOCK under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCK:Imc",
        "Lowering path of IR opcode IRBLOCK under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCK:ImcRemap",
        "Lowering path of IR opcode IRBLOCK under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCKR:Im",
        "Lowering path of IR opcode IRBLOCKR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCKR:Imc",
        "Lowering path of IR opcode IRBLOCKR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBLOCKR:ImcRemap",
        "Lowering path of IR opcode IRBLOCKR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIF:Im",
        "Lowering path of IR opcode IRIF under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIF:Imc",
        "Lowering path of IR opcode IRIF under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIF:ImcRemap",
        "Lowering path of IR opcode IRIF under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIFR:Im",
        "Lowering path of IR opcode IRIFR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIFR:Imc",
        "Lowering path of IR opcode IRIFR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRIFR:ImcRemap",
        "Lowering path of IR opcode IRIFR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRWHILE:Im",
        "Lowering path of IR opcode IRWHILE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRWHILE:Imc",
        "Lowering path of IR opcode IRWHILE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRWHILE:ImcRemap",
        "Lowering path of IR opcode IRWHILE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBREAK:Im",
        "Lowering path of IR opcode IRBREAK under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBREAK:Imc",
        "Lowering path of IR opcode IRBREAK under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRBREAK:ImcRemap",
        "Lowering path of IR opcode IRBREAK under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRCONTINUE:Im",
        "Lowering path of IR opcode IRCONTINUE under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRCONTINUE:Imc",
        "Lowering path of IR opcode IRCONTINUE under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:IRCONTINUE:ImcRemap",
        "Lowering path of IR opcode IRCONTINUE under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:REQ:Im",
        "Lowering path of IR opcode REQ under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:REQ:Imc",
        "Lowering path of IR opcode REQ under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:REQ:ImcRemap",
        "Lowering path of IR opcode REQ under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AST:Im",
        "Lowering path of IR opcode AST under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AST:Imc",
        "Lowering path of IR opcode AST under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:AST:ImcRemap",
        "Lowering path of IR opcode AST under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ERR:Im",
        "Lowering path of IR opcode ERR under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ERR:Imc",
        "Lowering path of IR opcode ERR under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ERR:ImcRemap",
        "Lowering path of IR opcode ERR under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABT:Im",
        "Lowering path of IR opcode ABT under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABT:Imc",
        "Lowering path of IR opcode ABT under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ABT:ImcRemap",
        "Lowering path of IR opcode ABT under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RET:Im",
        "Lowering path of IR opcode RET under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RET:Imc",
        "Lowering path of IR opcode RET under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:RET:ImcRemap",
        "Lowering path of IR opcode RET under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:END:Im",
        "Lowering path of IR opcode END under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:END:Imc",
        "Lowering path of IR opcode END under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:END:ImcRemap",
        "Lowering path of IR opcode END under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOP:Im",
        "Lowering path of IR opcode NOP under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOP:Imc",
        "Lowering path of IR opcode NOP under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:NOP:ImcRemap",
        "Lowering path of IR opcode NOP under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ALLOC:Im",
        "Lowering path of IR opcode ALLOC under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ALLOC:Imc",
        "Lowering path of IR opcode ALLOC under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ALLOC:ImcRemap",
        "Lowering path of IR opcode ALLOC under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:POP:Im",
        "Lowering path of IR opcode POP under Im",
        "UNREACHABLE (see reason)",
    ),
    (
        "op:POP:Imc",
        "Lowering path of IR opcode POP under Imc",
        "UNREACHABLE (see reason)",
    ),
    (
        "op:POP:ImcRemap",
        "Lowering path of IR opcode POP under ImcRemap",
        "UNREACHABLE (see reason)",
    ),
    (
        "op:ROLL0:Im",
        "Lowering path of IR opcode ROLL0 under Im",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ROLL0:Imc",
        "Lowering path of IR opcode ROLL0 under Imc",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "op:ROLL0:ImcRemap",
        "Lowering path of IR opcode ROLL0 under ImcRemap",
        "B side (same kernel body as fitsh_rv64_obs): IR-walk/LowerDbg confirms this op's lowering; three-way assert3 output/Trap aligned",
    ),
    (
        "g:add-ovf-90",
        "guard/fault class add-ovf-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:sub-ovf-90",
        "guard/fault class sub-ovf-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:mul-ovf-90",
        "guard/fault class mul-ovf-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:div-zero-90",
        "guard/fault class div-zero-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:mod-zero-90",
        "guard/fault class mod-zero-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:divup-zero-90",
        "guard/fault class divup-zero-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:divexact-zero-90",
        "guard/fault class divexact-zero-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:divexact-inexact-90",
        "guard/fault class divexact-inexact-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:pow-ovf-90",
        "guard/fault class pow-ovf-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:clamp-lohi-90",
        "guard/fault class clamp-lohi-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:cast-u8-71",
        "guard/fault class cast-u8-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:cast-u16-71",
        "guard/fault class cast-u16-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:cast-u32-71",
        "guard/fault class cast-u32-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:byte-oob-d2",
        "guard/fault class byte-oob-d2 (consensus fault code d2)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:slice-cut-oob-d2",
        "guard/fault class slice-cut-oob-d2 (consensus fault code d2)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:slice-drop-oob-d2",
        "guard/fault class slice-drop-oob-d2 (consensus fault code d2)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:arena-churn-d4",
        "guard/fault class arena-churn-d4 (consensus fault code d4)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:bytes-nil-91",
        "guard/fault class bytes-nil-91 (consensus fault code 91)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:int-nil-arith-71",
        "guard/fault class int-nil-arith-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-cmp-eq-90",
        "guard/fault class nil-cmp-eq-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-cmp-ord-90",
        "guard/fault class nil-cmp-ord-90 (consensus fault code 90)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-xop-old-71",
        "guard/fault class nil-xop-old-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-cbytes-71",
        "guard/fault class nil-cbytes-71 (consensus fault code 71)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-param-72",
        "guard/fault class nil-param-72 (consensus fault code 72)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:nil-reqvalue-76",
        "guard/fault class nil-reqvalue-76 (consensus fault code 76)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:require-user-150",
        "guard/fault class require-user-150 (consensus fault code 150)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:throw-user-151",
        "guard/fault class throw-user-151 (consensus fault code 151)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:assert-abort-d3",
        "guard/fault class assert-abort-d3 (consensus fault code d3)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:shift-mask-d1",
        "guard/fault class shift-mask-d1 (consensus fault code d1)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:bool-uint-d5",
        "guard/fault class bool-uint-d5 (consensus fault code d5)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:narrow-width-d5",
        "guard/fault class narrow-width-d5 (consensus fault code d5)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:and-chain-pure",
        "guard/fault class and-chain-pure (consensus fault code pure)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:mul-merge-reloc",
        "guard/fault class mul-merge-reloc (consensus fault code reloc)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:list-oob-85",
        "guard/fault class list-oob-85 (consensus fault code 85)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:list-idx-72",
        "guard/fault class list-idx-72 (consensus fault code 72)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:list-cap-40",
        "guard/fault class list-cap-40 (consensus fault code 40)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:pair-oob-85",
        "guard/fault class pair-oob-85 (consensus fault code 85)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "g:pair-idx-72",
        "guard/fault class pair-idx-72 (consensus fault code 72)",
        "Directed probe triggers this trap; hit when Trap codes match across the three (A/B chain paths + C ELF/native)",
    ),
    (
        "t:branch4:Im",
        "Im form of branch4",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:branch4:Imc",
        "Imc form of branch4",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:branch4:ImcRemap",
        "ImcRemap form of branch4",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:jal:Im",
        "Im form of jal",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:jal:Imc",
        "Imc form of jal",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:jal:ImcRemap",
        "ImcRemap form of jal",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:trampoline:Im",
        "Im form of trampoline",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:trampoline:Imc",
        "Imc form of trampoline",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:trampoline:ImcRemap",
        "ImcRemap form of trampoline",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:li:Im",
        "Im form of li",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:li:Imc",
        "Imc form of li",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:li:ImcRemap",
        "ImcRemap form of li",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:poolld:Im",
        "Im form of poolld",
        "UNREACHABLE (see reason)",
    ),
    (
        "t:poolld:Imc",
        "Imc form of poolld",
        "UNREACHABLE (see reason)",
    ),
    (
        "t:poolld:ImcRemap",
        "ImcRemap form of poolld",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:pooloff:Im",
        "Im form of pooloff",
        "UNREACHABLE (see reason)",
    ),
    (
        "t:pooloff:Imc",
        "Imc form of pooloff",
        "UNREACHABLE (see reason)",
    ),
    (
        "t:pooloff:ImcRemap",
        "ImcRemap form of pooloff",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:pcrhi:Im",
        "Im form of pcrhi",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:pcrhi:Imc",
        "Imc form of pcrhi",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:pcrhi:ImcRemap",
        "ImcRemap form of pcrhi",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cbranch2:Imc",
        "Imc form of cbranch2",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cbranch2:ImcRemap",
        "ImcRemap form of cbranch2",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cjump2:Imc",
        "Imc form of cjump2",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cjump2:ImcRemap",
        "ImcRemap form of cjump2",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cldsd:Imc",
        "Imc form of cldsd",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "t:cldsd:ImcRemap",
        "ImcRemap form of cldsd",
        "B/C-side LowerDbg/listing decode shows this relaxation/materialization form (compiler-side check; runtime alignment corroborated by assert3)",
    ),
    (
        "s:bank-int:ImcRemap",
        "emit site bank-int:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:bank-bytes:ImcRemap",
        "emit site bank-bytes:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:frame-slot:Im",
        "emit site frame-slot:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:frame-slot:Imc",
        "emit site frame-slot:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:frame-slot:ImcRemap",
        "emit site frame-slot:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:pool-active:Im",
        "emit site pool-active:Im",
        "UNREACHABLE (see reason)",
    ),
    (
        "s:pool-active:Imc",
        "emit site pool-active:Imc",
        "UNREACHABLE (see reason)",
    ),
    (
        "s:pool-active:ImcRemap",
        "emit site pool-active:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:ref-mv:ImcRemap",
        "emit site ref-mv:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-u64:Im",
        "emit site join-u64:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-u64:Imc",
        "emit site join-u64:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-u64:ImcRemap",
        "emit site join-u64:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-bytes:Im",
        "emit site join-bytes:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-bytes:Imc",
        "emit site join-bytes:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:join-bytes:ImcRemap",
        "emit site join-bytes:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-int:Im",
        "emit site choose-eager-int:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-int:Imc",
        "emit site choose-eager-int:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-int:ImcRemap",
        "emit site choose-eager-int:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-bytes:Im",
        "emit site choose-eager-bytes:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-bytes:Imc",
        "emit site choose-eager-bytes:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:choose-eager-bytes:ImcRemap",
        "emit site choose-eager-bytes:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:xop-bank:ImcRemap",
        "emit site xop-bank:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:xop-frame:Im",
        "emit site xop-frame:Im",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:xop-frame:Imc",
        "emit site xop-frame:Imc",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:xop-frame:ImcRemap",
        "emit site xop-frame:ImcRemap",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-eqneq",
        "emit site nil-arm-eqneq",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-ord",
        "emit site nil-arm-ord",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-arith",
        "emit site nil-arm-arith",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-bytes",
        "emit site nil-arm-bytes",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-cbytes",
        "emit site nil-arm-cbytes",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-xopold",
        "emit site nil-arm-xopold",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-param72",
        "emit site nil-arm-param72",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:nil-arm-req76",
        "emit site nil-arm-req76",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-90",
        "emit site thunk-90",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-71",
        "emit site thunk-71",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-91",
        "emit site thunk-91",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-72",
        "emit site thunk-72",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-76",
        "emit site thunk-76",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:thunk-user",
        "emit site thunk-user",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:output-copy-wide",
        "emit site output-copy-wide",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:needs-zero",
        "emit site needs-zero",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:mul-merge-applied",
        "emit site mul-merge-applied",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:list-frame-block",
        "emit site list-frame-block",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:list-rodata",
        "emit site list-rodata",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:len-shadow",
        "emit site len-shadow",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:byte-fuse-wide",
        "emit site byte-fuse-wide",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "s:pair-fuse-sd",
        "emit site pair-fuse-sd",
        "LowerDbg / IR-presence / listing decode confirms this emit site exists (compiler-side check)",
    ),
    (
        "fe:truncated-var",
        "fitsh frontend rejection class truncated-var",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:var-name-integer",
        "fitsh frontend rejection class var-name-integer",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:unclosed-brace",
        "fitsh frontend rejection class unclosed-brace",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:as-missing-type",
        "fitsh frontend rejection class as-missing-type",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:require-no-cond",
        "fitsh frontend rejection class require-no-cond",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:prefix-operator",
        "fitsh frontend rejection class prefix-operator",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:bind-no-name",
        "fitsh frontend rejection class bind-no-name",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:break-outside-loop",
        "fitsh frontend rejection class break-outside-loop",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:continue-outside-loop",
        "fitsh frontend rejection class continue-outside-loop",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:literal-overflows-u8",
        "fitsh frontend rejection class literal-overflows-u8",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:literal-overflows-u64",
        "fitsh frontend rejection class literal-overflows-u64",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:bytecode-unknown-op",
        "fitsh frontend rejection class bytecode-unknown-op",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:cast-to-src-form",
        "fitsh frontend rejection class cast-to-src-form",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:unknown-function",
        "fitsh frontend rejection class unknown-function",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:if-expr-missing-else",
        "fitsh frontend rejection class if-expr-missing-else",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:macro-unknown-invocation",
        "fitsh frontend rejection class macro-unknown-invocation",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "fe:macro-unterminated-invocation",
        "fitsh frontend rejection class macro-unterminated-invocation",
        "Negative: fitshc::compile rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:depth-9",
        "rv64 lowering rejection class depth-9",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:log-op",
        "rv64 lowering rejection class log-op",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:nil-value",
        "rv64 lowering rejection class nil-value",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:list-literal-return",
        "rv64 lowering rejection class list-literal-return",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:list-itemget-bytes-receiver",
        "rv64 lowering rejection class list-itemget-bytes-receiver",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:bytecode-splice",
        "rv64 lowering rejection class bytecode-splice",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:choose-mixed-arm",
        "rv64 lowering rejection class choose-mixed-arm",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:cast-int-as-address",
        "rv64 lowering rejection class cast-int-as-address",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rx:address-ordered-cmp",
        "rv64 lowering rejection class address-ordered-cmp",
        "Negative: compile_rv64im_body_kernel rejects this body with matching error (rejection is the hit; no runtime side)",
    ),
    (
        "rt:budget-exhaustion",
        "runtime budget/mirror class budget-exhaustion",
        "Runtime-triggered: hit when three-way Trap codes match",
    ),
    (
        "rx:mirror-overflow",
        "runtime budget/mirror class mirror-overflow",
        "Runtime-triggered: hit when three-way Trap codes match",
    ),
];

pub fn coverage_tags() -> Vec<&'static str> {
    COVERAGE_ITEMS.iter().map(|(tag, _, _)| *tag).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denominator_len_is_garded() {
        assert_eq!(
            COVERAGE_ITEMS.len(),
            77 * 3 + 38 + 27 + SITE_ITEMS.len() + 17 + 9 + 2,
            "denominator drift: resync with fullnode vm/tests/rv64_c3_coverage.rs",
        );
        assert_eq!(COVERAGE_ITEMS.len(), DENOMINATOR_LEN);
        let mut uniq: Vec<&str> = coverage_tags();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), COVERAGE_ITEMS.len(), "duplicate tag in table");
        for (tag, _) in UNREACHABLE {
            assert!(
                coverage_tags().contains(tag),
                "unreachable tag {tag} not in denominator",
            );
        }
    }
}
