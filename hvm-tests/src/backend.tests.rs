#[cfg(all(test, feature = "builtin"))]
mod tests;

#[cfg(all(test, feature = "builtin"))]
pub(crate) fn builtin_drive(entry: &mut VmEntry<'_>, program: Program<'_>) -> VmrtRes<Value> {
    let policy = entry.ledger().env().address_policy.clone();
    driver::drive(&crate::Builtin, entry, program, &policy)
}
