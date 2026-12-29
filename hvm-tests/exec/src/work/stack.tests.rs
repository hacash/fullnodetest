#[cfg(test)]
mod tests {
    use super::*;
    use Value::U8;

    #[test]
    fn dupn_exact_fit_preserves_tail_order() {
        let mut frame = Work::new(vec![U8(1), U8(2), U8(3)], 5, 0);
        frame.dupn(2).unwrap();
        assert_eq!(frame.operands(), &[U8(1), U8(2), U8(3), U8(2), U8(3)]);
        assert_eq!(frame.available().0, 0);
    }

    #[test]
    fn dupn_root_capacity_is_inclusive() {
        let cap = vmwire::rt::SpaceCap::new(0).stack_slot;
        let mut frame = Work::new(vec![U8(1); cap - 2], cap, 0);
        frame.dupn(2).unwrap();
        assert_eq!(frame.operands().len(), cap);
        assert_eq!(frame.dupn(2).unwrap_err().0, ItrErrCode::OutOfStack);
        assert_eq!(frame.operands().len(), cap);
    }

    #[test]
    fn dupn_respects_inherited_capacity_without_partial_copies() {
        let items = vec![U8(1), U8(2)];
        for remaining in [0, 1] {
            let parent = Work::new(vec![Value::Nil; 4 - remaining], 6, 0);
            let mut child = Work::new(items.clone(), parent.available().0, 0);
            assert_eq!(child.dupn(2).unwrap_err().0, ItrErrCode::OutOfStack);
            assert_eq!(child.operands(), items.as_slice());
        }
    }

    #[test]
    fn dupn_checks_inputs_before_capacity() {
        let mut frame = Work::new(vec![U8(1), U8(2)], 2, 0);
        for n in [0, 1, 3, u8::MAX] {
            assert_eq!(frame.dupn(n).unwrap_err().0, ItrErrCode::StackError);
            assert_eq!(frame.operands(), &[U8(1), U8(2)]);
        }
    }
}
