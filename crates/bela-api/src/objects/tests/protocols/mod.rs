//! protocols object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn unknown_truth_is_none_not_false_or_symbol() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let origin = point(&c, 0, 0);
    let circle = call(&c, "Circle", &[origin.clone(), Value::Int(2)], &[]).unwrap();
    let p = call(
        &c,
        "Point2D",
        &[Value::Expr(c.symbol("x")), Value::Int(0)],
        &[],
    )
    .unwrap();
    assert!(matches!(
        method(&c, &circle, "encloses_point", &[p], &[]).unwrap(),
        Value::None
    ));
    assert!(matches!(
        method(&c, &circle, "encloses_point", &[origin], &[]).unwrap(),
        Value::Bool(true)
    ));
    let nested = Value::Tuple(vec![Value::None, Value::Int(1)]);
    assert!(matches!(to_expr(&c, &nested), Err(Error::Unsupported(_))));
}

#[test]
fn deep_context_checks_include_keys_and_matrices() {
    let c = Context::new();
    let foreign = Context::new();
    let bad = Value::Expr(foreign.symbol("x"));
    let values = [
        Value::List(vec![Value::Tuple(vec![bad.clone()])]),
        Value::Dict(vec![(bad.clone(), Value::None)]),
        Value::matrix(crate::matrix_data::Matrix::new(1, 1, vec![foreign.one()])),
    ];
    for value in values {
        assert!(matches!(validate(&c, &value), Err(Error::ContextMismatch)));
    }
    assert!(matches!(
        call(&c, "Point2D", &[bad], &[]),
        Err(Error::ContextMismatch)
    ));
}

#[test]
fn unsupported_signatures_are_explicit() {
    let c = Context::new();
    let p = point(&c, 0, 0);
    assert!(matches!(
        method(&c, &p, "scale", &[], &[("x".into(), Value::Int(2))]),
        Ok(Value::Expr(_))
    ));
    assert!(matches!(
        method(&c, &Value::None, "distance", &[], &[]),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        call(
            &c,
            "Point2D",
            &[],
            &[("dim".into(), Value::Int(2)), ("dim".into(), Value::Int(2))]
        ),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        call(&c, "Point2D", &[], &[("not_a_keyword".into(), Value::None)]),
        Err(Error::Type(_))
    ));
}

#[test]
fn basic_protocols_use_sympy_order_and_typed_sets() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let square = c.pow(&x, &c.integer(2)).unwrap();
    let value = Value::Expr(c.add([square.clone(), y.clone()]).unwrap());
    let args = method(&c, &value, "args", &[], &[]).unwrap();
    let Value::Tuple(args) = args else {
        panic!("args must be a tuple")
    };
    assert_eq!(to_expr(&c, &args[0]).unwrap(), Some(y));
    assert_eq!(to_expr(&c, &args[1]).unwrap(), Some(square));
    let symbols = method(&c, &value, "free_symbols", &[], &[]).unwrap();
    assert!(matches!(symbols, Value::Set(s) if s.len() == 2));
    // `diff` is a shared native operation: the C API's `bela_value_method`
    // routes it through the table (checked by tests/c/capi/values/typed_values.c).
    let _ = x;
    assert!(
        matches!(method(&c, &value, "__str__", &[], &[]).unwrap(), Value::Str(s) if s == "x**2 + y")
    );
}

mod iteration;
