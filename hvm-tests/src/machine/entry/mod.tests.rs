
#[cfg(test)]
impl VmEntry<'_> {
    /// Test-only: move the entry's root context address (the abst faces
    /// bind per call; the raw faces use this).
    #[cfg(all(test, feature = "builtin"))]
    pub(crate) fn context_override_for_test(&mut self, addr: Address) {
        self.context = addr;
    }
}
