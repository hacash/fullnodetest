use super::*;
use crate::rt::ValueTy;
use std::collections::HashMap;

fn field(name: &str, ty: StructFieldTy) -> StructField {
    StructField {
        name: name.to_string(),
        ty,
    }
}

fn resolve_all(decls: Vec<(&str, Vec<StructField>)>) -> HashMap<String, Rc<StructSchema>> {
    let owned: Vec<(String, Vec<StructField>)> =
        decls.into_iter().map(|(n, f)| (n.to_string(), f)).collect();
    resolve_struct_group(&owned, &HashMap::new()).unwrap()
}

#[test]
fn fixed_layout_flattens_nested_offsets() {
    let g = resolve_all(vec![
        (
            "Point",
            vec![
                field("x", StructFieldTy::Scalar(ValueTy::U64)),
                field("y", StructFieldTy::Scalar(ValueTy::U64)),
            ],
        ),
        (
            "Rect",
            vec![
                field("a", StructFieldTy::Nested("Point".into())),
                field("b", StructFieldTy::Nested("Point".into())),
            ],
        ),
    ]);
    let rect = &g["Rect"];
    assert_eq!(rect.fixed_size(), Some(32));
    // Nested leaf r.b.y at 24.
    let target = rect
        .lookup_path(&["b".into(), "y".into()])
        .expect("b.y resolves");
    let PathTarget::Leaf(l) = target else {
        panic!("expected leaf");
    };
    assert_eq!((l.offset, l.size, l.ty), (24, 8, ValueTy::U64));
    // Whole nested struct.
    let target = rect.lookup_path(&["a".into()]).unwrap();
    let PathTarget::Nested(n) = target else {
        panic!("expected nested");
    };
    assert_eq!((n.offset, n.size), (0, 16));
    assert_eq!(n.schema.name, "Point");
}

/// Regression (M2-core slice 5): the flatten pass must iterate the
/// aligned `nested` vec, not the plans. A scalar field BEFORE a nested
/// one used to misalign the old positional pairing and silently drop the
/// nested leaves from `layout.leaves` — which the framed entry guard's
/// address sweep reads (`v.x` reads still worked via the `nested` hop,
/// masking the loss). Also pins transitive flattening (two levels).
#[test]
fn flatten_keeps_nested_leaves_when_scalars_precede() {
    let g = resolve_all(vec![
        (
            "Inner",
            vec![
                field("t", StructFieldTy::Scalar(ValueTy::U8)),
                field("addr", StructFieldTy::Scalar(ValueTy::Address)),
            ],
        ),
        (
            "Outer",
            vec![
                field("tag", StructFieldTy::Scalar(ValueTy::U8)),
                field("in", StructFieldTy::Nested("Inner".into())),
            ],
        ),
        (
            "Deep",
            vec![
                field("k", StructFieldTy::Scalar(ValueTy::U64)),
                field("o", StructFieldTy::Nested("Outer".into())),
            ],
        ),
    ]);
    let outer = &g["Outer"];
    // tag(1) + in(22) = 23B; the nested address leaf is in the leaves.
    assert_eq!(outer.fixed_size(), Some(23));
    let leaves = match &outer.layout {
        StructLayout::Fixed { leaves, .. } => leaves,
        StructLayout::Varlen { .. } => panic!("outer is fixed"),
    };
    let addr = leaves
        .iter()
        .find(|l| l.ty == ValueTy::Address)
        .expect("nested address leaf flattened");
    assert_eq!(addr.path, vec!["in", "addr"]);
    assert_eq!(addr.offset, 1 + 1);
    // Transitive: Deep.o.in.addr flattens under the joined path.
    let deep = &g["Deep"];
    let leaves = match &deep.layout {
        StructLayout::Fixed { leaves, .. } => leaves,
        StructLayout::Varlen { .. } => panic!("deep is fixed"),
    };
    let addr = leaves
        .iter()
        .find(|l| l.ty == ValueTy::Address)
        .expect("transitive address leaf flattened");
    assert_eq!(addr.path, vec!["o", "in", "addr"]);
    assert_eq!(addr.offset, 8 + 1 + 1);
    // The access path resolves to the same rebased leaf.
    match deep.lookup_path(&["o".into(), "in".into(), "addr".into()]) {
        Some(PathTarget::Leaf(l)) => {
            assert_eq!((l.offset, l.size, l.ty), (10, 21, ValueTy::Address));
        }
        other => panic!("expected leaf, got {other:?}"),
    }
}

