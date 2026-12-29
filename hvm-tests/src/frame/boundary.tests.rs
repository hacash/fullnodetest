#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt::{IntentId, ValueTy, MAX_FUNC_PARAM_LEN};

    #[test]
    fn argument_limit_and_handles_at_both_boundaries() {
        let count = MAX_FUNC_PARAM_LEN + 1;
        let args = Tuple(TupleItem::new(vec![U8(1); count]).unwrap());
        let err = classify_call_args_len(count).unwrap_err();
        assert_eq!(
            check_func_argv(&args).unwrap_err().to_string(),
            err.to_string()
        );
        assert_eq!(
            check_vm_boundary_argv(&args).unwrap_err().to_string(),
            err.to_string()
        );
        let handle = Value::handle(IntentId(1));
        check_func_argv(&handle).unwrap();
        check_func_retv(&handle).unwrap();
        assert_eq!(
            check_vm_boundary_argv(&handle).unwrap_err().0,
            ItrErrCode::CastBeFnArgvFail
        );
        let err = check_vm_boundary_retv(&handle).unwrap_err();
        assert_eq!(err.0, ItrErrCode::CastBeFnRetvFail);
        assert!(err.1.contains("return type Handle is not supported"));
    }

    #[test]
    fn tuple_coercion_publishes_only_after_all_items_pass() {
        let types =
            FuncArgvTypes::from_types(Some(ValueTy::U8), vec![ValueTy::U16, ValueTy::U8]).unwrap();
        let mut args = Tuple(TupleItem::new(vec![U8(1), U16(256)]).unwrap());
        let before = args.clone();
        assert_eq!(
            check_params(&types, &mut args, &crate::test_address_policy())
                .unwrap_err()
                .0,
            ItrErrCode::CallArgvTypeFail
        );
        assert_eq!(args, before);
        let mut result = U16(42);
        check_output(&types, &mut result, &crate::test_address_policy()).unwrap();
        assert_eq!(result, U8(42));
    }

    #[test]
    fn payload_size_has_priority_over_container_count() {
        let mut cap = SpaceCap::new(0);
        cap.tuple_length = 1;
        let args = Tuple(TupleItem::new(vec![U8(1), Bytes(vec![0; cap.value_size + 1])]).unwrap());
        assert_eq!(
            check_caps(&args, &cap).unwrap_err().0,
            ItrErrCode::OutOfValueSize
        );
        cap.value_size += 1;
        assert_eq!(
            check_caps(&args, &cap).unwrap_err().0,
            ItrErrCode::OutOfCompoLen
        );
    }
}
