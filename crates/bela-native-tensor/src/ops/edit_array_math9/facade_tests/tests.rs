use super::*;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>()).unwrap(),
    )
    .unwrap()
}
#[test]
fn mapping_and_captured_transforms_use_the_callers_context() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let mapping = run(
        &c,
        &GET_MAPPING_FROM_SUBRANKS,
        vec![Value::List(vec![
            Value::int(0),
            Value::int(2),
            Value::int(1),
        ])],
    );
    assert_eq!(
        mapping.py_repr().unwrap(),
        "{0: (1, 0), 1: (1, 1), 2: (2, 0)}"
    );
    let transform = run(
        &c,
        &BUILD_PUSH_INDICES_DOWN_FUNC_TRANSFORMATION,
        vec![Value::List(vec![Value::int(1), Value::int(2)])],
    );
    let value = crate::object::callable::call(&c, &transform, &[Value::int(3)], &[])
        .unwrap()
        .unwrap();
    assert_eq!(value.py_repr().unwrap(), "5");
    let nested = Value::List(vec![
        Value::int(0),
        Value::Tuple(vec![Value::int(1), Value::int(2)]),
    ]);
    let result = run(
        &c,
        &APPLY_RECURSIVELY_OVER_NESTED_LISTS,
        vec![transform, nested],
    );
    assert_eq!(result.py_repr().unwrap(), "(0, (3, 4))");
}