#[test]
fn varlen_layout_frames_variables_and_keeps_fixed_offsets() {
    let g = resolve_all(vec![(
        "Token",
        vec![
            field("id", StructFieldTy::Scalar(ValueTy::U64)),
            field("name", StructFieldTy::Scalar(ValueTy::Bytes)),
            field("meta", StructFieldTy::Scalar(ValueTy::Bytes)),
        ],
    )]);
    let t = &g["Token"];
    assert!(t.is_fixed() == false);
    let StructLayout::Varlen { head, leaves, vars } = &t.layout else {
        panic!("expected varlen");
    };
    assert_eq!(*head, 8);
    assert_eq!(leaves.len(), 1);
    assert_eq!(vars.len(), 2);
    assert_eq!(vars[0].var_index, 0);
    assert_eq!(vars[1].var_index, 1);
    assert!(matches!(
        t.lookup_path(&["meta".into()]),
        Some(PathTarget::VarField { var_index: 1 })
    ));
}

#[test]
fn duplicate_field_identifies_the_struct_and_name() {
    let fields = vec![
        field("id", StructFieldTy::Scalar(ValueTy::U8)),
        field("id", StructFieldTy::Scalar(ValueTy::U16)),
    ];
    let error = resolve_struct_group(&[("Token".into(), fields)], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("struct 'Token' declares duplicate field 'id'"),
        "{error}"
    );
}

#[test]
fn existing_resolution_stack_detects_reentry() {
    let fields = [field("id", StructFieldTy::Scalar(ValueTy::U8))];
    let mut stack = vec!["Outer".into(), "Inner".into()];
    let error = resolve_struct("Outer", &fields, &HashMap::new(), &mut stack)
        .unwrap_err()
        .to_string();
    assert!(error.contains("Outer -> Inner -> Outer"), "{error}");
}

#[test]
fn missing_nested_type_stays_distinct_from_a_cycle() {
    let fields = vec![field("part", StructFieldTy::Nested("Missing".into()))];
    let error = resolve_struct_group(&[("Doc".into(), fields)], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("struct 'Doc' nests 'Missing', which is not a declared struct"),
        "{error}"
    );
}

