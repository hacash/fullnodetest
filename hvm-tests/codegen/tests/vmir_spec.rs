//! Protocol vectors from VMIR-SPEC.md. Hex outputs are the expected final layout,
//! including automatic cleanup, even along paths which never execute.
use hvm_codegen::{
    codegen, codegen_body, codegen_body_traced, codegen_traced, convert_ir_to_runtime_bytecode,
    convert_ir_to_runtime_bytecode_with_entry as admit, verify_body, verify_body_with_entry,
};
use vmwire::rt::{
    ir::{parse_ir_block, parse_ir_body, parse_ir_node_one, VmIR},
    verify::VerifyEntryStack::{self, Argv, Empty, OptionalArgv, Shared},
    ItrErrCode,
};

fn hex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn check(name: &str, raw: &[u8], entry: VerifyEntryStack, expected: &str) {
    let result = admit(raw, entry);
    match expected {
        "reject" => assert!(result.is_err(), "{name}: accepted {result:02x?}"),
        "unproven" => {
            let err = result.as_ref().expect_err(name);
            assert_eq!(err.0, ItrErrCode::StackError, "{name}: {err:?}");
            assert!(err.1.contains("unknown stack effect"), "{name}: {err:?}");
        }
        bytes => assert_eq!(result.as_ref().expect(name), &hex(bytes), "{name}"),
    }
    let optional = admit(raw, OptionalArgv);
    assert_eq!(
        optional.as_ref().ok(),
        admit(raw, Empty)
            .or_else(|_| admit(raw, Argv))
            .as_ref()
            .ok(),
        "{name}"
    );
    assert_eq!(
        convert_ir_to_runtime_bytecode(raw).as_ref().ok(),
        optional.as_ref().ok(),
        "{name}"
    );
    let mut pos = 0;
    let Ok(block) = parse_ir_block(raw, &mut pos) else {
        assert!(result.is_err() && optional.is_err(), "{name}");
        return;
    };
    assert_eq!(pos, raw.len(), "{name}");
    assert_eq!(
        block.validate_body().is_ok(),
        parse_ir_body(raw).is_ok(),
        "{name}"
    );
    assert_eq!(block.serialize_body().expect(name), raw, "{name}");
    let tree = VmIR::from(block);
    assert_eq!(verify_body(&tree).is_ok(), optional.is_ok(), "{name}");
    assert_eq!(
        verify_body_with_entry(&tree, entry).is_ok(),
        result.is_ok(),
        "{name}"
    );
    let memory = codegen_body(&tree, entry);
    let traced = codegen_body_traced(&tree, entry);
    if let Ok((bytes, ranges)) = &traced {
        assert_eq!(ranges.first(), Some(&(0..bytes.len())), "{name}");
    }
    assert_eq!(memory.as_ref().ok(), result.as_ref().ok(), "{name}");
    assert_eq!(traced.map(|(b, _)| b).ok(), result.ok(), "{name}");
}

#[test]
fn frozen_admission_and_layout_vectors() {
    let mut seen = std::collections::BTreeSet::new();
    let mut failed = Vec::new();
    for line in include_str!("vmir_spec.tsv").lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, entry, raw, expected, section] = fields.as_slice() else {
            panic!("{line}")
        };
        assert!(seen.insert((*name, *entry)), "duplicate: {line}");
        let entry = match *entry {
            "Argv" => Argv,
            "Empty" => Empty,
            "Shared(2)" => Shared(2),
            _ => panic!("{line}"),
        };
        let name = format!("§{section} {name} {entry:?}");
        if std::panic::catch_unwind(|| check(&name, &hex(raw), entry, expected)).is_err() {
            failed.push(name);
        }
    }
    assert_eq!(seen.len(), 70, "incomplete VmIR conformance table");
    assert!(failed.is_empty(), "failing vectors: {failed:?}");
}

