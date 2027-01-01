//! Mount a register machine without linking a contract module. Its action,
//! nested AST branches and standard transfers must use the same transaction state.
use super::{acc, addr_of, balance, build_tx, flow_ctx};
use base::{types::TxProtocol, AccountOperation, ActOut, Gas, Ledger, TxExtension};
use field::{AddrOrPtr, Amount, Uint1};
use sys::{Error, ErrorKind, Rerr, Ret};

#[action_derive::action(kind = 0x1801, tx_min = 3, scope = AST)]
pub struct Add {
    pub operand: Uint1,
}

#[derive(Default)]
pub struct Registers {
    value: u8,
    saved: Vec<u8>,
    settled: Vec<u8>,
}

protocol::compose_actions! {
    groups: [protocol::action_sets::Transfers, protocol::action_sets::Ast],
    enum: RegisterAction,
    tx_ext: Registers,
    exec_params: protocol::exec::exec_params,
    items: {
        action Add scope = AST extended = run_add,
    },
}

fn run_add(a: &Add, _: &mut dyn Ledger, mut gas: Gas<'_>, ext: &mut Registers) -> Ret<ActOut> {
    gas.charge(1)?;
    ext.value = ext.value.wrapping_add(a.operand.uint());
    if ext.value == 255 {
        return Err(Error::revert("reserved register value"));
    }
    Ok(ActOut {
        gas: 0,
        ret: vec![ext.value],
        op: None,
    })
}

impl TxExtension for Registers {
    fn on_account_op(
        &mut self,
        ledger: &mut dyn Ledger,
        _: Gas<'_>,
        op: &AccountOperation,
    ) -> Rerr {
        let AccountOperation::Transfer(t) = op;
        assert!(ledger.env().address_policy.is_signer(&t.from));
        self.value += 1;
        Ok(())
    }
    fn begin_scope(&mut self) -> Rerr {
        self.saved.push(self.value);
        Ok(())
    }
    fn end_scope(&mut self, exit: Result<(), ErrorKind>) -> Rerr {
        let before = self.saved.pop().unwrap();
        if exit == Err(ErrorKind::Revert) {
            self.value = before;
        }
        Ok(())
    }
    fn after_actions(&mut self, _: &mut dyn Ledger, _: Gas<'_>) -> Rerr {
        if self.value == 254 {
            return Err(Error::revert("register finalization failed"));
        }
        self.settled.push(self.value);
        Ok(())
    }
}

#[test]
fn transaction_hardens_uncaught_action_ast_and_finalization_rejections() {
    let signer = acc(1);
    let main = addr_of(&signer);
    let add = |n: u8| RegisterAction::Add(Add::new(Uint1::from(n)));
    let select = RegisterAction::AstSelect(AstSelect {
        exe_min: 1,
        exe_max: 1,
        actions: vec![add(255)],
    });
    for (action, message) in [
        (add(255), "reserved register value"),
        (
            select,
            "action ast select must succeed at least 1 but only 0",
        ),
        (add(254), "register finalization failed"),
    ] {
        let tx = build_tx(3, &main, Amount::zhu(2), 99, vec![action], &[&signer]);
        let mut ctx = flow_ctx(&main, 1_000_000_000);
        ctx.env.tx.addrs = tx.addrs();
        ctx.env.tx.fee = tx.fee().clone();
        ctx.sign = Some(field::Sign::default());
        let mut ext = Registers::default();
        let error =
            protocol::exec::execute_standard(&tx, &mut ctx.session_with(&mut ext)).unwrap_err();
        assert_eq!(error, Error::fault(message));
    }
}

#[test]
fn signed_tx_reuses_the_statically_bound_extension() {
    let signer = acc(1);
    let (main, to) = (addr_of(&signer), addr_of(&acc(2)));
    let add = |n: u8| RegisterAction::Add(Add::new(Uint1::from(n)));
    let select = RegisterAction::AstSelect(AstSelect {
        exe_min: 1,
        exe_max: 1,
        actions: vec![add(253), add(4)],
    });
    let transfer = RegisterAction::TransferHacTo(protocol::TransferHacTo::new(
        AddrOrPtr::Addr(to),
        Amount::zhu(1),
    ));
    let tx = build_tx(
        3,
        &main,
        Amount::zhu(2),
        99,
        vec![add(2), select, transfer],
        &[&signer],
    );
    let mut ctx = flow_ctx(&main, 1_000_000_000);
    ctx.env.tx.addrs = tx.addrs();
    ctx.env.tx.fee = tx.fee().clone();
    ctx.sign = Some(field::Sign::default());
    let mut ext = Registers::default();
    protocol::exec::execute_standard(&tx, &mut ctx.session_with(&mut ext)).unwrap();
    assert_eq!(ext.settled, [7]);
    assert!(ext.saved.is_empty());
    assert_eq!(balance(&mut ctx, &to), Amount::zhu(1));
}
