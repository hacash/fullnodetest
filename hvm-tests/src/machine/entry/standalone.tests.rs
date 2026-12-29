#[cfg(all(test, feature = "builtin"))]
impl<'a> VmEntry<'a> {
    pub(crate) fn fixture(
        ledger: &'a mut dyn Ledger,
        gas: base::Gas<'a>,
        bridge: &'a crate::HostTable,
        runtime: &'a mut super::Runtime,
        kind: EntryKind,
    ) -> Self {
        use std::sync::LazyLock;
        static CAP: LazyLock<crate::rt::SpaceCap> = LazyLock::new(|| crate::rt::SpaceCap::new(0));
        static GAS: LazyLock<crate::gas::GasExtra> = LazyLock::new(Default::default);
        static TABLE: LazyLock<crate::rt::GasTable> = LazyLock::new(|| crate::rt::GasTable::new(0));
        let mut entry = Self::transaction(
            ledger,
            gas,
            bridge,
            &CAP,
            &GAS,
            &TABLE,
            runtime,
            &crate::backend::builtin_drive,
        );
        entry.height = 100;
        entry.kind = kind;
        if kind == EntryKind::Abst {
            entry.context = entry
                .ledger()
                .env()
                .address_policy
                .account_address([0; Address::SIZE]);
            entry.lib_table = Arc::from([]);
        }
        entry
    }
}
