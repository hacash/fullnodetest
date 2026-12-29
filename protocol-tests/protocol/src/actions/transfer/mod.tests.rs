#[cfg(test)]
use base::ActScope;

#[cfg(test)]
use field::{Amount, AssetAmt, DiamondNameListMax200, Satoshi};

#[cfg(all(test, feature = "execute"))]
mod exec_tests;

#[cfg(test)]
mod tests;
