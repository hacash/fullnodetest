#[cfg(all(test, feature = "compiler"))]
include! {"test.rs"}

#[cfg(all(test, feature = "compiler"))]
mod asm_accept;
