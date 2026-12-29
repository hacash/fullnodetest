//! Compare HVM faults with the exits of generated FitSH kernels.
//! Guest exit values belong to the kernel ABI. They never replace the
//! u16 diagnostic code in the VM, the receipt or the test lock.
use vm::rt::ItrErrCode;

#[derive(Debug, PartialEq, Eq)]
pub struct InterpFault {
    pub code: u16,
    pub msg: String,
}

pub fn parse_fault(e: &sys::Error) -> InterpFault {
    use ItrErrCode::*;
    // The generator's fault classes include two abort labels. Actual user
    // aborts pass the user's value to the guest, so compare it separately.
    const CLASSES: &[(ItrErrCode, u16)] = &[
        (OutOfStack, 32),
        (OutOfValueSize, 39),
        (OutOfCompoLen, 40),
        (StackError, 42),
        (HeapError, 44),
        (CastFail, 71),
        (CastParamFail, 72),
        (CastBeKeyFail, 73),
        (CastBeValueFail, 76),
        (CompoOpInvalid, 80),
        (CompoOpOverflow, 81),
        (CompoToSerialize, 82),
        (CompoOpNotMatch, 83),
        (CompoPackError, 84),
        (CompoNoFindItem, 85),
        (BytesHandle, 91),
        (Arithmetic, 90),
        (UserAbort, 150),
        (ThrowAbort, 151),
    ];
    let code = CLASSES
        .iter()
        .find(|(kind, _)| kind.sys_code() == e.code)
        .map_or(e.code, |(_, label)| *label);
    InterpFault {
        code,
        msg: e.msg.clone(),
    }
}
