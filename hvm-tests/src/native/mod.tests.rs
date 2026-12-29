#[cfg(test)]
fn packed(args: Vec<vmwire::rt::Value>) -> vmwire::rt::Value {
    use vmwire::rt::{TupleItem, Value};
    Value::Tuple(TupleItem::new(args).unwrap())
}
