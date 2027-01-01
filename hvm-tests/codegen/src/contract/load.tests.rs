#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_seeds_the_cache_during_admission() {
        let pkg = CodePkg {
            conf: CodeType::IRNode as u8,
            data: vec![0x30, 0x24, 0xef],
        };
        let function =
            FnObj::<()>::prepare(0, pkg.clone(), None, &SpaceCap::new(0), &mut |_, _| Ok(()))
                .unwrap();
        assert_eq!(function.codes.as_slice(), pkg.data);
        let ready = function
            .compiled
            .get()
            .expect("admitted IR is already compiled");
        let executing = function.exec_bytecodes().unwrap();
        assert!(Arc::ptr_eq(&ready.bytes, &executing));
        assert_eq!(executing.as_slice(), [0x24, 0x30, 0x42, 0xef]);
    }

    #[test]
    fn cached_code_does_not_authorize_a_different_entry() {
        use vmwire::rt::verify::VerifyEntryStack::{Argv, Empty, Shared};

        let one = FnObj::<()>::plain(CodeType::IRNode, vec![0x42, 0xef], 0, None);
        let first = one.exec_bytecodes_with_entry(Argv).unwrap();
        assert_eq!(first.as_slice(), [0x42, 0xef]);
        assert!(one.exec_bytecodes_with_entry(Empty).is_err());
        assert!(Arc::ptr_eq(
            &first,
            &one.exec_bytecodes_with_entry(Argv).unwrap()
        ));

        let two = FnObj::<()>::plain(CodeType::IRNode, vec![0x42, 0x42, 0xef], 0, None);
        let shared = two.exec_bytecodes_with_entry(Shared(2)).unwrap();
        assert_eq!(shared.as_slice(), [0x42, 0x42, 0xef]);
        assert!(two.exec_bytecodes_with_entry(Argv).is_err());
        assert!(two.exec_bytecodes().is_err());
        assert_eq!(two.exec_bytecodes_with_entry(Shared(2)).unwrap(), shared);

        let no_args = FnObj::<()>::plain(CodeType::IRNode, vec![0xef], 0, None);
        assert!(no_args.exec_bytecodes_with_entry(Shared(0)).is_err());
        assert!(no_args.exec_bytecodes_with_entry(Empty).is_ok());
        assert!(no_args.exec_bytecodes_with_entry(Shared(0)).is_err());
    }
}
