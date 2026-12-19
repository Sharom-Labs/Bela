//! containers object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn symbolic_tuple_retains_nonexpression_children_and_iteration() {
    let c = Context::new();
    let value = Value::SymbolicTuple(vec![Value::List(vec![Value::Expr(c.one())])]);
    assert_eq!(value.type_name().unwrap(), "Tuple");
    let child = method(&c, &value, "__getitem__", &[Value::Int(0)], &[]).unwrap();
    assert!(matches!(child,Value::List(ref values) if values.len() == 1));
    let args = method(&c, &value, "args", &[], &[]).unwrap();
    assert!(matches!(args,Value::Tuple(ref values) if matches!(values[0],Value::List(_))));
    let slice = Value::Slice(Box::new([Value::None, Value::None, Value::None]));
    assert!(matches!(
        method(&c, &value, "__getitem__", &[slice], &[]).unwrap(),
        Value::SymbolicTuple(_)
    ));
    let iterator = iter_value(&c, &value).unwrap();
    drop(value);
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::List(_))
    ));
    assert!(next_value(&c, &iterator).unwrap().is_none());
    let foreign = Context::new();
    assert!(matches!(
        validate(&foreign, &child),
        Err(Error::ContextMismatch)
    ));
}

#[test]
fn mapping_reads_preserve_values_and_exact_numeric_keys() {
    let c = Context::new();
    let dict = Value::Dict(vec![
        (Value::Expr(c.symbol("x")), Value::None),
        (
            Value::Int(9_007_199_254_740_993),
            Value::Tuple(vec![Value::None, Value::Int(7)]),
        ),
    ]);
    let x = Value::Expr(c.symbol("x"));
    assert!(matches!(
        method(&c, &dict, "__getitem__", &[x], &[]).unwrap(),
        Value::None
    ));
    assert!(matches!(
        method(
            &c,
            &dict,
            "__contains__",
            &[Value::Float(9_007_199_254_740_992.0)],
            &[]
        )
        .unwrap(),
        Value::Bool(false)
    ));
    let found = method(
        &c,
        &dict,
        "__getitem__",
        &[Value::BigInt(9_007_199_254_740_993_i64.into())],
        &[],
    )
    .unwrap();
    assert!(
        matches!(found, Value::Tuple(v) if matches!(v[0], Value::None) && matches!(v[1], Value::Int(7)))
    );
    assert!(matches!(
        method(&c, &dict, "get", &[Value::Int(1), Value::Bool(true)], &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(
        matches!(method(&c, &dict, "__getitem__", &[Value::Str("missing".into())], &[]), Err(Error::Key(message)) if message == "'missing'")
    );
    let key = Value::Tuple(vec![Value::List(vec![])]);
    assert!(
        matches!(method(&c, &dict, "get", &[key], &[]), Err(Error::Type(message)) if message == "cannot use 'tuple' as a dict key (unhashable type: 'list')")
    );
    let defaults = Value::DefaultIntDict(vec![(Value::Int(1), Value::Int(2))]);
    assert!(matches!(
        method(&c, &defaults, "get", &[Value::Int(3)], &[]).unwrap(),
        Value::None
    ));
    assert!(matches!(
        method(&c, &defaults, "__getitem__", &[Value::Int(3)], &[]),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        method(&c, &defaults, "__len__", &[], &[]).unwrap(),
        Value::Int(1)
    ));
    assert!(matches!(
        method(&c, &dict, "get", &[Value::Float(f64::NAN)], &[]),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        method(&c, &dict, "get", &[Value::Expr(c.float(1.5))], &[]).unwrap(),
        Value::None
    ));
}

#[test]
fn mapping_symbolic_numeric_key_equality_is_type_and_precision_sensitive() {
    let c = Context::new();
    let half = Value::Expr(c.rational(1, 2).unwrap());
    let ordinary = Value::Expr(c.float(0.5));
    let high = Value::Expr(c.number(crate::Number::Float(
        c.float(0.5).as_number().unwrap().to_float(100),
    )));
    for (a, b, expected) in [
        (Value::Expr(c.int(1)), Value::Float(1.0), false),
        (
            Value::Expr(c.zero()),
            Value::Complex(num_complex::Complex64::new(-0.0, -0.0)),
            true,
        ),
        (
            Value::Expr(c.int(1)),
            Value::Complex(num_complex::Complex64::new(1.0, 0.0)),
            false,
        ),
        (ordinary.clone(), Value::Float(0.5), true),
        (ordinary.clone(), Value::Int(0), false),
        (
            ordinary.clone(),
            Value::Complex(num_complex::Complex64::new(0.5, 0.0)),
            false,
        ),
        (half.clone(), Value::Float(0.5), false),
        (half.clone(), half, true),
        (high.clone(), Value::Float(0.5), false),
        (high.clone(), ordinary, false),
        (high.clone(), high, true),
    ] {
        for (a, b) in [(a.clone(), b.clone()), (b, a)] {
            for (a, b) in [
                (a.clone(), b.clone()),
                (Value::Tuple(vec![a]), Value::Tuple(vec![b])),
            ] {
                let dict = Value::Dict(vec![(a, Value::Int(7))]);
                assert!(
                    matches!(method(&c, &dict, "__contains__", std::slice::from_ref(&b), &[]).unwrap(), Value::Bool(found) if found == expected)
                );
                assert!(
                    matches!(method(&c, &dict, "get", &[b], &[]).unwrap(), Value::Int(7))
                        == expected
                );
            }
        }
    }
}

#[test]
fn typed_tuple_constructor_retains_nullable_children_and_raw_mode() {
    let c = Context::new();
    let nullable = call(&c, "Tuple", &[Value::None], &[]).unwrap();
    assert!(matches!(&nullable, Value::SymbolicTuple(v) if matches!(&v[..], [Value::None])));
    let p = point(&c, 1, 2);
    for name in ["__mul__", "__rmul__"] {
        assert_eq!(
            method(&c, &p, name, std::slice::from_ref(&nullable), &[]).unwrap_err(),
            Error::Type("Coordinates must be valid SymPy expressions.".into())
        );
    }
    let ordinary = call(&c, "Tuple", &[Value::Int(1)], &[]).unwrap();
    assert!(matches!(ordinary, Value::Expr(_)));
    let raw = call(
        &c,
        "Tuple",
        &[Value::Int(1)],
        &[("sympify".into(), Value::Bool(false))],
    )
    .unwrap();
    assert!(matches!(raw, Value::SymbolicTuple(v) if matches!(&v[..], [Value::Int(_)])));
    let source = call(&c, "Tuple", &[Value::Str("True".into())], &[]).unwrap();
    assert!(matches!(source, Value::SymbolicTuple(v) if matches!(&v[..], [Value::Bool(true)])));
    let foreign = Context::new();
    assert!(matches!(
        call(&c, "Tuple", &[Value::Expr(foreign.one())], &[]),
        Err(Error::ContextMismatch)
    ));
}

#[test]
fn native_tuple_arithmetic_reconstructs_raw_children_and_shortcuts_empty_results() {
    let c = Context::new();
    let raw = call(
        &c,
        "Tuple",
        &[Value::Str("x+".into())],
        &[("sympify".into(), Value::Bool(false))],
    )
    .unwrap();
    let empty = method(&c, &raw, "__mul__", &[Value::Int(0)], &[]).unwrap();
    assert_eq!(to_expr(&c, &empty).unwrap().unwrap(), c.tuple(&[]).unwrap());
    assert!(matches!(
        method(&c, &raw, "__mul__", &[Value::Int(1)], &[]),
        Err(Error::SympifyParse { .. })
    ));
    assert!(matches!(
        method(&c, &raw, "__add__", &[Value::List(vec![])], &[]).unwrap(),
        Value::NotImplemented
    ));
    let missing = method(&c, &raw, "__rmul__", &[], &[]).unwrap_err();
    assert_eq!(
        missing,
        Error::Type("Tuple.__mul__() missing 1 required positional argument: 'other'".into())
    );
    let raw_bool = call(
        &c,
        "Tuple",
        &[Value::Bool(true)],
        &[("sympify".into(), Value::Bool(false))],
    )
    .unwrap();
    let sliced = method(
        &c,
        &raw_bool,
        "__getitem__",
        &[Value::Slice(Box::new([
            Value::None,
            Value::None,
            Value::None,
        ]))],
        &[],
    )
    .unwrap();
    assert_eq!(
        to_expr(&c, &sliced).unwrap().unwrap(),
        c.tuple(&[c.boolean(true)]).unwrap()
    );
    assert!(matches!(
        method(&c, &raw_bool, "__getitem__", &[Value::Int(0)], &[]).unwrap(),
        Value::Bool(true)
    ));
    let canonical = call(&c, "Tuple", &[Value::Int(1), Value::Int(2)], &[]).unwrap();
    assert!(matches!(
        method(&c, &canonical, "__len__", &[], &[]).unwrap(),
        Value::Int(2)
    ));
}

#[test]
fn typed_tuple_sympification_preserves_dict_class_and_nested_conversion_errors() {
    let c = Context::new();
    let map = Value::Dict(vec![(Value::Int(1), Value::Int(2))]);
    let tuple = call(&c, "Tuple", &[map], &[]).unwrap();
    let e = to_expr(&c, &tuple).unwrap().unwrap();
    assert!(bela_tensor::array::expr::is_dict(&e.args()[0]));
    let bad = Value::List(vec![Value::Dict(vec![(
        Value::Int(1),
        Value::List(vec![]),
    )])]);
    assert_eq!(
        call(&c, "Tuple", &[bad], &[]).unwrap_err(),
        Error::SympifyType("list")
    );
}

#[test]
fn tuple_search_keeps_needles_raw_and_normalizes_index_bounds() {
    let c = Context::new();
    let tuple = call(
        &c,
        "Tuple",
        &[
            Value::Int(1),
            Value::None,
            Value::List(vec![Value::Int(1)]),
            Value::Int(1),
        ],
        &[],
    )
    .unwrap();
    assert!(matches!(
        method(&c, &tuple, "tuple_count", &[Value::Int(1)], &[]).unwrap(),
        Value::Int(2)
    ));
    assert!(matches!(
        method(
            &c,
            &tuple,
            "__contains__",
            &[Value::List(vec![Value::Bool(true)])],
            &[]
        )
        .unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        method(&c, &tuple, "__contains__", &[Value::Str("1".into())], &[]).unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        method(&c, &tuple, "index", &[Value::Int(1), Value::Int(-1)], &[]).unwrap(),
        Value::Int(3)
    ));
    assert_eq!(
        method(
            &c,
            &tuple,
            "index",
            &[Value::Int(1)],
            &[("stop".into(), Value::Int(2))]
        )
        .unwrap_err(),
        Error::Type("slice indices must be integers or have an __index__ method".into())
    );
    assert_eq!(
        method(
            &c,
            &tuple,
            "index",
            &[Value::Int(1), Value::Int(2), Value::Int(1)],
            &[]
        )
        .unwrap_err(),
        Error::InvalidArgument("tuple.index(x): x not in tuple".into())
    );
}

#[test]
fn tuple_search_recognizes_retained_callable_identity_without_invocation() {
    #[derive(Debug)]
    struct NeverInvoke;
    impl NativeCallable for NeverInvoke {
        fn invoke(&self, _: &Context, _: &[Value], _: &[(String, Value)]) -> Result<Value> {
            panic!("sequence equality must not invoke the callable")
        }
    }
    let c = Context::new();
    let callable = Value::callable(&c, NeverInvoke);
    let other = Value::callable(&c, NeverInvoke);
    let tuple = call(
        &c,
        "Tuple",
        &[callable.clone(), callable.clone()],
        &[("sympify".into(), Value::Bool(false))],
    )
    .unwrap();
    assert!(matches!(
        method(&c, &tuple, "tuple_count", &[callable], &[]).unwrap(),
        Value::Int(2)
    ));
    assert!(matches!(
        method(&c, &tuple, "__contains__", &[other], &[]).unwrap(),
        Value::Bool(false)
    ));
}

#[test]
fn builtin_sequence_search_uses_positional_only_bounds_and_numeric_equality() {
    let c = Context::new();
    assert_eq!(
        indexing::repr(&Value::SymbolicTuple(vec![Value::Int(1), Value::None])).unwrap(),
        "(1, None)"
    );
    for receiver in [
        Value::List(vec![Value::Int(1), Value::Bool(true), Value::Float(1.0)]),
        Value::Tuple(vec![Value::Int(1), Value::Bool(true), Value::Float(1.0)]),
    ] {
        assert!(matches!(
            method(&c, &receiver, "count", &[Value::Int(1)], &[]).unwrap(),
            Value::Int(3)
        ));
        assert!(matches!(
            method(
                &c,
                &receiver,
                "index",
                &[Value::Int(1), Value::Int(-1)],
                &[]
            )
            .unwrap(),
            Value::Int(2)
        ));
        assert_eq!(
            method(&c, &receiver, "index", &[Value::Int(1), Value::None], &[]).unwrap_err(),
            Error::Type("slice indices must be integers or have an __index__ method".into())
        );
        assert_eq!(
            method(
                &c,
                &receiver,
                "__contains__",
                &[Value::Int(1)],
                &[("self".into(), Value::Int(0))]
            )
            .unwrap_err(),
            Error::Type("wrapper __contains__() takes no keyword arguments".into())
        );
        assert_eq!(
            method(
                &c,
                &receiver,
                "__len__",
                &[],
                &[("self".into(), Value::Int(0))]
            )
            .unwrap_err(),
            Error::Type("wrapper __len__() takes no keyword arguments".into())
        );
    }
}

#[test]
fn builtin_container_equality_compares_nested_maps_and_declines_other_classes() {
    let c = Context::new();
    assert!(matches!(
        method(
            &c,
            &Value::List(vec![Value::NotImplemented]),
            "count",
            &[Value::NotImplemented],
            &[]
        )
        .unwrap(),
        Value::Int(1)
    ));
    let a = Value::Dict(vec![(
        Value::Int(1),
        Value::List(vec![Value::None, Value::Int(1)]),
    )]);
    let b = Value::DefaultIntDict(vec![(
        Value::Bool(true),
        Value::List(vec![Value::None, Value::Float(1.0)]),
    )]);
    assert!(matches!(
        method(&c, &a, "__eq__", std::slice::from_ref(&b), &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        method(&c, &a, "__ne__", std::slice::from_ref(&b), &[]).unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        method(&c, &a, "__eq__", &[Value::Int(1)], &[]).unwrap(),
        Value::NotImplemented
    ));
    let receiver = Value::List(vec![a]);
    assert!(matches!(
        method(&c, &receiver, "count", &[b], &[]).unwrap(),
        Value::Int(1)
    ));
    assert!(matches!(
        method(&c, &receiver, "__eq__", &[Value::Tuple(vec![])], &[]).unwrap(),
        Value::NotImplemented
    ));
}

#[test]
fn tuple_equality_checks_prefix_before_length_and_preserves_numeric_converter_errors() {
    let c = Context::new();
    let number = Value::expression(c.int(1));
    let unhashable_dict = Value::Dict(vec![(Value::Int(1), Value::List(vec![Value::Bool(true)]))]);
    let left = Value::Tuple(vec![number.clone()]);
    let right = Value::Tuple(vec![unhashable_dict.clone(), Value::None]);
    assert!(
        matches!(method(&c, &left, "__eq__", &[right], &[]).unwrap_err(), Error::Type(message) if message.contains("unhashable type: 'list'"))
    );
    let left = Value::List(vec![number]);
    let right = Value::List(vec![unhashable_dict.clone(), Value::None]);
    assert!(matches!(
        method(&c, &left, "__eq__", &[right], &[]).unwrap(),
        Value::Bool(false)
    ));
    let left = Value::Tuple(vec![Value::expression(c.float(1.0))]);
    let right = Value::Tuple(vec![unhashable_dict]);
    assert!(matches!(
        method(&c, &left, "__eq__", &[right], &[]).unwrap(),
        Value::Bool(false)
    ));
}

mod arrays;
