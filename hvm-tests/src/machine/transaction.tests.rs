
#[cfg(test)]
impl HvmTx {
    #[cfg(all(test, feature = "builtin"))]
    pub(super) fn is_cold(&self) -> bool {
        self.vm.is_none()
    }
}
