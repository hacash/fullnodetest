use super::unpack_call_args;
use crate::vm::{TupleItem, Value, calc_func_sign};

#[test]
fn declared_unary_preserves_the_whole_value() {
    let tuple = Value::Tuple(TupleItem::new(vec![Value::U8(1), Value::U8(2)]).unwrap());
    for declared in [None, Some(0), Some(1), Some(2), Some(3)] {
        let args = |param| unpack_call_args(param, declared);
        assert_eq!(args(Value::U8(7)), [Value::U8(7)]);
        if declared == Some(1) {
            assert_eq!(args(Value::Nil), [Value::Nil]);
            assert_eq!(args(tuple.clone()), [tuple.clone()]);
        } else {
            assert!(args(Value::Nil).is_empty());
            assert_eq!(args(tuple.clone()), [Value::U8(1), Value::U8(2)]);
        }
    }
}

#[test]
fn unary_tuple_and_nil_reach_the_selected_maincall() {
    use crate::testrt::testharness::{new_host, test_base_exec};
    use crate::testrt_front::prepare_file;
    let dir = tempfile::tempdir().unwrap();
    let entry = dir.path().join("arity.test.fitsh");
    let state = r#"{"height":100000,"author":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","balances":{"alice":{"hac":"100:248"}}}"#;
    let source = r#"pragma fitsh 1.0.0
debug sec {
    lib main = 255
    lib test = 254
    account alice = "arity-alice"
    function unary(x: tuple) { return 0 }
    function scalar(x: bool) { return 0 }
    function lists(xs: list) { return 0 }
    function maps(m: map) { return 0 }
    function pair(a: u8, b: u8) { return 0 }
    function empty() { return 0 }
    function go() {
        test.by(alice)
        test.gas(99)
        main.unary(tuple {1,2})
        main.scalar(nil)
        main.lists([1,2])
        main.maps(map {0: 1, 1: 2})
        main.pair(1,2)
        main.empty()
    }
}"#;
    let policy = crate::test_address_policy();
    std::fs::write(&entry, source).unwrap();
    let file = prepare_file(&entry, state, &policy).unwrap();
    let sec = &file.sections[0];
    let tuple = Value::Tuple(TupleItem::new(vec![Value::U8(1), Value::U8(2)]).unwrap());
    for (name, param) in [
        ("unary", tuple.clone()),
        ("scalar", Value::Nil),
        ("pair", tuple),
        ("empty", Value::Nil),
    ] {
        let exec = test_base_exec(file.state.height, sec, state, &policy);
        let mut host = new_host(&entry, &file, exec, "go");
        host.dispatch_main(&calc_func_sign(name), param, &policy)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!host.last_submitted_codes().is_empty(), "{name}");
    }
}
