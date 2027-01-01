//! Pin the rejection boundary below the frontend. Use raw IR so that
//! ill-typed operands, invalid marks and conflicting local slots reach
//! the planner and emitter without being rejected by the parser first.
use super::super::*;
use crate::ir::{
    IRNodeBytecodes, IRNodeParam1, IRNodeParam2, push_bytes, push_inst as leaf, push_local_get,
    push_num as n, push_single as one, push_single_p1 as mark, push_stack, push_stack_p1,
};
use Bytecode::*;
type Node = Box<FitIR>;
fn b() -> Node {
    wire(1)
}
fn wire(len: usize) -> Node {
    push_bytes(&vec![1; len]).unwrap()
}
fn boolean() -> Node {
    leaf(PTRUE)
}
fn wide() -> Node {
    one(CU128, n(1))
}
fn addr() -> Node {
    mark(CTO, crate::value::ValueTy::Address as u8, wire(21))
}
fn get(s: u8) -> Node {
    push_local_get(s, String::new())
}
fn put(s: u8, v: Node) -> Node {
    mark(PUT, s, v)
}
fn two(inst: Bytecode, subx: Node, suby: Node) -> Node {
    crate::ir::boxed(IRNodeDouble { inst, subx, suby })
}
fn three(inst: Bytecode, subx: Node, suby: Node, subz: Node) -> Node {
    crate::ir::boxed(IRNodeTriple {
        inst,
        subx,
        suby,
        subz,
    })
}
fn pack(op: Bytecode, mut subs: Vec<Node>) -> Node {
    subs.push(n(subs.len() as u128));
    subs.push(leaf(op));
    crate::ir::boxed(IRNodeArray {
        inst: IRLISTR,
        subs,
    })
}
fn list() -> Node {
    leaf(NEWLIST)
}
fn map() -> Node {
    leaf(NEWMAP)
}
fn frame() -> Node {
    crate::ir::boxed(IRNodeParam1 {
        inst: ALLOC,
        para: 3,
        text: String::new(),
    })
}
fn check(mut nodes: Vec<Node>) -> Ret<FramePlan> {
    nodes.insert(0, frame());
    plan(&nodes, false, 4, true, &crate::test_address_policy())
}
fn list_op(op: Node) -> Ret<FramePlan> {
    check(vec![put(0, list()), op])
}
fn map_op(op: Node) -> Ret<FramePlan> {
    check(vec![put(0, map()), op])
}
fn emitter(slot: &[SlotTy], width: Option<u32>) -> Lower<'_> {
    let nilp = NilPlan {
        tracked: vec![false; slot.len()],
        occ: HashMap::new(),
        tag_bytes: false,
    };
    Lower::new_mode_arena_nil(
        slot,
        &[false; 256],
        Rv64Mode::Im,
        ARENA_SIZE,
        &nilp,
        &ListPlanData::default(),
        &vec![width; slot.len()],
        &[],
        false,
        false,
        0,
        None,
        false,
        (false, true, true, false, false, false, false, false),
    )
}
fn bare() -> Lower<'static> {
    emitter(&[], None)
}
fn expr(v: Node) -> Ret<()> {
    bare().eval(&*v, &crate::test_address_policy())
}
fn keep(slot: SlotTy, v: Node) -> Ret<()> {
    emitter(&[slot], Some(8)).stmt_one_inner(&*v, true, &crate::test_address_policy())
}
fn instr(inst: Bytecode, para: u8) -> Node {
    crate::ir::boxed(IRNodeParam1 {
        inst,
        para,
        text: String::new(),
    })
}
fn seq(subs: Vec<Node>) -> Node {
    crate::ir::boxed(IRNodeArray { inst: IRLIST, subs })
}
fn expr_seq(subs: Vec<Node>) -> Node {
    crate::ir::boxed(IRNodeArray {
        inst: IRLISTR,
        subs,
    })
}
fn raw(codes: Vec<u8>) -> Node {
    crate::ir::boxed(IRNodeBytecodes { codes })
}
fn pop() -> Node {
    crate::ir::push_inst(POP)
}
fn item_add(idx: Node, v: Node) -> Node {
    seq(vec![
        v,
        get(0),
        idx,
        raw(crate::lang::compound::item_compound_raw(ADD)
            .unwrap()
            .to_vec()),
        pop(),
    ])
}
fn local_add() -> Node {
    seq(vec![
        n(1),
        raw(crate::lang::compound::local_compound_raw(ADD, 64)
            .unwrap()
            .to_vec()),
    ])
}
fn field_add(idx: Node, v: Node) -> Node {
    seq(vec![
        v,
        get(0),
        idx,
        push_stack_p1(DUPN, 2),
        push_stack(ITEMGET),
        push_stack_p1(ROLL, 3),
        push_stack(ADD),
        push_stack(ITEMSET),
        pop(),
    ])
}
fn field_put(idx: Node, v: Node) -> Node {
    seq(vec![get(0), idx, v, push_stack(ITEMSET), pop()])
}
fn patch(idx: Node, v: Node, s: u8) -> Node {
    seq(vec![
        get(0),
        idx,
        v,
        push_stack(BUFSET),
        push_stack_p1(PUT, s),
    ])
}
fn patch_add(idx: Node, v: Node, s: u8) -> Node {
    seq(vec![
        v,
        get(0),
        idx,
        push_stack_p1(DUPN, 2),
        instr(PU8, 16),
        push_stack(CUT),
        push_stack_p1(ROLL, 3),
        push_stack(ADD),
        push_stack(BUFSET),
        push_stack_p1(PUT, s),
    ])
}
fn row_patch(idx: Node, off: u128, v: Node) -> Node {
    seq(vec![
        get(0),
        idx,
        push_stack_p1(DUPN, 2),
        push_stack(ITEMGET),
        n(off),
        v,
        push_stack(BUFSET),
        push_stack(ITEMSET),
        pop(),
    ])
}
fn row_add(idx: Node, off: u128, v: Node) -> Node {
    seq(vec![
        v,
        get(0),
        idx,
        push_stack_p1(DUPN, 2),
        push_stack(ITEMGET),
        n(off),
        push_stack_p1(DUPN, 2),
        push_stack(BYTE),
        push_stack_p1(ROLL, 5),
        push_stack(ADD),
        push_stack(BUFSET),
        push_stack(ITEMSET),
        pop(),
    ])
}
fn row_op(op: Node) -> Ret<FramePlan> {
    check(vec![put(0, pack(PACKLIST, vec![b()])), op])
}
fn byte_op(op: Node) -> Ret<FramePlan> {
    check(vec![put(0, b()), op])
}
fn rows(kind: ListKind) -> Lower<'static> {
    let mut lw = emitter(&[SlotTy::List], Some(8));
    lw.lists.kind = vec![kind];
    lw.lists.ew = vec![8];
    lw
}
fn wires() -> Lower<'static> {
    rows(ListKind::FrameBytes { n: 1, nb: 1 })
}
fn arena() -> Lower<'static> {
    rows(ListKind::Arena { init_n: 0 })
}
fn maybe_nil(lw: &mut Lower<'_>, v: &FitIR) {
    lw.nil_occ.insert(
        node_addr(v),
        NilOcc {
            val: true,
            xop_old: false,
        },
    );
}
fn pair(rm: Node, ins: Node) -> Ret<()> {
    let mut lw = arena();
    lw.pair_root.insert(
        node_addr(&*rm),
        PairRec {
            slot: 0,
            const_idx: None,
        },
    );
    lw.emit_pair(&*rm, &*ins, &crate::test_address_policy())
}
fn conditional(v: Node) -> Node {
    three(IRIF, n(1), v, IRNodeArray::new_block().boxed())
}
fn xlg(op: LxLg, x: Node) -> Ret<()> {
    emitter(&[SlotTy::Int], Some(8)).eval(
        &*mark(XLG, crate::rt::encode_local_logic_mark(op, 0).unwrap(), x),
        &crate::test_address_policy(),
    )
}
fn bin128(op: Bytecode, x: Node, y: Node) -> Ret<()> {
    bare().emit_bin128(
        op,
        &IRNodeDouble {
            inst: op,
            subx: x,
            suby: y,
        },
        &crate::test_address_policy(),
    )
}
fn nil_pack(kind: ListKind) -> Ret<()> {
    let mut lw = rows(kind);
    lw.list_data_off = vec![0];
    let v = leaf(PNIL);
    maybe_nil(&mut lw, &*v);
    lw.emit_list_create(0, &*pack(PACKLIST, vec![v]), &crate::test_address_policy())
}
fn budget(heap: i32) -> Ret<()> {
    let mut lw = bare();
    lw.frame_bytes = 2048;
    lw.heap_bytes = heap as _;
    lw.emit_prologue_body_epilogue(&[], &crate::test_address_policy())
}
fn tri(inst: Bytecode, subx: Node, suby: Node, subz: Node) -> IRNodeTriple {
    IRNodeTriple {
        inst,
        subx,
        suby,
        subz,
    }
}
fn row_read(k: u128) -> Ret<()> {
    let mut lw = wires();
    lw.list_data_off = vec![0];
    lw.emit_framebytes_itemget(&*n(k), 0, &crate::test_address_policy())
}
fn plan_plain(nodes: Vec<Node>) -> Ret<FramePlan> {
    plan(&nodes, false, 4, false, &crate::test_address_policy())
}
fn sorted_map(x: Node) -> Node {
    pack(PACKMAP, vec![n(1), x])
}
fn pair_nil() -> Ret<()> {
    let mut lw = rows(ListKind::Growable { init_n: 1 });
    let value = leaf(PNIL);
    maybe_nil(&mut lw, &*value);
    let rm = two(REMOVE, get(0), n(0));
    let ins = three(INSERT, get(0), n(0), value);
    lw.pair_root.insert(
        node_addr(&*rm),
        PairRec {
            slot: 0,
            const_idx: Some(0),
        },
    );
    lw.emit_pair(&*rm, &*ins, &crate::test_address_policy())
}

