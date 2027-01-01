/// Test-only argv builder (the test suites hand a hook's argv through the
/// same Nil / 1 / tuple law `unpack_argv` unwraps). No production caller.
#[cfg(test)]
pub(super) fn pack_tuple(items: Vec<Value>) -> Value {
    use crate::vm::TupleItem;
    match items.len() {
        0 => Value::Nil,
        1 => items.into_iter().next().unwrap(),
        _ => match TupleItem::new(items) {
            Ok(t) => Value::Tuple(t),
            Err(e) => panic!("hook tuple pack failed: {e:?}"),
        },
    }
}

#[cfg(test)]
#[path = "maincall_arity.rs"]
mod maincall_arity;
