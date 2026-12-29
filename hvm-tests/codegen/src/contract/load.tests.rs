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
        assert!(Arc::ptr_eq(ready, &executing));
        assert_eq!(executing.as_slice(), [0x24, 0x30, 0x42, 0xef]);
    }
}