#[test]
fn implicit_root_is_the_only_region_with_entry_slots() {
    for (ir, output) in [
        ("7f017c0044ee80", "7f01447c0080ee"),
        ("7f02694424ef", "7f02442469ef"),
    ] {
        check(ir, &hex(ir), Argv, output);
        check(ir, &hex(ir), Empty, "reject");
    }
    for ir in [
        "7f01f200017c0044ef",
        "f2000142ef",
        "7f0269444500ef",
        "eeb0254500",
        "eeb025f30002f00002264627",
        "f0000125f42a4242ef",
        "f0000125f62a42ef",
        "f0000125f44500fefeef",
        "eeb025f52a450026",
        "7f01eeb025f300027c004426",
    ] {
        check(ir, &hex(ir), Shared(8), "reject");
    }
    check("explicit label", &hex("f20001f900ef"), Empty, "e20000ef");
    check("implicit root", &hex("f900ef"), Empty, "reject");
}

#[test]
fn loop_scope_follows_positions_not_tree_depth() {
    // The block tail inherits its loop. Function operands, conditions,
    // expression arms and the value of LEAVE may not exit that loop.
    check(
        "block tail",
        &hex("f625f30001f10001f7ef"),
        Empty,
        "25e60007e2000442e2fff5ef",
    );
    for ir in [
        "f625eef10001f7ef",
        "f625f4f10001f7fefeef",
        "f625f525f10001f826ef",
        "f625f30002f900f10001f725ef",
    ] {
        check(ir, &hex(ir), Empty, "reject");
    }
}

#[test]
fn physical_end_is_not_the_end_of_a_fragment() {
    let raw = hex("fa0001f00006251900000000");
    check("tail", &raw, Empty, "251900000000");
    let list = parse_ir_node_one(&raw, &mut 0).unwrap();
    assert!(codegen(&list).is_err());
    assert!(codegen_traced(&list).is_err());
    assert!(codegen_body(&list, Empty).is_err());
    check(
        "ordinary",
        &[raw.as_slice(), &[0xef]].concat(),
        Empty,
        "reject",
    );
    check("nt is a fault", &hex("eef10001ff"), Empty, "ffee");
    check("nt cannot end the function", &[0xff], Empty, "reject");
}

#[test]
fn static_rules_also_apply_after_a_terminal() {
    for ir in [
        "eff000024101ef",
        "eff000024701ef",
        "eff000024902ef",
        "eff00001faef",
        "efe00003ef",
        "eff0000120f0000125ef",
        "eff00002e101ef",
    ] {
        check(ir, &hex(ir), Empty, "reject");
    }
}

#[test]
fn stack_constants_are_local_and_follow_emitted_instructions() {
    for (ir, output) in [
        ("eef10001f000042525446a", "2525446aee"),
        ("eef10003f000022525f20000f000016a", "25256aee"),
        ("eef10003f000022525f20001fef000016a", "2525fe6aee"),
        ("eef1000325f3000125f000016a", "25256aee"),
        ("eef10001f0000325406a", "25406aee"),
        ("eef10001f0000325255b", "25255bee"),
    ] {
        check(ir, &hex(ir), Empty, output);
    }
    check(
        "discard does not restore top",
        &hex("eef10003f000022525f2000126f000016a"),
        Empty,
        "unproven",
    );
    check(
        "count not known on all paths",
        &hex("7f017c0044eef10001f0000b80e4042525e1032526266a"),
        Argv,
        "reject",
    );
}

#[test]
fn terminal_merge_exception_requires_a_contiguous_fixed_suffix() {
    check(
        "split raw suffix",
        &hex("7f017c0044fa0003f0000480e40125f0000125f00001eeef"),
        Argv,
        "7f01447c0080e4012525eeef",
    );
    for suffix in ["4300ee", "ffef", "120000000000", "1900000000ee", "e100ee"] {
        let mut raw = hex("7f017c0044fa0001f000002580e40125");
        raw.extend(hex(suffix));
        raw[10] = (raw.len() - 11) as u8;
        raw.push(0xef);
        check(suffix, &raw, Argv, "reject");
    }
}

