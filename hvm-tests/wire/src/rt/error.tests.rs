#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_full_width_codes_origins_and_error_classes() {
        assert_eq!(std::mem::size_of::<ItrErrCode>(), 2);
        assert_eq!(ItrErrCode::default().sys_code(), 999);
        assert_eq!(ItrErrCode::ContractError.sys_code(), 101);
        assert_eq!(ItrErrCode::CodeError.sys_code(), 201);
        assert_eq!(ItrErrCode::InstInvalid.sys_code(), 221);
        assert_eq!(ItrErrCode::CallNotExist.sys_code(), 321);
        for (code, origin, revert, fatal) in [
            (ItrErrCode::IntentDuplicateKey, VM_OTHER, false, false),
            (ItrErrCode::CalcEngineMismatch, VM_OTHER, false, false),
            (ItrErrCode::ActCallRevert, VM_OTHER, true, false),
            (ItrErrCode::ThrowAbort, VM_OTHER, false, false),
            (
                ItrErrCode::StateReadFailed,
                sys::origin::STORAGE_READ,
                false,
                true,
            ),
            (
                ItrErrCode::StateDecodeFailed,
                sys::origin::STORAGE_DECODE,
                false,
                true,
            ),
        ] {
            let error = Error::from(ItrErr::new(code, "test"));
            assert_eq!(error.code, code.sys_code());
            assert_eq!(error.origin, origin);
            assert_eq!(error.is_revert(), revert);
            assert_eq!(error.is_fatal(), fatal);
            assert!(error.value.is_none());
        }
    }

    #[test]
    fn rethrow_preserves_the_protocol_origin_and_vm_code() {
        let e = from_itr(401, sys::diagnostic::origin::OUT_OF_GAS, "host");
        assert_eq!(e.code, 401);
        assert!(e.is(sys::diagnostic::codes::OUT_OF_GAS));
        assert_eq!(e.class(), Some("out_of_gas"));
    }

    #[test]
    fn host_errors_map_to_the_interpreter_classes() {
        assert_eq!(ItrErrCode::ActCallRevert.sys_code(), 1);
        for (code, origin, expected) in [
            (1, VM_OTHER, ItrErrCode::ActCallRevert),
            (605, VM_OTHER, ItrErrCode::ActCallError),
            (604, VM_OTHER, ItrErrCode::ActCallError),
            (u16::MAX, VM_OTHER, ItrErrCode::ActCallError),
            (581, sys::origin::STORAGE_READ, ItrErrCode::StateReadFailed),
            (
                582,
                sys::origin::STORAGE_DECODE,
                ItrErrCode::StateDecodeFailed,
            ),
        ] {
            let e = from_itr(code, origin, "host");
            assert_eq!(e.code, code);
            assert_eq!(e.msg, "host");
            assert_eq!(to_itr_code(&e), expected);
        }
    }
}
