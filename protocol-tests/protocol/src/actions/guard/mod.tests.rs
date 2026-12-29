#[cfg(test)]
use base::action::AddrOrPtr;

#[cfg(test)]
use base::ActScope;

#[cfg(test)]
use field::{Address, BytesW1, BytesW2};

#[cfg(all(test, feature = "execute"))]
mod exec_tests;

#[cfg(test)]
mod tests;