#[track_caller]
fn reject<T>(result: Ret<T>, expected: &str) {
    let error = result.err().expect("expected IR lowering to reject input");
    assert_eq!(error.to_string(), expected);
}

#[test]
fn reject_ir_receiver_guards() {
    reject(
        list_receiver_slot(&*n(1), &[], APPEND, &crate::test_address_policy()),
        "rv64 lower: opcode APPEND is outside the translatable kernel subset",
    );
    reject(
        map_receiver_slot(&*n(1), &[], INSERT, &crate::test_address_policy()),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the receiver must be a map variable)",
    );
    reject(
        bytes_receiver_slot(
            &*get(0),
            &[SlotTy::Input],
            BUFSET,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the receiver is the read-only input parameter — copy it into a local first, e.g. `var t = data`, then BUFSET into that)",
    );
    reject(
        bytes_receiver_slot(&*n(1), &[], BUFSET, &crate::test_address_policy()),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the receiver must be a bytes variable)",
    );
    reject(
        local_x_slot_index(&*get(0), "GETX", &crate::test_address_policy()),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (a dynamic local index — the kernel frame is statically addressed)",
    );
    reject(
        local_x_slot_index(&*b(), "GETX", &crate::test_address_policy()),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (the local index must be a u16 literal)",
    );
    reject(
        local_x_slot_index(&*n(65536), "GETX", &crate::test_address_policy()),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (local index 65536 exceeds u16 — the interpreter faults CastParamFail(72))",
    );
    reject(
        local_x_slot_index(&*n(256), "GETX", &crate::test_address_policy()),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (local index 256 exceeds the kernel's 256-slot frame)",
    );
}

#[test]
fn reject_ir_local_frames() {
    reject(
        check(vec![one(GETX, n(3))]),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (local index 3 is outside the declared local frame — the interpreter faults OutOfStack(42))",
    );
    reject(
        check(vec![two(PUTX, n(3), n(1))]),
        "rv64 lower: opcode PUTX is outside the translatable kernel subset (local index 3 is outside the declared local frame — the interpreter faults OutOfStack(42))",
    );
    reject(
        check(vec![mark(XLG, 3, n(1))]),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (local index 3 is outside the declared local frame — the interpreter faults OutOfStack(42))",
    );
    reject(
        list_op(one(GETX, n(0))),
        "rv64 lower: opcode GETX is outside the translatable kernel subset (a list value cannot be used as a value)",
    );
    reject(
        list_op(two(PUTX, n(0), n(1))),
        "rv64 lower: opcode PUTX is outside the translatable kernel subset (slot 0 holds a list; only list-producing expressions may bind it)",
    );
    reject(
        list_op(two(PUTX, n(1), get(0))),
        "rv64 lower: opcode PUTX is outside the translatable kernel subset (aliasing a list value into slot 1; list values cannot be copied)",
    );
    reject(
        list_op(mark(XLG, 0, n(1))),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (slot 0 is a list; XLG needs an int local)",
    );
    reject(
        list_op(mark(XOP, 0, b())),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (the compound-assignment value must be a u64 value)",
    );
    reject(
        check(vec![put(0, b()), two(PUTX, n(0), n(1))]),
        "rv64 lower: local slot 0 used with conflicting types bytes vs int",
    );
    reject(
        check(vec![put(0, b()), mark(XOP, 0, n(1))]),
        "rv64 lower: local slot 0 mixes bytes with int (slot type bytes)",
    );
    reject(
        check(vec![put(0, n(0)), put(0, b())]),
        "rv64 lower: local slot 0 used with conflicting types int vs bytes",
    );
    reject(
        check(vec![put(0, n(0)), put(0, list())]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (slot 0 is already Int; a list value cannot be stored into it)",
    );
    reject(
        check(vec![put(0, n(0)), put(0, map())]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (slot 0 is already int; a map value cannot be stored into it)",
    );
    reject(
        check(vec![put(0, n(1)), put(0, wide())]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (a local slot mixes u128 and narrower values; the kernel subset needs one static width per slot — pin the narrower flows with `as u128` or keep the u128 flow in its own slot)",
    );
}

#[test]
fn reject_ir_lists() {
    reject(
        list_op(put(0, b())),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (slot 0 holds a list; only list-producing expressions may bind it)",
    );
    reject(
        list_op(two(APPEND, get(0), b())),
        "rv64 lower: opcode APPEND is outside the translatable kernel subset (the appended value must be a u64 value)",
    );
    reject(
        list_op(two(ITEMGET, get(0), b())),
        "rv64 lower: opcode ITEMGET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        list_op(three(ITEMSET, get(0), b(), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        list_op(three(ITEMSET, get(0), n(0), b())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored value must be a u64 value; the interpreter would store it and only a later read of the element faults)",
    );
    reject(
        list_op(three(INSERT, get(0), b(), n(0))),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the insert index must be a u64 value)",
    );
    reject(
        list_op(three(INSERT, get(0), n(0), b())),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the inserted value must be a u64 value)",
    );
    reject(
        list_op(two(REMOVE, get(0), b())),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (the remove index must be a u64 value)",
    );
    reject(
        list_op(two(APPEND, get(0), list())),
        "rv64 lower: opcode APPEND is outside the translatable kernel subset (the appended value is a list expression with effects; bind it to a variable first)",
    );
    reject(
        list_op(three(INSERT, get(0), n(0), list())),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the inserted value is a list expression with effects; bind it to a variable first)",
    );
    reject(
        list_op(three(ITEMSET, get(0), n(0), list())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored value is a list expression with effects; bind it to a variable first)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (zero-element pack; write `[]` for an empty list)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![list()]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 is a list value with effects; bind it to a variable and pack the variable)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![b(), wire(2)]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 1 is 2B wide but the container's first element fixed 1B — the same-width family keeps every element at one wire width)",
    );
    reject(
        check(vec![put(0, b()), put(1, pack(PACKLIST, vec![get(0)]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 is a bytes value without a static byte length — the struct container keeps every element at one compile-time wire width; bind computed-length values through a scalar container)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![wire(250); 6]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (6 × 250B struct elements exceed the 1024B list block budget)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![wide(); 70]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (70 × 16B elements exceed the 1024B list block budget)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![n(0), n(256)]))]),
        "rv64 lower: list element store is outside the translatable kernel subset (the slot's element width is fixed at 8 bits; a 16-bit store would mix element widths — the interpreter keeps per-element widths, the kernel block does not); hint: the heterogeneous-width struct is the N1 boundary — declare it as a value-form struct and cross into the kernel through its `as bytes` freeze",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![boolean()]))]),
        "rv64 lower: list element store is outside the translatable kernel subset (the element value has no static uint width — the slot's fixed element stride cannot represent a bool or bool-ish value)",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![b()])), one(CLEAR, get(0))]),
        "rv64 lower: opcode CLEAR is outside the translatable kernel subset (a struct container's length is fixed by its creation — clear() has no in-frame form)",
    );
    reject(
        check(vec![
            put(0, map()),
            put(1, one(KEYS, get(0))),
            one(CLEAR, get(1)),
        ]),
        "rv64 lower: opcode CLEAR is outside the translatable kernel subset (a map snapshot list cannot be cleared)",
    );
    reject(
        check(vec![
            put(0, pack(PACKLIST, vec![b()])),
            three(ITEMSET, get(0), n(0), wire(2)),
        ]),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (a 2B wire cannot store into a 1B struct container row — the same-width family keeps every element at one wire width)",
    );
    reject(
        check(vec![
            put(0, pack(PACKLIST, vec![b()])),
            put(1, b()),
            three(ITEMSET, get(0), n(0), get(1)),
        ]),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored wire has no static byte length — the struct container keeps every element at one compile-time width)",
    );
    reject(
        check(vec![put(0, b()), three(BUFSET, get(0), b(), n(0))]),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the write start must be a u64 value)",
    );
    reject(
        check(vec![put(0, b()), three(BUFSET, get(0), n(0), addr())]),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the written value must be bytes or a uint scalar — the interpreter extracts its canonical bytes; address values are not in the kernel subset)",
    );
}

