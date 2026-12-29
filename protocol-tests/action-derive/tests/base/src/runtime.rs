//! THE admission function (spec 8.2 checks 1-4; check 5, the exec-source
//! set/restore, wraps the dispatch call and is emitted by the macros).
//!
//! `base::runtime::Dispatcher::admit(ctx, scope, min_tx_type, required_flags,
//! &req_sign_addrs, from) -> Ret<()>`. Gas is NOT charged here.

use super::{codes, ActScope, Address, ExecFrom, Ledger, Ret};

pub struct Dispatcher;

impl Dispatcher {
    pub fn admit(
        ctx: &mut dyn Ledger,
        scope: ActScope,
        min_tx_type: u8,
        required_flags: u64,
        req_sign_addrs: &[Address],
        from: ExecFrom,
    ) -> Ret<()> {
        if !scope.allows(from) {
            return Err(sys::errc(
                codes::INVALID_FORMAT,
                format!("action scope does not allow {}", from.name()),
            ));
        }
        if ctx.env().tx.ty < min_tx_type {
            return Err(sys::errc(
                codes::INVALID_FORMAT,
                format!(
                    "action requires tx type >= {} but got {}",
                    min_tx_type,
                    ctx.env().tx.ty
                ),
            ));
        }
        let need = required_flags;
        if need & !ctx.env().flags.0 != 0 {
            return Err(sys::errc(
                codes::INVALID_FORMAT,
                format!("action not activated (flags need {need:#x})"),
            ));
        }
        let mut seen: Vec<Address> = Vec::new();
        for addr in req_sign_addrs {
            if seen.contains(addr) {
                continue;
            }
            seen.push(*addr);
            if ctx.is_signer(addr) {
                ctx.check_sign(addr)?;
            }
        }
        Ok(())
    }

    pub fn with_admission<R>(
        ctx: &mut dyn Ledger,
        scope: ActScope,
        min: u8,
        flags: u64,
        signers: &[Address],
        from: ExecFrom,
        execute: impl FnOnce(&mut dyn Ledger) -> Ret<R>,
    ) -> Ret<R> {
        Self::admit(ctx, scope, min, flags, signers, from)?;
        let guard = ExecFromGuard::enter(ctx, from);
        execute(guard.ctx)
    }
}

/// Exec-origin RAII guard (real base: restore even on error).
pub struct ExecFromGuard<'a> {
    ctx: &'a mut dyn Ledger,
    prev: ExecFrom,
}

impl<'a> ExecFromGuard<'a> {
    pub fn enter(ctx: &'a mut dyn Ledger, from: ExecFrom) -> Self {
        let prev = ctx.exec_from();
        ctx.set_exec_from(from);
        ExecFromGuard { ctx, prev }
    }
}

impl Drop for ExecFromGuard<'_> {
    fn drop(&mut self) {
        self.ctx.set_exec_from(self.prev);
    }
}
