#[cfg(test)]
mod tests {
    use super::*;
    use vmwire::rt::{Bytecode::*, CodeType, ValueTy};

    #[test]
    fn frame_ir_cache_cannot_supply_a_missing_argument() {
        let policy = crate::test_address_policy();
        let limits = (&SpaceCap::new(0), &GasExtra::default());
        let function = FnObj::plain(CodeType::IRNode, vec![POP as u8, END as u8], 0, None);
        let prepare = |param| {
            Frame::prepare(
                None,
                ExecCtx::main(),
                FrameBindings::default(),
                &function,
                None,
                param,
                limits,
                &policy,
            )
        };
        let frame = prepare(Some(Value::Nil)).unwrap();
        assert_eq!(frame.work.operands(), &[Value::Nil]);
        assert_eq!(prepare(None).err().unwrap().0, ItrErrCode::StackError);
    }

    #[test]
    fn splice_checks_the_shared_height_and_retains_the_work_area() {
        let policy = crate::test_address_policy();
        let cap = SpaceCap::new(0);
        let gas = GasExtra::default();
        let root = FnObj::plain(CodeType::IRNode, vec![END as u8], 0, None);
        let mut frame = Frame::prepare(
            None,
            ExecCtx::main(),
            FrameBindings::default(),
            &root,
            None,
            None,
            (&cap, &gas),
            &policy,
        )
        .unwrap();
        frame.work.push(Value::U64(2)).unwrap();
        frame.work.push(Value::U8(7)).unwrap();
        frame.work.local_alloc(1).unwrap();
        frame.work.local_save(0, Value::U8(9)).unwrap();
        frame.work.pc = 1;

        // This synthetic target needs two existing operands. Its successful
        // handover must never qualify the target for ordinary deployment.
        let target = FnObj::plain(
            CodeType::IRNode,
            vec![IRBYTECODE as u8, 0, 2, ADD as u8, RET as u8],
            0,
            Some(FuncArgvTypes::from_types(None, vec![ValueTy::U64]).unwrap()),
        );
        let next = frame.exec.enter_call(frame.exec.effect, &cap).unwrap();
        frame
            .prepare_splice(
                next,
                FrameBindings::default(),
                &target,
                [1; 4],
                &cap,
                &gas,
                &policy,
            )
            .unwrap();
        assert_eq!(frame.work.operands(), &[Value::U64(2), Value::U64(7)]);
        assert_eq!(frame.work.locals(), &[Value::U8(9)]);
        assert_eq!(frame.work.pc, 0);
        assert_eq!(frame.exec.call_depth, 1);
        assert_eq!(&**frame.code, &[ADD as u8, RET as u8]);
        assert_eq!(
            frame.ir_format_fee_pending,
            gas.ir_format_bytes(target.codes.len())
        );
        assert!(target
            .exec_bytecodes_with_entry(VerifyEntryStack::Argv)
            .is_err());
    }
}
