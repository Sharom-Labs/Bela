use super::*;
#[test]
fn linprog_consumes_live_sdk_dict() {
    let c = crate::protocols::native_ctx();
    let state = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    crate::object::dict::set_item(
        &c,
        &state,
        integer(0),
        Value::Tuple(vec![integer(-2), integer(3)]),
    )
    .unwrap();
    let bound = Value::Shared(state.object());
    let args = crate::bind(
        &LINPROG,
        vec![
            Value::List(vec![integer(-1), integer(-2)]),
            Value::List(vec![Value::List(vec![integer(1), integer(1)])]),
            Value::List(vec![integer(3)]),
        ],
        [("bounds", bound)],
    )
    .unwrap();
    let result = LINPROG.run(&c, &args).unwrap();
    assert!(matches!(result, Value::Tuple(_)));
    assert_eq!(crate::object::dict::len(&c, &state).unwrap(), 0);
}
