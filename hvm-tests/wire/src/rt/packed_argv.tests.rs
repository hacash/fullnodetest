#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt::value::{CompoItem, TupleItem};
    use std::collections::VecDeque;

    fn list(items: Vec<Value>) -> Value {
        let c = CompoItem::new_list();
        c.with_list_mut(|l| {
            *l = VecDeque::from(items);
            Ok(())
        })
        .unwrap();
        Value::Compo(c)
    }

    #[test]
    fn packed_payload_bytes_scalars_and_patches_list() {
        assert_eq!(packed_payload_bytes(&Value::Nil), 0);
        assert_eq!(packed_payload_bytes(&Value::Bool(true)), 1);
        assert_eq!(packed_payload_bytes(&Value::U8(1)), 1);
        assert_eq!(packed_payload_bytes(&Value::U16(1)), 2);
        assert_eq!(packed_payload_bytes(&Value::U32(1)), 4);
        assert_eq!(packed_payload_bytes(&Value::U64(1)), 8);
        assert_eq!(packed_payload_bytes(&Value::U128(1)), 16);
        assert_eq!(packed_payload_bytes(&Value::bytes(vec![1, 2, 3])), 3);
        assert_eq!(
            packed_payload_bytes(&Value::Address(field::Address::from([0u8; 21]))),
            21
        );
        let argv = list(vec![Value::U8(0), Value::U8(1), Value::U8(1)]);
        assert_eq!(packed_payload_bytes(&argv), 3);
        assert_eq!(packed_item_count(&argv), 3);
        assert_eq!(packed_item_count(&Value::U8(1)), 1);
        let tup = Value::Tuple(TupleItem::new(vec![Value::U8(1), Value::U16(2)]).unwrap());
        assert_eq!(packed_payload_bytes(&tup), 3);
        assert_eq!(packed_item_count(&tup), 2);
        let nils = list(vec![Value::Nil, Value::Nil, Value::Nil]);
        assert_eq!(packed_payload_bytes(&nils), 0);
        assert_eq!(packed_item_count(&nils), 3);
    }
}
