use crate::context::TestContext;
use crate::{AccountOperation, Gas, Ledger, TxExtension};
use sys::{Error, ErrorKind, Rerr, Ret};

#[derive(Default)]
struct Probe {
    depth: usize,
    exits: Vec<(usize, Result<(), ErrorKind>)>,
    fail: Option<ErrorKind>,
}

impl TxExtension for Probe {
    fn on_account_op(&mut self, _: &mut dyn Ledger, _: Gas<'_>, _: &AccountOperation) -> Rerr {
        Ok(())
    }
    fn begin_scope(&mut self) -> Rerr {
        self.depth += 1;
        Ok(())
    }
    fn end_scope(&mut self, exit: Result<(), ErrorKind>) -> Rerr {
        self.exits.push((self.depth, exit));
        self.depth -= 1;
        match self.fail {
            Some(kind) => Err(Error::new(kind, "closing extension")),
            None => Ok(()),
        }
    }
    fn after_actions(&mut self, _: &mut dyn Ledger, _: Gas<'_>) -> Rerr {
        Ok(())
    }
}

#[test]
fn ast_pairs_nested_scopes_and_preserves_charges() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut ext = Probe::default();
    let mut s = ctx.session_with(&mut ext);
    s.gas().charge(10).unwrap();
    s.gas().rebate(4).unwrap();
    let r: Rerr = s.run_ast(|s| {
        s.run_ast(|s| {
            s.ledger_mut().layer().set(b"child", vec![1]);
            s.ledger_mut().emit_log("test", &[1]);
            s.gas().charge(20)?;
            s.gas().rebate(2)?;
            Ok(())
        })?;
        assert_eq!(s.ledger_mut().layer().get(b"child")?, Some(vec![1]));
        Err(Error::revert("outer"))
    });
    assert!(r.unwrap_err().is_revert());
    assert_eq!(s.ledger_mut().layer().get(b"child").unwrap(), None);
    assert!(s.ledger().logs().is_empty());
    assert_eq!(ctx.gas.used(), 30);
    assert_eq!(ctx.gas.rebated(), 4);
    assert_eq!(ext.exits, [(2, Ok(())), (1, Err(ErrorKind::Revert))]);
    assert_eq!(ext.depth, 0);
}

#[test]
fn ast_fault_discards_ledger_but_preserves_meter() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut ext = Probe::default();
    let r: Rerr = ctx.session_with(&mut ext).run_ast(|s| {
        s.ledger_mut().layer().set(b"test", vec![1]);
        s.gas().charge(8)?;
        s.gas().rebate(3)?;
        Err(Error::fault("test"))
    });
    assert!(r.unwrap_err().is_fault());
    assert_eq!(ctx.layer().get(b"test").unwrap(), None);
    assert_eq!((ctx.gas.used(), ctx.gas.rebated()), (8, 3));
    assert_eq!(ext.exits, [(1, Err(ErrorKind::Fault))]);
}

#[test]
fn late_revert_must_abort_whole_transaction() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut ext = Probe {
        fail: Some(ErrorKind::Revert),
        ..Probe::default()
    };
    let r = ctx.session_with(&mut ext).run_ast(|s| {
        s.ledger_mut().layer().set(b"child", vec![1]);
        Ok(1)
    });
    assert_eq!(ctx.layer().get(b"child").unwrap(), Some(vec![1]));
    assert!(
        r.unwrap_err().is_fault(),
        "a committed branch must not be swallowed by select"
    );
    assert_eq!(ext.exits, [(1, Ok(()))]);
}

#[test]
fn close_failure_merges_with_original_revert() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut ext = Probe {
        fail: Some(ErrorKind::Fault),
        ..Probe::default()
    };
    let r: Ret<()> = ctx.session_with(&mut ext).run_ast(|s| {
        s.gas().rebate(7)?;
        Err(Error::revert("inner"))
    });
    let error = r.unwrap_err();
    assert!(error.is_fault());
    assert!(error.msg.contains("closing extension") && error.msg.contains("inner"));
    assert_eq!(ctx.gas.rebated(), 0);
}

#[test]
fn empty_extension_is_zero_sized_and_commits_successful_child() {
    assert_eq!(std::mem::size_of::<()>(), 0);
    let mut ctx = TestContext::new(crate::test_policy());
    let r = ctx.session().run_ast(|s| {
        s.ledger_mut().layer().set(b"child", vec![7]);
        Ok(7)
    });
    assert_eq!(r.unwrap(), 7);
    assert_eq!(ctx.layer().get(b"child").unwrap(), Some(vec![7]));
}