#[test]
fn complete_function_size_and_depth_limits_are_independent() {
    // Headers count towards IR size but not runtime size.
    let mut raw = vec![0xf0, 0xff, 0xfb];
    raw.resize(65534, 0xfe);
    raw.push(0xef);
    assert_eq!(admit(&raw, Empty).unwrap(), &raw[3..]);
    let mut block = parse_ir_block(&raw, &mut 0).unwrap();
    block.push(parse_ir_node_one(&[0xef], &mut 0).unwrap());
    let encoding_error = block.serialize_body().unwrap_err();
    assert_eq!(encoding_error.0, ItrErrCode::CodeTooLong);
    assert!(encoding_error.1.contains("at least 65536 bytes"));
    assert!(encoding_error
        .1
        .contains("65535-byte (u16) code segment ceiling"));
    assert!(codegen_body(&VmIR::from(block), Empty).is_err());
    raw.push(0xef);
    assert!(admit(&raw, Empty).is_err());
    // Each discarded literal adds a POP to the runtime code.
    let mut literals = vec![0x25; 32767];
    literals.push(0xef);
    let bytes = admit(&literals, Empty).unwrap();
    assert_eq!(bytes.len(), 65535);
    assert!(bytes[..65534]
        .chunks_exact(2)
        .all(|pair| pair == [0x25, 0x42]));
    literals.insert(0, 0xfe);
    let emission_error = admit(&literals, Empty).unwrap_err();
    assert_eq!(emission_error.0, ItrErrCode::CodeTooLong);
    assert!(emission_error.1.contains("65536 bytes"));
    assert!(emission_error
        .1
        .contains("65535-byte (u16) code segment ceiling"));
    let mut nested = [0xf2, 0, 1].repeat(32);
    nested.push(0xef);
    check("implicit root costs no depth", &nested, Empty, "ef");
    nested.splice(..0, [0xf2, 0, 1]);
    assert!(admit(&nested, Empty).is_err());
}

#[test]
fn widening_and_shared_stack_height() {
    // DUPN 255 doubles 255 live slots. Exactly two POPN 255 exhaust them.
    let raw = hex("f0000641ff43ff43ffef");
    check("not enough for DUPN", &raw, Shared(254), "reject");
    check("two complete windows", &raw, Shared(255), "41ff43ff43ffef");
    let mut more = raw;
    more.insert(more.len() - 1, 0x42);
    check("no leftovers", &more, Shared(255), "reject");
    check(
        "one extra shared slot",
        &more,
        Shared(256),
        "41ff43ff43ff42ef",
    );
    assert!(admit(&[0x25, 0xef], Shared(usize::MAX)).is_err());
}

#[test]
fn layout_checks_do_not_erase_ir_boundaries() {
    // The bytes are identical, but the second form introduces a protected region.
    check("same list", &hex("fa000225f0000142ef"), Empty, "2542ef");
    check("nested list", &hex("fa000225fa000142ef"), Empty, "reject");
    // Splitting complete raw instructions does not split their shared stack.
    check(
        "raw pair",
        &hex("eef10002f0000325e100f0000226b0"),
        Empty,
        "25e10026b0ee",
    );
    check(
        "structured pack",
        &hex("eef10004f0000125f0000126266a"),
        Empty,
        "2526266aee",
    );
    check(
        "wrong direct child count",
        &hex("eef10003f000022526266a"),
        Empty,
        "reject",
    );
    check(
        "fused raw pack",
        &hex("eef10001f000042526266a"),
        Empty,
        "2526266aee",
    );
    for ir in [
        "f20002f0000325e10126ef",
        "eef10001e101ef",
        "f42b25e103ef",
        "eef30002f0000325e10126",
        "eef10001f00002e101ef",
    ] {
        check(ir, &hex(ir), Empty, "reject");
    }
}
