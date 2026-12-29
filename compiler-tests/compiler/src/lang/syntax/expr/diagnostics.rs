use super::super::diagnostics::{reject, syntax};
use super::*;

fn field(kind: FieldBaseKind, base: Box<FitIR>) -> IRNodeFieldRead {
    IRNodeFieldRead {
        span: None,
        path: vec![],
        read: push_num(0),
        base,
        base_kind: kind,
        off: 0,
        len: 1,
        leaf: ValueTy::U8,
        is_var: false,
        l1: L1Ty::Scalar(ValueTy::U8),
    }
}

#[test]
fn reject_malformed_field_write_ir() {
    let mut p = syntax("", &crate::test_address_policy());
    let bad = Token::Partition('?');
    reject(
        p.assign_item(push_num(1), push_num(0), push_num(0), bad.clone()),
        "assign statement format invalid",
    );
    for kind in [
        FieldBaseKind::Slot(0),
        FieldBaseKind::RefItem(0),
        FieldBaseKind::RefNested { ref_idx: 0 },
        FieldBaseKind::ItemGet,
    ] {
        let base = crate::ir::boxed(IRNodeDouble {
            hrtv: true,
            inst: Bytecode::ITEMGET,
            subx: push_local_get(0, String::new()),
            suby: push_num(0),
        });
        reject(
            p.assign_field(field(kind, base), push_num(0), bad.clone()),
            "assign statement format invalid",
        );
    }
    reject(
        p.assign_field(
            field(FieldBaseKind::ItemGet, push_num(0)),
            push_num(0),
            Token::Keyword(KwTy::Assign),
        ),
        "needs a variable or container item receiver",
    );
}

#[test]
fn reject_inconsistent_varlen_ir() {
    let mut p = syntax("", &crate::test_address_policy());
    let schema = StructSchema {
        name: "S".into(),
        fields: vec![],
        layout: StructLayout::Fixed {
            size: 0,
            leaves: vec![],
        },
        nested: vec![],
    };
    reject(
        p.build_var_field_read(push_num(1), &schema, 0),
        "varlen field read on a fixed schema",
    );
    reject(
        syntax("{", &crate::test_address_policy()).parse_struct_construction(
            std::rc::Rc::new(schema.clone()),
            &crate::test_address_policy(),
        ),
        "struct construction format invalid: missing",
    );
    for kind in [FieldBaseKind::Opaque, FieldBaseKind::Slot(0)] {
        let mut f = field(kind, push_num(0));
        f.is_var = true;
        f.leaf = ValueTy::Bytes;
        f.l1 = L1Ty::Scalar(ValueTy::Bytes);
        let expected = if matches!(f.base_kind, FieldBaseKind::Opaque) {
            "field assignment needs a variable receiver"
        } else {
            "field write must match the field's type exactly"
        };
        let value = if matches!(kind, FieldBaseKind::Opaque) {
            push_bytes(&[0]).unwrap()
        } else {
            push_num(1)
        };
        reject(
            p.assign_field(f, value, Token::Keyword(KwTy::Assign)),
            expected,
        );
    }
    let mut incomplete = schema;
    incomplete.fields.push(StructField {
        name: "child".into(),
        ty: StructFieldTy::Nested("Missing".into()),
    });
    reject(
        p.ref_struct_field_read(push_num(0), std::rc::Rc::new(incomplete), "child".into()),
        "unknown nested struct 'Missing'",
    );
}
