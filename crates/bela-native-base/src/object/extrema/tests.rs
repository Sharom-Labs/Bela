use super::*;
use crate::Op;
use crate::object::{callable, list};
use crate::op::{Ty, pos};

#[test]
fn extrema_default_and_multiple_arguments() {
    let c = crate::protocols::native_ctx();
    let args = [Value::int(1), Value::int(3), Value::int(2)];
    assert!(crate::native_eq(
        &call(&c, "max", &args, &[]).unwrap(),
        &Value::int(3)
    ));
    assert!(crate::native_eq(
        &call(&c, "min", &args, &[]).unwrap(),
        &Value::int(1)
    ));
    let marker = Value::str("empty");
    assert!(crate::native_eq(
        &call(
            &c,
            "max",
            &[Value::Tuple(vec![])],
            &[("default".into(), marker.clone())]
        )
        .unwrap(),
        &marker,
    ));
    let error = call(&c, "max", &[Value::Tuple(vec![])], &[]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
}

#[test]
fn extrema_calls_key_once_per_item_and_keeps_first_tie() {
    static KEY: Op = Op::function(
        "extrema_test_key",
        "extrema_test_key",
        &[pos("captures", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |_, a| {
            list::append(&list::of(&a.value(0)).unwrap(), a.value(1))?;
            Ok(Value::int(0))
        },
    );
    let c = crate::protocols::native_ctx();
    let seen = Value::Shared(list::new(vec![]).object());
    let key = callable::function(callable::Function {
        op: &KEY,
        captures: seen.clone(),
        capture_names: &[],
        defaults: vec![],
        name: "key",
        qualname: "extrema_test_key",
        module: "_native_tests",
    });
    let items = vec![Value::str("first"), Value::str("second")];
    let result = call(
        &c,
        "max",
        &[Value::Tuple(items.clone())],
        &[("key".into(), key)],
    )
    .unwrap();
    assert!(crate::native_eq(&result, &items[0]));
    let observed = crate::object::iter::items(&c, &seen).unwrap();
    assert_eq!(observed.len(), items.len());
    for (actual, expected) in observed.iter().zip(&items) {
        assert!(crate::native_eq(actual, expected));
    }
}
