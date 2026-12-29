use super::parser as handwritten_engine;
use super::*;
use serde_oracle as serde_engine;
use sys::Ret;

mod collections;
mod differential;
mod fields;
mod serde_oracle;
mod strings;

fn compare<T: PartialEq + std::fmt::Debug>(kind: &str, input: &str, hand: Ret<T>, serde: Ret<T>) {
    match (&hand, &serde) {
        (Ok(a), Ok(b)) => assert_eq!(a, b, "{kind} diverged on {input:?}"),
        (Err(_), Err(_)) => {}
        _ => panic!("{kind} diverged on {input:?}: handwritten={hand:?} serde={serde:?}"),
    }
}
