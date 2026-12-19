use super::*;

#[test]
fn owned_container_repr_keeps_shared_handles_and_recursive_shapes() {
    let state = new(Value::List(vec![Value::int(3)])).unwrap();
    let handle = Value::Shared(state.object());
    assert_eq!(handle.py_repr().unwrap(), "[3]");
    write(&state, Value::List(vec![handle.clone()])).unwrap();
    assert_eq!(handle.py_repr().unwrap(), "[[...]]");
    // Break the intentional reference cycle before releasing the owner.
    write(&state, Value::List(vec![])).unwrap();
    assert_eq!(handle.py_repr().unwrap(), "[]");
    let tuple = new(Value::Tuple(vec![Value::int(1), Value::int(2)])).unwrap();
    let mapping = new(Value::Dict(vec![(
        Value::str("key"),
        Value::Shared(tuple.object()),
    )]))
    .unwrap();
    assert_eq!(
        Value::Shared(mapping.object()).py_repr().unwrap(),
        "{'key': (1, 2)}"
    );
}
