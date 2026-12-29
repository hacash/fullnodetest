#[cfg(test)]
mod tests;

#[cfg(test)]
impl IntentRuntime {
    #[cfg(test)]
    pub(crate) fn create_ignoring_kind_uniqueness(
        &mut self,
        owner: ContractAddress,
        kind: Vec<u8>,
    ) -> VmrtRes<usize> {
        self.insert_entry(owner, kind)
    }
}
