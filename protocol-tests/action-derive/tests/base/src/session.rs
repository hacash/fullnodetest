//! Mock execution session for the shared production admission/AST code.
use super::{GasMeter, Ledger, Ret};

pub trait TxExtension {
    fn on_account_op(&mut self, _: &mut dyn Ledger, _: (), _: &()) -> Ret<()> {
        Ok(())
    }
}
impl TxExtension for () {}

pub struct ExecSession<'s, E: TxExtension> {
    ledger: &'s mut dyn Ledger,
    ext: &'s mut E,
    meter: &'s mut GasMeter,
}

impl<'s, E: TxExtension> ExecSession<'s, E> {
    pub fn new(ledger: &'s mut dyn Ledger, meter: &'s mut GasMeter, ext: &'s mut E) -> Self {
        ExecSession { ledger, meter, ext }
    }

    pub fn gas(&mut self) -> &mut GasMeter {
        self.meter
    }
    pub fn split(&mut self) -> (&mut dyn Ledger, (), &mut E) {
        (self.ledger, (), self.ext)
    }

    pub fn ledger(&self) -> &dyn Ledger {
        self.ledger
    }

    pub fn ledger_mut(&mut self) -> &mut dyn Ledger {
        self.ledger
    }

    /// AST child rule: open a state chunk, run `f`, commit on Ok and discard
    /// on Err. Faults are not swallowed here (AstSelect skips reverts only).
    /// The real session also snapshots/restores extension state and the gas
    /// rebate counter on revert.
    pub fn run_ast<T>(&mut self, f: impl FnOnce(&mut Self) -> Ret<T>) -> Ret<T> {
        self.ledger.begin_ast()?;
        let result = f(self);
        let commit = result.is_ok();
        if let Err(end) = self.ledger.end_ast(commit) {
            return match result {
                Ok(_) => Err(end),
                Err(e) => Err(sys::Error::new(e.kind.merge_upgrade(end.kind), e.msg)),
            };
        }
        result
    }
}