#[test]
fn shape_errors_are_directed() {
    let empty = resolve_struct_group(&[("E".to_string(), vec![])], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(empty.contains("cannot be empty"), "{empty}");

    let rec = resolve_struct_group(
        &[(
            "A".to_string(),
            vec![field("a", StructFieldTy::Nested("A".into()))],
        )],
        &HashMap::new(),
    )
    .unwrap_err()
    .to_string();
    assert!(rec.contains("recursive"), "{rec}");

    let cycle = resolve_struct_group(
        &[
            (
                "A".to_string(),
                vec![field("b", StructFieldTy::Nested("B".into()))],
            ),
            (
                "B".to_string(),
                vec![field("a", StructFieldTy::Nested("A".into()))],
            ),
        ],
        &HashMap::new(),
    );
    assert!(cycle.is_err() && cycle.unwrap_err().to_string().contains("recursive"));

    let varlen_nest = resolve_struct_group(
        &[
            (
                "Token".to_string(),
                vec![
                    field("id", StructFieldTy::Scalar(ValueTy::U64)),
                    field("name", StructFieldTy::Scalar(ValueTy::Bytes)),
                ],
            ),
            (
                "Doc".to_string(),
                vec![field("t", StructFieldTy::Nested("Token".into()))],
            ),
        ],
        &HashMap::new(),
    );
    let e = varlen_nest.unwrap_err().to_string();
    assert!(e.contains("variable-length"), "{e}");

    let container = resolve_struct_group(
        &[(
            "Bad".to_string(),
            vec![field("items", StructFieldTy::Scalar(ValueTy::Compo))],
        )],
        &HashMap::new(),
    )
    .unwrap_err()
    .to_string();
    assert!(container.contains("no fixed wire width"), "{container}");
}

#[test]
fn forward_reference_resolves_in_dependency_order() {
    let g = resolve_all(vec![
        (
            "Rect",
            vec![field("a", StructFieldTy::Nested("Point".into()))],
        ),
        (
            "Point",
            vec![
                field("x", StructFieldTy::Scalar(ValueTy::U64)),
                field("y", StructFieldTy::Scalar(ValueTy::U64)),
            ],
        ),
    ]);
    assert_eq!(g["Rect"].fixed_size(), Some(16));
}

/// CHANGES C10/D14-a: a declaration over the packed-component cap is
/// rejected at the schema with the directed message (the runtime would
/// fault `OutOfCompoLen` on construction).
#[test]
fn field_count_over_128_is_rejected() {
    let fields: Vec<StructField> = (0..129)
        .map(|i| field(&format!("f{i}"), StructFieldTy::Scalar(ValueTy::U8)))
        .collect();
    let e = resolve_struct_group(&[("Big".to_string(), fields)], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(e.contains("declares 129 fields"), "{e}");
    assert!(e.contains("over the 128-field limit"), "{e}");
    assert!(e.contains("OutOfCompoLen"), "{e}");
}

/// The cap itself is admitted (128 fields of 1 byte = 128B, within the
/// width envelope too — this isolates the count gate from the width one).
#[test]
fn exactly_128_fields_resolve() {
    let fields: Vec<StructField> = (0..128)
        .map(|i| field(&format!("f{i}"), StructFieldTy::Scalar(ValueTy::U8)))
        .collect();
    let g = resolve_struct_group(&[("Max".to_string(), fields)], &HashMap::new()).unwrap();
    assert_eq!(g["Max"].fixed_size(), Some(128));
}

/// CHANGES C1/D2-a static half: a fixed-width total over the 255-byte
/// value-form envelope is a compile error. 13 address fields = 273B with
/// every field start still within the offset domain (last starts at 252),
/// so the message reports the end-crossing field.
#[test]
fn fixed_width_over_255_is_rejected() {
    let fields: Vec<StructField> = (0..13)
        .map(|i| field(&format!("f{i}"), StructFieldTy::Scalar(ValueTy::Address)))
        .collect();
    let e = resolve_struct_group(&[("Wide".to_string(), fields)], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(e.contains("fixed-width struct of 273 bytes"), "{e}");
    assert!(e.contains("field 'f12' at offset 252 ends at 273"), "{e}");
}

/// CHANGES C1/D2-a static half, offset facet: a field starting past the
/// offset domain is named in the directed message. 40 u64 fields = 320B;
/// field 32 starts at offset 256.
#[test]
fn field_offset_over_255_is_reported() {
    let fields: Vec<StructField> = (0..40)
        .map(|i| field(&format!("f{i}"), StructFieldTy::Scalar(ValueTy::U64)))
        .collect();
    let e = resolve_struct_group(&[("Off".to_string(), fields)], &HashMap::new())
        .unwrap_err()
        .to_string();
    assert!(e.contains("field 'f32' starts at offset 256"), "{e}");
}

/// CHANGES C1/D2-a note: a varlen head over the envelope gets the
/// zero-byte oversized-struct advisory — a warning, NOT a rejection
/// (the struct stays constructible; its frozen width loses every load
/// path). 13 address fields (head 273B, within the 128-field cap) plus
/// one `bytes` field.
#[test]
fn varlen_head_over_255_warns_but_resolves() {
    let mut fields: Vec<StructField> = (0..13)
        .map(|i| field(&format!("f{i}"), StructFieldTy::Scalar(ValueTy::Address)))
        .collect();
    fields.push(field("tail", StructFieldTy::Scalar(ValueTy::Bytes)));
    let (g, warnings) =
        resolve_struct_group_with_warnings(&[("Huge".to_string(), fields)], &HashMap::new())
            .unwrap();
    assert!(!g["Huge"].is_fixed());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("fixed head alone is 273 bytes"),
        "{}",
        warnings[0]
    );
    assert!(
        warnings[0].contains("constructible but not freezable"),
        "{}",
        warnings[0]
    );
}

/// A struct within both envelopes produces no warnings (the advisory is
/// quiet for the whole existing corpus).
#[test]
fn normal_structs_emit_no_schema_warnings() {
    let (_, warnings) = resolve_struct_group_with_warnings(
        &[(
            "Point".to_string(),
            vec![
                field("x", StructFieldTy::Scalar(ValueTy::U64)),
                field("y", StructFieldTy::Scalar(ValueTy::U64)),
            ],
        )],
        &HashMap::new(),
    )
    .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
}
