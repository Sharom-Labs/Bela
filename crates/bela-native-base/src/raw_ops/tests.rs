use super::*;
fn c() -> Ctx<'static> {
    Ctx::new(bela_core::Context::global(), &crate::NativeHost)
}

#[test]
fn snapshot_lists_refuse_true_division_before_symbolic_projection() {
    let c = c();
    let error =
        true_divide(&c, &Value::List(vec![]), &Value::List(vec![Value::int(1)])).unwrap_err();
    assert!(
        matches!(error,crate::NativeError::Core(bela_core::Error::Type(message)) if message=="unsupported operand type(s) for /: 'list' and 'list'")
    );
}
#[test]
fn canonical_list_operands_use_object_protocols() {
    let c = c();
    let left = Value::List(vec![Value::int(1)]);
    let right = Value::Shared(crate::object::list::new(vec![Value::int(2)]).object());
    assert!(operand(&c, &right, "__radd__").unwrap().is_none());
    for (a, b) in [(&left, &right), (&right, &left)] {
        let joined = binary(&c, crate::Arith::Add, a, b).unwrap();
        let items = crate::context::readers::list(&c, &joined).unwrap();
        assert_eq!(items.len(), 2);
        assert!(matches!(items[0], Value::Int(_)));
    }
}
#[test]
fn primitive_float_binary_uses_builtin_kernel_and_preserves_kind() {
    let c = c();
    for (op, a, b, expected) in [
        (crate::Arith::Add, Value::Bool(true), Value::Float(2.0), 3.0),
        (crate::Arith::Sub, Value::int(2), Value::Float(1.0), 1.0),
        (crate::Arith::Mul, Value::Float(1.0), Value::Float(2.0), 2.0),
    ] {
        assert!(matches!(binary(&c,op,&a,&b).unwrap(),Value::Float(value) if value==expected));
    }
}
#[test]
fn raw_square_retains_primitive_numeric_classes() {
    let c = c();
    assert!(
        matches!(square(&c, &Value::int(-9)).unwrap(), Value::Int(n) if n.to_i64() == Some(81))
    );
    assert!(
        matches!(square(&c, &Value::Bool(true)).unwrap(), Value::Int(n) if n.to_i64() == Some(1))
    );
    assert!(matches!(square(&c, &Value::Float(2.5)).unwrap(), Value::Float(n) if n == 6.25));
    assert!(square(&c, &Value::Float(1e308)).is_err());
    assert!(square(&c, &Value::None).is_err());
}
#[test]
fn modular_square_and_remainder_follow_python_signs_and_errors() {
    let c = c();
    let function = Value::Builtin("_primitive_pow");
    for (m, want) in [(29, 4), (-29, -25)] {
        let result = modular_square(&c, &function, &Value::int(27), &Value::int(m)).unwrap();
        assert!(matches!(result, Value::Int(n) if n.to_i64() == Some(want)));
    }
    assert!(modular_square(&c, &function, &Value::int(27), &Value::int(0)).is_err());
    assert!(modular_square(&c, &function, &Value::Float(27.0), &Value::int(29)).is_err());
    assert!(
        matches!(remainder(&c, &Value::int(-4), &Value::int(3)).unwrap(), Value::Int(n) if n.to_i64() == Some(2))
    );
    assert!(
        matches!(remainder(&c, &Value::Float(4.0), &Value::Float(-3.0)).unwrap(), Value::Float(n) if n == -2.0)
    );
    assert!(
        matches!(remainder(&c, &Value::Float(-0.0), &Value::Float(3.0)).unwrap(), Value::Float(n) if n == 0.0 && !n.is_sign_negative())
    );
    assert!(remainder(&c, &Value::int(1), &Value::int(0)).is_err());
}
