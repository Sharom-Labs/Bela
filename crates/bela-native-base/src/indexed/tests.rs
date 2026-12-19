use super::*;
use crate::NativeHost;
use std::sync::Arc;
use bela_core::Context;

#[test]
fn tuple_indices_and_slices_keep_native_types() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let tuple = Value::Tuple(vec![Value::int(2), Value::int(3), Value::int(5)]);
    assert!(
        matches!(item(&c, &tuple, &Value::int(-1)).unwrap(), Value::Int(n) if n.to_i64() == Some(5))
    );
    let slice = Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::int(-1),
        original: None,
    }));
    let Value::Tuple(items) = item(&c, &tuple, &slice).unwrap() else {
        panic!("tuple slice")
    };
    assert!(matches!(&items[0], Value::Int(n) if n.to_i64() == Some(5)));
    let expression = Value::Expr(
        c.core
            .tuple(&[c.core.integer(2), c.core.integer(3)])
            .unwrap(),
    );
    assert!(
        matches!(item(&c, &expression, &slice).unwrap(), Value::Expr(e) if e.args()[0] == c.core.integer(3))
    );
}

#[test]
fn native_index_errors_are_not_lossy_integer_coercion() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let tuple = Value::Tuple(vec![]);
    let huge = Value::Int(bela_core::Integer::from_big(BigInt::from(10).pow(100)));
    assert!(
        item(&c, &tuple, &huge)
            .unwrap_err()
            .to_string()
            .contains("cannot fit 'int' into an index-sized integer")
    );
    assert!(
        item(&c, &tuple, &Value::Float(1.0))
            .unwrap_err()
            .to_string()
            .contains("tuple indices must be integers or slices, not float")
    );
    assert!(
        item(&c, &tuple, &Value::int(0))
            .unwrap_err()
            .to_string()
            .contains("tuple index out of range")
    );
}

#[test]
fn owned_physics_containers_use_current_contents() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let state = crate::owned_data::new(Value::List(vec![Value::int(2)])).unwrap();
    let value = Value::Shared(state.object());
    assert!(
        matches!(item(&c, &value, &Value::int(0)).unwrap(), Value::Int(n) if n.to_i64() == Some(2))
    );
    crate::owned_data::write(&state, Value::List(vec![Value::int(7)])).unwrap();
    assert!(
        matches!(item(&c, &value, &Value::int(0)).unwrap(), Value::Int(n) if n.to_i64() == Some(7))
    );
}
