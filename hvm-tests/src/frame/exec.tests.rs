#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt::callsite;
    use field::Address;

    fn caddr(n: u8) -> ContractAddress {
        let mut raw = [0u8; Address::SIZE];
        raw[0] = 1u8;
        raw[1] = n;
        ContractAddress::from_addr(Address::from(raw), &crate::test_address_policy()).unwrap()
    }

    /// Root/exec shapes and the call-depth gate.
    #[test]
    fn exec_ctx_depth_gate() {
        let cap = SpaceCap::new(0);
        assert_eq!(cap.call_depth, 32);
        let root = EntryKind::Main.root_exec();
        assert!(root.is_outer_entry());
        assert_eq!(root.call_depth, 0);
        assert!(root.ensure_call_depth(&cap).is_ok());
        let next = root.enter_call(callsite::EffectMode::View, &cap).unwrap();
        assert_eq!(next.call_depth, 1);
        assert!(!next.is_outer_entry());
        // The Abst root starts at depth 1 (old ExecCtx::abst).
        assert_eq!(EntryKind::Abst.root_exec().call_depth, 1);

        let deep = ExecCtx::new(EntryKind::Main, callsite::EffectMode::Edit, 32);
        assert!(deep.ensure_call_depth(&cap).is_err());
    }

    /// Bindings: root keeps no contract; contract() pins the context to the
    /// `this` contract; next_after_call switches only the asked axes.
    #[test]
    fn bindings_shapes() {
        let a = caddr(1);
        let b = caddr(2);
        let libs: Arc<[Address]> = Arc::from(vec![Address::from([0u8; 21])]);
        let root = FrameBindings::root(a.to_addr(), libs.clone());
        assert!(root.this_contract.is_none() && root.code_contract.is_none());
        assert_eq!(root.context_addr, a.to_addr());

        let bound = FrameBindings::contract(a, b, libs.clone());
        assert_eq!(bound.this_contract, Some(a));
        assert_eq!(bound.code_contract, Some(b));
        assert_eq!(bound.context_addr, a.to_addr(), "context follows this");

        // A non-switching call keeps this/context, swaps the code owner.
        let next = bound.next_after_call(false, caddr(3), caddr(4), libs);
        assert_eq!(next.this_contract, Some(a));
        assert_eq!(next.code_contract, Some(caddr(4)));
        assert_eq!(next.context_addr, a.to_addr());
        // A switching call rebinds everything to the anchor.
        let switched = bound.next_after_call(true, caddr(5), caddr(6), Arc::from([]));
        assert_eq!(switched.this_contract, Some(caddr(5)));
        assert_eq!(switched.code_contract, Some(caddr(6)));
        assert_eq!(switched.context_addr, caddr(5).to_addr());
    }
}