#[test]
fn reject_ir_maps() {
    reject(
        map_op(two(APPEND, get(0), n(0))),
        "rv64 lower: opcode APPEND is outside the translatable kernel subset (append needs a list variable; use insert(m, k, v) on maps)",
    );
    reject(
        map_op(one(CLEAR, get(0))),
        "rv64 lower: opcode CLEAR is outside the translatable kernel subset (clearing a map is not in the subset; bind a fresh map)",
    );
    reject(
        map_op(three(INSERT, get(0), n(0), boolean())),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (a bool value cannot be stored in a map — the arena entry cell carries uint/bytes scalars only)",
    );
    reject(
        map_op(three(INSERT, get(0), n(0), addr())),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (an address value is not yet supported as a map value)",
    );
    reject(
        map_op(three(INSERT, get(0), n(0), get(0))),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the map value must be a scalar, got map)",
    );
    reject(
        map_op(three(INSERT, get(0), get(0), n(1))),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the map key must be a uint or bytes scalar, got map)",
    );
    reject(
        map_op(two(REMOVE, get(0), get(0))),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (the map key must be a uint or bytes scalar, got map)",
    );
    reject(
        map_op(two(HASKEY, get(0), get(0))),
        "rv64 lower: opcode HASKEY is outside the translatable kernel subset (the map key must be a uint or bytes scalar, got map)",
    );
    reject(
        map_op(three(ITEMSET, get(0), get(0), n(1))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the map key must be a uint or bytes scalar, got map)",
    );
    reject(
        check(vec![put(0, pack(PACKMAP, vec![n(1), b(), n(2), n(3)]))]),
        "rv64 lower: opcode PACKMAP is outside the translatable kernel subset (mixed value species/widths in one map — the arena entry cell fixes one scalar species per map)",
    );
    reject(
        check(vec![put(0, map()), put(1, get(0)), put(0, map())]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (re-binding map slot 0 while an alias of it is live; the kernel models each alias group with one static value species)",
    );
    reject(
        check(vec![put(0, map()), put(1, get(0)), put(0, get(1))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (re-binding map slot 0 while an alias of it is live)",
    );
    reject(
        check(vec![put(0, map()), put(1, b()), put(1, get(0))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (slot 1 is already bytes; a map value cannot be stored into it)",
    );
    reject(
        check(vec![
            put(0, map()),
            three(INSERT, get(0), n(1), b()),
            three(INSERT, get(0), n(2), n(3)),
        ]),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (a map slot holds mixed value species/widths; the arena entry cell fixes one scalar species per map)",
    );
}

#[test]
fn reject_ir_container_escapes() {
    reject(
        check(vec![two(EQ, list(), n(0))]),
        "rv64 lower: opcode EQ is outside the translatable kernel subset (a list value cannot be used by EQ)",
    );
    reject(
        check(vec![two(LT, list(), n(0))]),
        "rv64 lower: opcode LT is outside the translatable kernel subset (a list value cannot be used by LT)",
    );
    reject(
        check(vec![one(CBYTES, list())]),
        "rv64 lower: opcode CBYTES is outside the translatable kernel subset (a list value cannot be used by CBYTES)",
    );
    reject(
        check(vec![three(CHOOSE, n(1), list(), n(0))]),
        "rv64 lower: opcode CHOOSE is outside the translatable kernel subset (a list value cannot be used by CHOOSE)",
    );
    reject(
        list_op(three(CHOOSE, b(), get(0), get(0))),
        "rv64 lower: opcode CHOOSE is outside the translatable kernel subset (the condition must be a u64 value)",
    );
    reject(
        map_op(two(EQ, get(0), n(1))),
        "rv64 lower: opcode EQ is outside the translatable kernel subset (a map value cannot be used by EQ)",
    );
    reject(
        map_op(two(LT, get(0), n(1))),
        "rv64 lower: opcode LT is outside the translatable kernel subset (a map value cannot be used by LT)",
    );
    reject(
        map_op(one(CBYTES, get(0))),
        "rv64 lower: opcode CBYTES is outside the translatable kernel subset (a map value cannot be used by CBYTES)",
    );
    reject(
        map_op(three(CHOOSE, n(1), get(0), n(1))),
        "rv64 lower: opcode CHOOSE is outside the translatable kernel subset (a map value cannot be used by CHOOSE)",
    );
    reject(
        map_op(two(ADD, get(0), n(0))),
        "rv64 lower: opcode ADD is outside the translatable kernel subset (a map value cannot be used by ADD)",
    );
    reject(
        list_op(two(ADD, get(0), n(0))),
        "rv64 lower: opcode ADD is outside the translatable kernel subset (a list value cannot be used by ADD)",
    );
    reject(
        check(vec![map()]),
        "rv64 lower: opcode NEWMAP is outside the translatable kernel subset",
    );
}

#[test]
fn reject_ir_casts() {
    reject(
        node_res_ty(&*mark(CTO, 255, n(1)), &[], &crate::test_address_policy()),
        "rv64 lower: opcode CTO is outside the translatable kernel subset (target type id 255)",
    );
    for block in [
        IRNodeArray::new_block(),
        IRNodeArray::new_list(),
        IRNodeArray::new_block_expr(),
        IRNodeArray::new_list_expr(),
    ] {
        reject(
            node_res_ty(&FitIR::from(block), &[], &crate::test_address_policy()),
            "rv64 lower: block used as a value has no value child",
        );
    }
    reject(
        node_res_ty(&*leaf(POP), &[], &crate::test_address_policy()),
        "rv64 lower: opcode POP is outside the translatable kernel subset",
    );
    reject(
        expr(mark(CTO, 255, n(1))),
        "rv64 lower: opcode CTO is outside the translatable kernel subset (target type id 255)",
    );
    reject(
        expr(mark(CTO, crate::value::ValueTy::Address as u8, b())),
        "rv64 lower: `as address` literal is not a decodable 21-byte address",
    );
    reject(
        expr(mark(CTO, crate::value::ValueTy::Address as u8, n(1))),
        "rv64 lower: `as address` is outside the translatable kernel subset (an int operand can never be a 21-byte address — the interpreter faults CastFail 71)",
    );
    reject(
        expr(two(EQ, b(), n(0))),
        "rv64 lower: EQ is outside the translatable kernel subset (cannot compare bytes with int — the interpreter faults Arithmetic 90)",
    );
    reject(
        expr(three(CLAMP, n(0), wide(), wide())),
        "rv64 lower: CLAMP is outside the translatable kernel subset at u128 width (a u128 bound with a narrower value — pin the value with `as u128` so the result width is uniform)",
    );
    reject(
        expr(three(CUT, b(), n(65536), n(1))),
        "rv64 lower: CUT literal offset/length 65536 exceeds the u16 parameter space (the interpreter faults CastParamFail 72)",
    );
    reject(
        expr(three(CUT, b(), n(2), n(1))),
        "rv64 lower: CUT literal [2..2+1] is out of bounds for a 1-byte literal",
    );
    reject(
        expr(three(CHOOSE, n(1), n(1), wide())),
        "rv64 lower: choose arms must have the same result type (yes Int, no Int)",
    );
    reject(
        expr(two(ITEMGET, n(0), n(1))),
        "rv64 lower: opcode ITEMGET is outside the translatable kernel subset",
    );
    reject(
        expr(two(HREAD, b(), n(1))),
        "rv64 lower: opcode HREAD is outside the translatable kernel subset (the read start and length must be u64 values)",
    );
    reject(
        expr(two(HWRITE, b(), n(1))),
        "rv64 lower: opcode HWRITE is outside the translatable kernel subset (the write offset must be a u64 value)",
    );
    reject(
        expr(leaf(POP)),
        "rv64 lower: opcode POP is outside the translatable kernel subset",
    );
    reject(
        bare().eval_int(&*b(), &crate::test_address_policy()),
        "rv64 lower: expected an int value, got bytes",
    );
    reject(
        expr(mark(TIS, 255, n(1))),
        "rv64 lower: opcode TIS is outside the translatable kernel subset (unknown type id 255 — InstParamsErr(25))",
    );
    reject(
        expr(one(SQRT, b())),
        "rv64 lower: opcode SQRT is outside the translatable kernel subset (the operand must be a statically sized uint — the interpreter's strict extract_u128 faults CastParamFail(72) on anything else)",
    );
}

#[test]
fn reject_ir_workspace() {
    reject(
        bare().stage_triop_pairs(None, None, None),
        "rv64 lower: u256 triop staging needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u256_mul_wide((1, 2), (3, 4)),
        "rv64 lower: u256 mul_wide needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u256_ws_store_n(&[1, 2, 3, 4]),
        "rv64 lower: u256 workspace store needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u256_ws_load_n(),
        "rv64 lower: u256 workspace load needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u256_divmod_u128(false, &[1, 2, 3, 4], (5, 6)),
        "rv64 lower: u256 division needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u256_divmod_u129(false, &[1, 2, 3, 4], (5, 6), 7),
        "rv64 lower: u256 division needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().emit_u128_round_quot(FinRoundPolicy::HalfUp, (1, 2), (3, 4), (5, 6)),
        "rv64 lower: u256 rounding needs the u256 frame workspace (body_needs_u256)",
    );
    reject(
        bare().fin_arg_width(None, "mul"),
        "rv64 lower: fin kernel mul is outside the translatable kernel subset (operands need static uint widths, got None)",
    );
    reject(
        bare().fin_nil_guards(&[true]),
        "rv64 lower: expression nesting exceeds the 8-value register pool (kernel subset limit)",
    );
    reject(
        bare().emit_xop128_k(MOD, 0, 1, 1, 2),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (compound MOD on a u128 slot)",
    );
}

#[test]
fn reject_ir_container_emit() {
    reject(
        emitter(&[SlotTy::List], None).emit_get_slot(0, false),
        "rv64 lower: opcode GET is outside the translatable kernel subset (a list value cannot be used as a value)",
    );
    reject(
        emitter(&[SlotTy::Map(MapValKind::Unset)], None).emit_get_slot(0, false),
        "rv64 lower: opcode GET is outside the translatable kernel subset (a map value cannot be used as a value)",
    );
    reject(
        bare().framebytes_index(&*n(1 << 32), 3, &crate::test_address_policy()),
        "rv64 lower: ITEMGET constant index 4294967296 exceeds the u32 index space",
    );
    reject(
        bare().framebytes_index(&*n(3), 3, &crate::test_address_policy()),
        "rv64 lower: ITEMGET constant index 3 is out of bounds for a struct container of length 3",
    );
    reject(
        keep(SlotTy::List, two(APPEND, get(0), n(1))),
        "rv64 lower: opcode APPEND is outside the translatable kernel subset (the append result is a list value)",
    );
    reject(
        keep(SlotTy::List, one(CLEAR, get(0))),
        "rv64 lower: opcode CLEAR is outside the translatable kernel subset (the clear result is a list value)",
    );
    reject(
        keep(SlotTy::List, three(ITEMSET, get(0), n(0), n(1))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the item_set result is a container value)",
    );
    reject(
        keep(SlotTy::List, three(INSERT, get(0), n(0), n(1))),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the insert result is a list value)",
    );
    reject(
        keep(
            SlotTy::Map(MapValKind::Unset),
            three(INSERT, get(0), n(0), n(1)),
        ),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the insert result is a map value)",
    );
    reject(
        keep(SlotTy::List, two(REMOVE, get(0), n(0))),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (the remove result is a list value)",
    );
    reject(
        keep(SlotTy::Map(MapValKind::Unset), two(REMOVE, get(0), n(0))),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (the remove result is a map value)",
    );
    reject(
        keep(SlotTy::List, two(MERGE, get(0), get(0))),
        "rv64 lower: opcode MERGE is outside the translatable kernel subset (the merge result is a list value)",
    );
    reject(
        keep(SlotTy::Map(MapValKind::Unset), two(MERGE, get(0), get(0))),
        "rv64 lower: opcode MERGE is outside the translatable kernel subset (the merge result is a map value)",
    );
    reject(
        keep(SlotTy::None, leaf(IRBREAK)),
        "rv64 lower: break outside a loop",
    );
    reject(
        keep(SlotTy::None, leaf(IRCONTINUE)),
        "rv64 lower: continue outside a loop",
    );
}

#[test]
fn reject_ir_reference_fields() {
    reject(
        list_op(item_add(b(), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        list_op(item_add(n(0), b())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the compound-assignment value must be a u64 value)",
    );
    reject(
        list_op(field_add(b(), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        list_op(field_add(n(0), b())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the compound-assignment value must be a u64 value)",
    );
    reject(
        list_op(field_put(b(), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        list_op(field_put(n(0), b())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored value must be a u64 value; the interpreter would store it and only a later read of the element faults)",
    );
    reject(
        list_op(field_put(n(0), list())),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored value is a list expression with effects; bind it to a variable first)",
    );
    reject(
        check(vec![put(64, list()), local_add()]),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (slot 64 holds a list; compound assignment on a list is not supported)",
    );
    reject(
        check(vec![put(64, b()), local_add()]),
        "rv64 lower: local slot 64 mixes bytes with int (slot type bytes)",
    );
    reject(
        check(vec![
            put(0, pack(PACKLIST, vec![n(0)])),
            item_add(n(0), n(256)),
        ]),
        "rv64 lower: list element store is outside the translatable kernel subset (the compound result 16 bits exceeds the slot's fixed 8-bit element stride — the interpreter stores the widened element, the kernel block does not)",
    );
    reject(
        list_op(item_add(n(0), boolean())),
        "rv64 lower: list element store is outside the translatable kernel subset (the compound-assignment value has no static uint width — the slot's fixed element stride cannot represent a bool or bool-ish value)",
    );
    reject(
        keep(SlotTy::List, item_add(n(0), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the compound-assignment result is a list value)",
    );
    reject(
        keep(SlotTy::List, field_add(n(0), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the compound-assignment result is a list value)",
    );
    reject(
        keep(SlotTy::List, field_put(n(0), n(0))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the item_set result is a container value)",
    );
}

#[test]
fn reject_ir_value_fields() {
    reject(
        byte_op(patch(b(), n(0), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the write start must be a u64 value)",
    );
    reject(
        byte_op(patch(n(0), addr(), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the written value must be bytes or a uint scalar — the interpreter extracts its canonical bytes; address values are not in the kernel subset)",
    );
    reject(
        byte_op(patch(n(0), n(0), 1)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the field write's GET/PUT tails name different slots)",
    );
    reject(
        byte_op(patch_add(b(), n(0), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the write start must be a u64 value)",
    );
    reject(
        byte_op(patch_add(n(0), b(), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the compound field value must be a uint scalar — the D3 exact-width law keeps the arithmetic in the field's own width)",
    );
    reject(
        byte_op(patch_add(n(0), n(0), 1)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the field write's GET/PUT tails name different slots)",
    );
    reject(
        keep(SlotTy::Bytes, patch(n(0), n(0), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the patched buffer is a bytes value)",
    );
    reject(
        keep(SlotTy::Bytes, patch_add(n(0), n(0), 0)),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the patched buffer is a bytes value)",
    );
    reject(
        emitter(&[SlotTy::Bytes], None).stmt_one_inner(
            &*patch_add(n(0), n(0), 0),
            false,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the compound field read of a u128 field has no lowering yet — the plain `p.x = v` patch lowers)",
    );
}

#[test]
fn reject_ir_container_rows() {
    // The same offset fits the row. Only the compound read width is
    // unsupported. Use the canonical CUT + CU128 wire sequence.
    let mut update = row_add(n(0), 0, n(1));
    update
        .as_array_mut()
        .unwrap()
        .splice(7..8, [instr(PU8, 16), push_stack(CUT), push_stack(CU128)]);
    reject(
        check(vec![put(0, pack(PACKLIST, vec![wire(16)])), update]),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (compound read of a u128 field)",
    );
    reject(
        row_op(row_patch(b(), 0, n(1))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        row_op(row_patch(n(0), 1, n(1))),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the field offset 1 is outside the 1B element wire)",
    );
    reject(
        row_op(row_patch(n(0), 0, b())),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the written value must be a uint scalar — a bytes value's runtime length would resize the row, and the same-width family keeps every row at the container's compile-time 1B wire width)",
    );
    reject(
        row_op(row_patch(n(0), 0, n(256))),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (a 2B value at offset 0 would spill past the 1B element wire — the same-width family keeps every row inside its wire)",
    );
    reject(
        row_op(row_add(b(), 0, n(1))),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the list index must be a u64 value)",
    );
    reject(
        row_op(row_add(n(0), 1, n(1))),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the field offset 1 is outside the 1B element wire)",
    );
    reject(
        row_op(row_add(n(0), 0, b())),
        "rv64 lower: opcode BUFSET is outside the translatable kernel subset (the compound field value must be a uint scalar — the D3 exact-width law keeps the arithmetic in the field's own width)",
    );
    reject(
        wires().stmt_one_inner(
            &*row_add(n(0), 0, n(1)),
            true,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the compound-assignment result is a container value)",
    );
    reject(
        wires().stmt_one_inner(
            &*row_patch(n(0), 0, n(1)),
            true,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the item_set result is a container value)",
    );
    reject(
        wires().emit_itemcat(0),
        "rv64 lower: opcode ITEMCAT is outside the translatable kernel subset (item_concat over a struct container is not lowered — freeze the elements individually)",
    );
    reject(
        arena().emit_itemcat(0),
        "rv64 lower: opcode ITEMCAT is outside the translatable kernel subset (the receiver list escapes into the arena container model; item_concat on an aliased list is not yet lowered)",
    );
    reject(
        arena().emit_insert(0, &*wide(), &*n(0), &crate::test_address_policy()),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (a u128 insert index is not representable — use a u64 index)",
    );
    reject(
        arena().emit_remove(0, &*wide(), &crate::test_address_policy()),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (a u128 remove index is not representable — use a u64 index)",
    );
    reject(
        pair(n(1), n(0)),
        "rv64 lower: pair root node shape unexpected",
    );
    reject(
        pair(two(REMOVE, get(0), n(0)), n(1)),
        "rv64 lower: pair sibling node shape unexpected",
    );
}

#[test]
fn reject_ir_heap() {
    reject(
        heap_plan(&[instr(HGROW, 1), instr(HGROW, 1)], 4),
        "rv64 lower: opcode HGROW is outside the translatable kernel subset (the kernel admits exactly one heap_grow per body — the frame reserves that single constant's segment bytes and the length semantics reference it; exclusive-path pairs reject)",
    );
    reject(
        heap_plan(&[instr(HGROW, 5)], 4),
        "rv64 lower: opcode HGROW is outside the translatable kernel subset (the segment count 5 exceeds SpaceCap::heap_grow_segment 4)",
    );
    reject(
        heap_plan(&[two(IRWHILE, n(1), instr(HGROW, 1))], 4),
        "rv64 lower: opcode HGROW is outside the translatable kernel subset (a heap_grow inside a loop can execute more than once; the kernel admits exactly one constant heap_grow per body)",
    );
    reject(
        keep(SlotTy::None, two(REQ, n(1 << 65), n(1))),
        "rv64 lower: a u128 error value is outside the translatable kernel subset (the kernel's exit channel is 64-bit — use a u64 error value or a u128 constant that fits u64)",
    );
    reject(
        keep(SlotTy::None, one(ERR, n(1 << 65))),
        "rv64 lower: a u128 error value is outside the translatable kernel subset (the kernel's exit channel is 64-bit — use a u64 error value or a u128 constant that fits u64)",
    );
    reject(
        emitter(&[SlotTy::Input], None).emit_put_slot(
            0,
            &*n(1),
            false,
            &crate::test_address_policy(),
        ),
        "rv64 lower: the input parameter cannot be assigned; the call-data argument is read-only — copy it into a local first (e.g. `var t = data`) and assign to that",
    );
    reject(
        emitter(&[SlotTy::List], None).eval(&*mark(TIS, 1, get(0)), &crate::test_address_policy()),
        "rv64 lower: opcode TIS is outside the translatable kernel subset (a container value cannot be used as a value)",
    );
    reject(
        emitter(&[SlotTy::Int], None).eval(&*mark(TIS, 1, get(0)), &crate::test_address_policy()),
        "rv64 lower: opcode TIS is outside the translatable kernel subset (the operand's static type is unknown — a bool-ish mixed flow cannot answer a type test)",
    );
    reject(
        emitter(&[SlotTy::Int], None).eval(&*one(CU128, get(0)), &crate::test_address_policy()),
        "rv64 lower: `as u128` is outside the translatable kernel subset (the operand has no static uint width — pin bool or comparison values with `as u64` first)",
    );
    reject(
        emitter(&[SlotTy::Int], None).eval(&*one(CBYTES, get(0)), &crate::test_address_policy()),
        "rv64 lower: `as bytes` is outside the translatable kernel subset (the operand has no static uint width — pin bool or comparison values with `as u64` before `as bytes`)",
    );
    reject(
        emitter(&[SlotTy::List], None).eval(
            &*mark(CTO, crate::value::ValueTy::Bool as u8, get(0)),
            &crate::test_address_policy(),
        ),
        "rv64 lower: `as bool` is outside the translatable kernel subset (operand type list)",
    );
    reject(
        emitter(&[SlotTy::List], None).emit_map_key_eval(
            &*get(0),
            INSERT,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the map key must be a uint or bytes scalar, got list)",
    );
    reject(
        emitter(&[SlotTy::Int], None).emit_map_key(&*get(0), INSERT, &crate::test_address_policy()),
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the map key has no static uint width)",
    );
}

#[test]
fn reject_ir_conditional_binding() {
    reject(
        check(vec![conditional(put(0, list()))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (list slot 0 is declared under a conditional; declare lists unconditionally)",
    );
    reject(
        check(vec![conditional(put(0, map()))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (map slot 0 is declared under a conditional; declare maps unconditionally)",
    );
    reject(
        map_op(conditional(put(1, get(0)))),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (map slot 1 is alias-bound under a conditional; the descriptor could be read before the binding runs — bind maps unconditionally)",
    );
    reject(
        list_op(conditional(put(1, get(0)))),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (list slot 1 is bound under a conditional; bind containers unconditionally)",
    );
    reject(
        check(vec![
            put(0, pack(PACKMAP, vec![n(1), n(2)])),
            conditional(put(0, map())),
        ]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (a conditional map re-bind changes the slot's value species on one path only; re-bind unconditionally or keep one species)",
    );
    reject(
        check(vec![
            put(0, pack(PACKMAP, vec![n(1), n(2)])),
            conditional(put(0, pack(PACKMAP, vec![n(1), b()]))),
        ]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (a conditional map re-bind changes the slot's value species on one path only; re-bind unconditionally or keep one species)",
    );
}

#[test]
fn reject_ir_nil_flow() {
    reject(
        {
            let mut lw = arena();
            let v = leaf(PNIL);
            maybe_nil(&mut lw, &*v);
            lw.emit_append(0, &*v, &crate::test_address_policy())
        },
        "rv64 lower: opcode APPEND is outside the translatable kernel subset (the appended value may be Nil: the interpreter stores a Nil element and faults only when that element is later read, which a u64 frame block cannot represent — compute the value from definite assignments)",
    );
    reject(
        {
            let mut lw = arena();
            let v = leaf(PNIL);
            maybe_nil(&mut lw, &*v);
            lw.emit_insert(0, &*n(0), &*v, &crate::test_address_policy())
        },
        "rv64 lower: opcode INSERT is outside the translatable kernel subset (the inserted value may be Nil: the interpreter stores a Nil element and faults only when that element is later read, which a tagged scalar cell cannot represent — compute the value from definite assignments)",
    );
    reject(
        {
            let mut lw = bare();
            let v = leaf(PNIL);
            maybe_nil(&mut lw, &*v);
            lw.emit_map_value_stage(
                &*v,
                MapValKind::Uint(8),
                INSERT,
                &crate::test_address_policy(),
            )
        },
        "rv64 lower: opcode INSERT is outside the translatable kernel subset                  (the map value may be Nil: the interpreter stores a Nil entry and faults                  only when it is read back — compute the value from definite assignments)",
    );
    reject(
        {
            let mut lw = arena();
            let v = leaf(PNIL);
            maybe_nil(&mut lw, &*v);
            lw.emit_list_create_arena(0, &*pack(PACKLIST, vec![v]), &crate::test_address_policy())
        },
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 may be Nil; bind list elements unconditionally first)",
    );
}

#[test]
fn reject_ir_emission_limits() {
    reject(
        budget(0),
        "rv64 lower: locals frame 2048B exceeds the addi range; hint: fewer simultaneously-live locals shrink the frame — reuse one name for values with disjoint lifetimes",
    );
    reject(
        budget(256),
        "rv64 lower: the constant heap_grow reserves 256B of frame for the heap and the locals frame 2048B exceeds the 2040B kernel memory budget; hint: fewer simultaneously-live locals (or a smaller segment count) shrink the frame",
    );
    reject(
        {
            let mut lw = bare();
            lw.push_vreg();
            lw.emit_prologue_body_epilogue(&[], &crate::test_address_policy())
        },
        "rv64 lower: value stack not empty at function end",
    );
    reject(
        {
            let mut lw = bare();
            lw.push_vreg();
            lw.stmt_one_inner(
                &*two(IRWHILE, n(1), n(1)),
                false,
                &crate::test_address_policy(),
            )
        },
        "rv64 lower: while loop in expression position is not supported",
    );
    reject(
        {
            let mut lw = bare();
            lw.emit_sqrt128(SQRT)
        },
        "rv64 lower: expression nesting exceeds the 8-value register pool (kernel subset limit)",
    );
    reject(
        arena().emit_item_compound(&*n(1), &*get(0), &*n(0), ADD, &crate::test_address_policy()),
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (compound item assignment on an arena-model (aliased/cloned) list is not yet lowered — use item reads and item_set writes separately)",
    );
    reject(
        rows(ListKind::Empty).emit_list_create(0, &*n(0), &crate::test_address_policy()),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (unsupported list creation shape)",
    );
    reject(
        nil_pack(ListKind::FrameStatic { n: 1 }),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 may be Nil; bind list elements unconditionally first)",
    );
    reject(
        {
            let mut lw = arena();
            let v = leaf(PNIL);
            maybe_nil(&mut lw, &*v);
            lw.emit_itemset_write(&*n(0), &*v, 0, &crate::test_address_policy())
        },
        "rv64 lower: opcode ITEMSET is outside the translatable kernel subset (the stored value may be Nil: the interpreter stores a Nil element and faults only when that element is later read, which a u64 frame block cannot represent — compute the value from definite assignments)",
    );
    reject(
        {
            let mut lw = emitter(&[SlotTy::Int], None);
            lw.push_vreg();
            lw.emit_heap_write(
                &*get(0),
                false,
                false,
                Some(0),
                &crate::test_address_policy(),
            )
        },
        "rv64 lower: opcode HWRITE is outside the translatable kernel subset (the written value's width is not static — the interpreter extracts its canonical bytes at the value's own width, a bool mixed with ints has none)",
    );
    reject(
        {
            let mut lw = emitter(&[SlotTy::List], None);
            lw.push_vreg();
            lw.emit_heap_write(
                &*get(0),
                false,
                false,
                Some(0),
                &crate::test_address_policy(),
            )
        },
        "rv64 lower: opcode HWRITE is outside the translatable kernel subset (the written value must be bytes or a uint scalar — the interpreter extracts its canonical bytes; List values are not in the kernel subset)",
    );
    reject(
        {
            let mut lw = emitter(&[SlotTy::Bytes, SlotTy::Int], None);
            lw.emit_bufset(0, &*n(0), &*get(1), None, &crate::test_address_policy())
        },
        "rv64 lower: buf_set is outside the translatable kernel subset (the written value has no static uint width — pin bool or comparison values with `as u64`)",
    );
    reject(
        expr(mark(LEFT, 2, b())),
        "rv64 lower: LEFT literal count 2 is out of bounds for a 1-byte literal",
    );
    reject(
        expr(crate::ir::boxed(IRNodeParam2 {
            inst: HREADUL,
            para: [255, 255],
        })),
        "rv64 lower: opcode HREADUL is outside the translatable kernel subset (uint type 7 not supported)",
    );
    reject(
        emitter(&[SlotTy::List], None).eval(&*one(CLEAR, get(0)), &crate::test_address_policy()),
        "rv64 lower: opcode CLEAR is outside the translatable kernel subset (a list value cannot be used as a value)",
    );
    reject(
        emitter(&[SlotTy::Int], None).eval(&*mark(INC, 1, get(0)), &crate::test_address_policy()),
        "rv64 lower: opcode INC is outside the translatable kernel subset (the INC/DEC operand must be a definite uint value)",
    );
    reject(
        emitter(&[SlotTy::Int], Some(8)).emit_xop_stmt(
            0,
            LxOp::Add,
            &*wide(),
            128,
            false,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (a u128 compound result cannot fit a narrower slot — keep the slot's width uniform)",
    );
    reject(
        emitter(&[SlotTy::Int], Some(8)).emit_xop_stmt(
            0,
            LxOp::Add,
            &*get(0),
            128,
            false,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (a u128 compound result cannot fit a narrower slot — keep the slot's width uniform)",
    );
    reject(
        bare().triop_arith_width(
            &tri(CLAMP, b(), b(), b()),
            CLAMP,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode CLAMP is outside the translatable kernel subset (operands need static uint widths, got None, None and None)",
    );
    reject(
        bare().emit_clamp128(&tri(CLAMP, wide(), b(), b()), &crate::test_address_policy()),
        "rv64 lower: CLAMP is outside the translatable kernel subset at u128 width (the bounds need definite uint widths, got None and None)",
    );
    reject(
        bin128(ADD, wide(), b()),
        "rv64 lower: opcode ADD is outside the translatable kernel subset (u128 arithmetic needs definite uint widths on both operands, got Some(128) and None — pin a widthless/bool operand with `as u128`; comparisons may stay mixed)",
    );
    reject(
        bin128(BSHL, wide(), b()),
        "rv64 lower: opcode BSHL is outside the translatable kernel subset at u128 width (operands need definite uint widths, got Some(128) and None)",
    );
    reject(
        bin128(CAT, wide(), wide()),
        "rv64 lower: CAT is outside the translatable kernel subset at u128 width (the kernel computes u128 add/sub/mul/div/mod, bitwise, shifts, pow, min/max/absdiff, div_up/div_exact and comparisons)",
    );
    reject(
        xlg(LxLg::And, b()),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (bytes truthiness scans the content — unsupported for the local logic ops)",
    );
    reject(
        xlg(LxLg::Eq, b()),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (bytes content equality is not supported for the local logic ops)",
    );
    reject(
        xlg(LxLg::Eq, boolean()),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (value_content_eq faults Arithmetic(90) on mixed bool/uint types)",
    );
    reject(
        xlg(LxLg::Gt, b()),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (the ordered local logic ops need uint operands — the interpreter faults Arithmetic(90) otherwise)",
    );
}

#[test]
fn reject_ir_storage_contract() {
    reject(
        rows(ListKind::NotList).eval(&*two(ITEMGET, get(0), n(0)), &crate::test_address_policy()),
        "rv64 lower: opcode ITEMGET is outside the translatable kernel subset",
    );
    reject(
        rows(ListKind::NotList).eval(&*one(LENGTH, get(0)), &crate::test_address_policy()),
        "rv64 lower: opcode LENGTH is outside the translatable kernel subset",
    );
    reject(
        rows(ListKind::NotList).eval(&*two(HASKEY, get(0), n(0)), &crate::test_address_policy()),
        "rv64 lower: opcode HASKEY is outside the translatable kernel subset",
    );
    reject(
        rows(ListKind::Empty).eval(
            &*two(ITEMGET, get(0), n(1 << 32)),
            &crate::test_address_policy(),
        ),
        "rv64 lower: ITEMGET constant index 4294967296 exceeds the u32 index space",
    );
    reject(
        rows(ListKind::NotList).emit_itemcat(0),
        "rv64 lower: opcode ITEMCAT is outside the translatable kernel subset",
    );
    reject(
        arena().emit_list_create_arena(0, &*n(1), &crate::test_address_policy()),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (unsupported list creation shape)",
    );
    reject(
        arena().emit_list_bytes_itemget(&*n(1 << 32), 0, &crate::test_address_policy()),
        "rv64 lower: ITEMGET constant index 4294967296 exceeds the u32 index space",
    );
    reject(
        nil_pack(ListKind::FrameBytes { n: 1, nb: 1 }),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 may be Nil; bind list elements unconditionally first)",
    );
    reject(
        row_read(1),
        "rv64 lower: ITEMGET constant index 1 is out of bounds for a struct container of length 1",
    );
    reject(
        row_read(1 << 32),
        "rv64 lower: ITEMGET constant index 4294967296 exceeds the u32 index space",
    );
    reject(
        pair_nil(),
        "rv64 lower: opcode REMOVE is outside the translatable kernel subset (the pair value may be Nil: the interpreter stores a Nil element and faults only when that element is later read, which a u64 frame block cannot represent — compute the value from definite assignments)",
    );
    reject(
        emitter(&[SlotTy::List; 65], None).stmt_one_inner(
            &*local_add(),
            false,
            &crate::test_address_policy(),
        ),
        "rv64 lower: opcode XOP is outside the translatable kernel subset (compound assignment on a list is not supported)",
    );
    reject(
        emitter(&[SlotTy::Input], None).eval(&*mark(XOP, 0, n(1)), &crate::test_address_policy()),
        "rv64 lower: the input parameter cannot be assigned; the call-data argument is read-only — copy it into a local first (e.g. `var t = data`) and assign to that",
    );
    reject(
        expr(three(IRIFR, n(1), n(1), b())),
        "rv64 lower: choose arms must have the same result type (yes 1 entries, no 2)",
    );
}

#[test]
fn reject_ir_bindings() {
    reject(
        plan_plain(vec![put(0, list()), put(0, list())]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (re-binding the list in slot 0; lists are single-assignment — mutate with append/clear instead)",
    );
    reject(
        plan_plain(vec![put(0, list()), one(CLONE, get(0))]),
        "rv64 lower: opcode CLONE is outside the translatable kernel subset",
    );
    reject(
        check(vec![put(0, pack(PACKLIST, vec![addr()]))]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (element 0 is not a u64 value)",
    );
    reject(
        check(vec![put(0, map()), put(1, n(0)), put(1, one(KEYS, get(0)))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (slot 1 is already int; a map snapshot list cannot be re-bound)",
    );
    reject(
        check(vec![put(0, list()), put(1, n(0)), put(1, get(0))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (aliasing a list value into slot 1; list values cannot be copied)",
    );
    reject(
        check(vec![put(0, list()), mark(XLG, 1, get(0))]),
        "rv64 lower: opcode XLG is outside the translatable kernel subset (a list value cannot be used by XLG)",
    );
    reject(
        check(vec![put(0, list()), put(1, get(0)), one(ITEMCAT, get(0))]),
        "rv64 lower: opcode ITEMCAT is outside the translatable kernel subset (the receiver list escapes into the arena container model; item_concat on an aliased list is not yet lowered)",
    );
    reject(
        check(vec![
            put(0, list()),
            put(1, pack(PACKLIST, vec![n(0)])),
            two(APPEND, get(0), n(256)),
            two(MERGE, get(0), get(1)),
        ]),
        "rv64 lower: opcode MERGE is outside the translatable kernel subset (the receiver's element width is 16 bits and the source's is 8; the arena object stores one element width per slot — merge lists of the same element width)",
    );
    reject(
        plan(
            &[put(0, b()), put(0, n(0))],
            true,
            4,
            true,
            &crate::test_address_policy(),
        ),
        "rv64 lower: the input parameter cannot be assigned a non-bytes value — the call-data argument is read-only; copy it into a local first (e.g. `var t = data`) and assign to that",
    );
    reject(
        plan(
            &[put(0, b()), mark(XOP, 0, n(0))],
            true,
            4,
            true,
            &crate::test_address_policy(),
        ),
        "rv64 lower: the input parameter cannot be assigned; the call-data argument is read-only — copy it into a local first (e.g. `var t = data`) and assign to that",
    );
    reject(
        check(vec![put(0, n(1)), put(0, n(256)), two(BSHL, get(0), n(1))]),
        "rv64 lower: opcode PUT is outside the translatable kernel subset (local slot #0 mixes sub-128 static widths 8 and 16; the kernel subset needs one static width per slot — keep each width in its own slot or pin the slot with an explicit `$<n>` alias)",
    );
    reject(
        check(vec![put(0, n(1)), put(1, sorted_map(get(0)))]),
        "rv64 lower: opcode PACKMAP is outside the translatable kernel subset (the map value's uint width is fixed after the read sites were typed; pin the value with an explicit width cast so every flow agrees)",
    );
    reject(
        check(vec![put(0, boolean()), put(1, sorted_map(get(0)))]),
        "rv64 lower: opcode PACKMAP is outside the translatable kernel subset (the map value's uint width is not statically fixed)",
    );
    reject(
        check(vec![
            put(0, boolean()),
            put(0, n(1)),
            put(1, map()),
            two(HASKEY, get(1), get(0)),
        ]),
        "rv64 lower: opcode HASKEY is outside the translatable kernel subset (the map key's static type is unknown — a bool-ish mixed flow cannot be normalized; bind it to an explicitly typed local first)",
    );
    reject(
        check(vec![put(0, sorted_map(leaf(PNIL)))]),
        "rv64 lower: opcode PACKMAP is outside the translatable kernel subset (the map value has no static uint width; pin it with a literal suffix or an explicit cast)",
    );
    reject(
        check(vec![
            put(0, list()),
            expr_seq(vec![get(0), n(1), leaf(PACKLIST), push_stack(ITEMCAT)]),
        ]),
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (assembly element list is a list value — the folded construction build lowers scalar and bytes fields only)",
    );
}

#[test]
fn reject_packcat_element_without_static_width() {
    let mut lower = emitter(&[SlotTy::Int], None);
    let span = [get(0), n(1), leaf(PACKLIST), push_stack(ITEMCAT)];
    let error = lower
        .emit_packcat_fold(&span, 1, None, &crate::test_address_policy())
        .unwrap_err();
    assert_eq!(
        error.msg,
        "rv64 lower: opcode PACKLIST is outside the translatable kernel subset (an assembly element has no static uint width — pin bool or comparison values with an explicit cast)"
    );
    assert_eq!(
        error
            .value
            .as_deref()
            .and_then(|v| v.downcast_ref::<LowerReject>()),
        Some(&LowerReject::Opcode(PACKLIST))
    );
}

// Limit the register allocator to a single entry to exercise each checked
// stack subtraction independently of the outer planner's depth check.
#[test]
fn reject_ir_incomplete_register_groups() {
    const DEPTH: &str =
        "rv64 lower: expression nesting exceeds the 8-value register pool (kernel subset limit)";
    for node in [
        two(POW, n(3), get(0)),
        three(CLAMP, n(1), n(0), n(2)),
        three(CHOOSE, get(0), n(2), n(3)),
        one(TNIL, wide()),
        one(SQRT, wide()),
    ] {
        let mut lw = emitter(&[SlotTy::Int], Some(8));
        lw.vregs.truncate(1);
        reject(lw.eval(&*node, &crate::test_address_policy()), DEPTH);
    }
    let mut lw = bare();
    lw.vregs.truncate(1);
    let radicand = wide();
    maybe_nil(&mut lw, &*radicand);
    reject(
        lw.eval(&*one(SQRT, radicand), &crate::test_address_policy()),
        DEPTH,
    );
    for (op, old) in [(LxLg::Eq, true), (LxLg::Eq, false), (LxLg::Lt, false)] {
        let mut lw = emitter(&[SlotTy::Int], Some(128));
        lw.vregs.truncate(1);
        let rhs = wide();
        maybe_nil(&mut lw, &*rhs);
        let node = mark(XLG, crate::rt::encode_local_logic_mark(op, 0).unwrap(), rhs);
        lw.nil_occ.insert(
            node_addr(&*node),
            NilOcc {
                val: false,
                xop_old: old,
            },
        );
        reject(lw.eval(&*node, &crate::test_address_policy()), DEPTH);
    }
}

#[test]
fn registered_kernels_match_the_emitter_families() {
    use crate::rt::FinKernel::*;
    for s in crate::rt::fin_specs() {
        let family = match s.kernel {
            Div | Quantize | SqrtMul | SatAdd | SatSub => FIN2,
            MulAddDiv | MulSubDiv | Mul3Div | Wavg2 | Lerp => FIN4,
            RPow => FINPOW3,
            AbsDiffLte => FINP3,
            WithinBps | CrossLte | CrossGte | CrossEq => FINP4,
            MulDiv | ScaledDiv | DevScaled | ScaledAdd | ScaledSub | MulShr | MulDivDenAdd
            | MulDivDenSub | U64Mad => FIN3,
        };
        assert_eq!(s.family, family, "{}", s.name);
        assert_eq!(
            crate::rt::fin_spec_lookup(family, s.id).unwrap().kernel,
            s.kernel
        );
        // Compile the actual registered operation, keeping the arguments
        // variable so a constant fold cannot hide a missing emitter arm.
        let args = vec!["x"; usize::from(s.argc().unwrap())].join(", ");
        let call = format!("{}({args})", s.name);
        let result = match family {
            FINP3 | FINP4 => format!("if {call} {{ return 1u64 as bytes }}\nreturn 0u64 as bytes"),
            _ => format!("return {call} as bytes"),
        };
        let (ir, _) = super::helpers::compile(&format!("var x = 1u64\n{result}"));
        lower_body(&ir, &crate::test_address_policy())
            .unwrap_or_else(|err| panic!("{call}: {err}"));
    }
}

#[test]
fn hreadu_accepts_every_short_marker() {
    for mark in 0..=u8::MAX {
        let len = hreadu_len(mark);
        assert_eq!(Some(len), heap_uint_len(u64::from(mark) >> 6));
        let read = instr(HREADU, mark);
        assert_eq!(
            bare().int_width(&*read, &crate::test_address_policy()),
            Some((8 * len) as u32)
        );
        expr(read).unwrap();
    }
}

#[test]
fn stats_reject_truncated_instruction_tails() {
    use container::{CALC_PROFILE_RV64IM as im, CALC_PROFILE_RV64IMC as imc};
    let word = 0x13u32.to_le_bytes(); // addi x0, x0, 0
    for (profile, head) in [(im, &word[..]), (imc, &[1, 0][..])] {
        assert_eq!(rv_code_stats(head, profile, 0).unwrap().insts, 1);
        for end in 1..4 {
            let code = [head, &word[..end]].concat();
            assert!(rv_code_stats(&code, profile, 0).is_err());
        }
        let code = [head, &word].concat();
        assert_eq!(rv_code_stats(&code, profile, 0).unwrap().insts, 2);
    }
}

#[test]
fn relaxation_widens_each_site_once() {
    // One far forward branch and jump overflow both compressed windows.
    // Only the branch needs another pass to reach trampoline form.
    let emit = |wide: &[usize], long: &[usize]| {
        let mut asm = Asm::new_rvc();
        asm.wide_c_ids.extend(wide);
        asm.long_branch_ids.extend(long);
        let end = asm.new_label();
        asm.beq(8, ZERO, end);
        asm.jal_(ZERO, end);
        for _ in 0..1024 {
            asm.word(0x13);
        }
        asm.place(end);
        asm.finish()
    };
    let Err(FinishErr::WideCOverflow(wide)) = emit(&[], &[]) else {
        panic!("expected compressed branch and jump overflow");
    };
    assert_eq!(wide, [0, JAL_C_ID_BIT]);
    let Err(FinishErr::BranchOverflow(long)) = emit(&wide, &[]) else {
        panic!("expected full-width branch overflow");
    };
    assert_eq!(long, [0]);
    assert_eq!(emit(&wide, &long).unwrap().len(), 4096 + 8 + 4);
}

#[test]
fn map_alias_replaces_singleton_species() {
    // The destination's old species must be discarded before joining.
    for (source, dest) in [(0, 1), (1, 0)] {
        let fp = check(vec![
            put(source, sorted_map(b())),
            put(dest, sorted_map(n(1))),
            put(dest, get(source)),
        ])
        .unwrap();
        for slot in [source, dest] {
            assert_eq!(fp.slot[slot as usize], SlotTy::Map(MapValKind::Bytes));
        }
    }
}

#[test]
fn map_addresses_rejected_before_width_replay() {
    for value in [addr(), get(1)] {
        check_plan_rejection(
            check(vec![put(1, addr()), put(0, sorted_map(value))]),
            "PACKMAP",
            "an address value is not yet supported as a map value",
        );
    }
}

#[test]
fn entry_guard_recognizes_high_slot_get() {
    let policy = crate::test_address_policy();
    let mut run = vec![
        get(4),
        push_stack(DUP),
        push_stack(SIZE),
        instr(PU8, 16),
        push_stack(EQ),
        push_stack(AST),
        pop(),
    ];
    assert_eq!(
        entry_guard_run_parts(&run, 0, &policy),
        Some((16, vec![], vec![], run.len()))
    );
    // A literal sharing the same immediate width must not pass as a slot read.
    run[0] = instr(PU8, 4);
    assert_eq!(entry_guard_run_parts(&run, 0, &policy), None);
}

#[test]
fn reject_loop_body_with_unconsumed_result() {
    // A bare expression-if leaves an arm result for its enclosing block.
    // With no block consuming the result the loop backedge is unbalanced.
    let body = three(IRIFR, n(1), two(DIV, n(1), n(0)), n(2));
    let loop_node = two(IRWHILE, n(1), body);
    reject(
        bare().stmt_one_inner(&*loop_node, false, &crate::test_address_policy()),
        "rv64 lower: while body leaves values on the stack",
    );
}
#[track_caller]
fn check_plan_rejection(plan: Ret<FramePlan>, opcode: &str, reason: &str) {
    let err = plan
        .err()
        .expect("ill-typed kernel passed planning")
        .to_string();
    assert!(
        err.contains(&format!("opcode {opcode} ")) && err.contains(reason),
        "{err}"
    );
}

#[test]
fn final_map_value_check_rejects_self_binding() {
    // The RHS assigns and reads a scalar during the provisional walk.
    // After the outer PUT, that same read names the destination map.
    let value = expr_seq(vec![put(0, n(1)), get(0)]);
    check_plan_rejection(
        check(vec![put(0, sorted_map(value))]),
        "PACKMAP",
        "the map value must be a scalar, got map",
    );
}

#[test]
fn final_map_key_check_rejects_forward_list_reference() {
    // HASKEY sees the read before the planner knows slot 1 is a list.
    check_plan_rejection(
        check(vec![
            put(0, map()),
            two(HASKEY, get(0), get(1)),
            put(1, list()),
        ]),
        "HASKEY",
        "the map key must be a uint or bytes scalar, got list",
    );
}

#[test]
fn wire_patch_requires_static_width() {
    check_plan_rejection(
        row_op(row_patch(n(0), 0, leaf(PNIL))),
        "BUFSET",
        "the written value has no static width",
    );
}

#[test]
fn map_mutation_result_is_not_a_variable_alias() {
    check_plan_rejection(
        map_op(put(1, three(INSERT, get(0), n(1), n(1)))),
        "PUT",
        "a map value cannot be copied into slot 1; bind it from a map variable",
    );
}

#[test]
fn wire_list_cannot_alias_a_scalar_list_slot() {
    check_plan_rejection(
        row_op(put(1, get(0))),
        "PUT",
        "aliasing a list value into slot 1; list values cannot be copied",
    );
}

#[test]
fn u128_compound_ops_preserve_both_limbs() {
    let body = "var x = 18446744073709551615u128
                x += 7
                x *= 6
                x -= 3
                x /= 3
                return x as bytes";
    let expected = ((u128::from(u64::MAX) + 7) * 6 - 3) / 3;
    assert_eq!(super::helpers::run_e2e(body, &[]), expected.to_be_bytes());
}

#[test]
fn narrow_cast_folds_only_in_range_literals() {
    for (cast, limit) in [(CU8, 255), (CU16, 65535), (CU32, 4294967295)] {
        let valid = one(cast, n(limit));
        let folded = crate::lang::ir_literal_value(&*valid, &crate::test_address_policy())
            .unwrap()
            .unwrap();
        assert_eq!(folded.extract_u128().unwrap(), limit);
        let overflow = one(cast, n(limit + 1));
        assert!(
            crate::lang::ir_literal_value(&*overflow, &crate::test_address_policy())
                .unwrap()
                .is_none()
        );
        // Overflow remains a runtime cast failure, not a compile rejection.
        expr(overflow).unwrap();
    }
}

#[test]
fn hvm_stats_count_instructions_once_and_include_payload_bytes() {
    assert_eq!(hvm_bytecode_stats(&[]).unwrap(), (0, 0));
    let stream = [
        PU16 as u8,
        0,
        1,
        PBUF as u8,
        2,
        0x01,
        IRLEAVE as u8,
        PBUFL as u8,
        0,
        2,
        PBUF as u8,
        END as u8,
        NOP as u8,
    ];
    let table = GasTable::new(0);
    let base = [PU16, PBUF, PBUFL, NOP]
        .into_iter()
        .map(|op| table.gas(op as u8))
        .sum();
    assert_eq!(hvm_bytecode_stats(&stream).unwrap(), (stream.len(), base));
}

#[test]
fn hvm_stats_propagate_invalid_and_truncated_instruction_codes() {
    use vmwire::rt::ItrErrCode::{InstInvalid, InstParamsErr};
    let invalid = hvm_bytecode_stats(&[NOP as u8, 0x01]).unwrap_err();
    assert_eq!(invalid.code, InstInvalid.sys_code());
    for tail in [
        &[PU16 as u8, 0, 1][..],
        &[PBUF as u8, 2, 0, 0],
        &[PBUFL as u8, 0, 2, 0, 0],
    ] {
        for end in 1..tail.len() {
            let bytes = [&[NOP as u8][..], &tail[..end]].concat();
            let err = hvm_bytecode_stats(&bytes).unwrap_err();
            assert_eq!(err.code, InstParamsErr.sys_code(), "{bytes:?}");
        }
    }
}
