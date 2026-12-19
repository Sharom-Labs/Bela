//! Original physics protocol goldens; executed with the full facade table.
use crate::{Host, NativeHost, Value};

#[test]
fn opted_in_physics_data_answers_as_before() {
    // Golden outputs: what the legacy arms printed and counted.
    let list = crate::physics_data::new(Value::List(vec![Value::int(3)])).unwrap();
    assert_eq!(list.object().protocols().unwrap().name, "physics_data");
    let handle = Value::Shared(list.object());
    assert_eq!(handle.py_repr().unwrap(), "[3]");
    assert_eq!(NativeHost.sequence_len(&handle).unwrap(), 1);
    crate::physics_data::write(&list, Value::List(vec![handle.clone()])).unwrap();
    assert_eq!(handle.py_repr().unwrap(), "[[...]]");
    crate::physics_data::write(&list, Value::List(vec![])).unwrap();
    let dict =
        crate::physics_data::new(Value::Dict(vec![(Value::str("k"), Value::int(1))])).unwrap();
    let dict = Value::Shared(dict.object());
    assert_eq!(dict.py_repr().unwrap(), "{'k': 1}");
    assert_eq!(NativeHost.sequence_len(&dict).unwrap(), 1);
}

#[test]
fn opted_in_physics_data_keeps_its_other_behaviour() {
    let tuple = crate::physics_data::new(Value::Tuple(vec![Value::int(1)])).unwrap();
    let value = Value::Shared(tuple.object());
    assert_eq!(value.py_repr().unwrap(), "(1,)");
    assert!(value.to_expr().is_none());
    assert_eq!(value.builtin_type_name(), Some("PhysicsTuple"));
    // Item access still has no Shared arm (ordinal entries are a later,
    // separate protocol, never subscription).
    assert!(NativeHost.sequence_item(&value, 0).is_err());
}
