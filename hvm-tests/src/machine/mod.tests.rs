#[cfg(all(test, feature = "builtin"))]
pub(crate) use entry::merge_entry_errors;

#[cfg(all(test, feature = "builtin"))]
mod tests;
