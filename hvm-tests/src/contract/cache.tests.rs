#[cfg(all(test, feature = "builtin"))]
impl ContractCache {
    pub(crate) fn contains_key(&self, addr: &ContractAddress) -> bool {
        self.entries.contains_key(addr)
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
