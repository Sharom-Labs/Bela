//! numbers / integer object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::numbers::*;

#[test]
fn builtin_integer_arithmetic_and_bool_result_types() {
    let c = Context::new();
    let n = Value::Int(i64::MAX);
    assert!(
        matches!(method(&c, &n, "__add__", &[Value::Int(1)], &[]).unwrap(), Value::BigInt(n) if n == num_bigint::BigInt::from(1) << 63)
    );
    assert!(matches!(
        method(&c, &Value::Int(2), "__rsub__", &[Value::Int(5)], &[]).unwrap(),
        Value::Int(3)
    ));
    for name in [
        "__and__", "__or__", "__xor__", "__rand__", "__ror__", "__rxor__",
    ] {
        assert!(matches!(
            method(&c, &Value::Bool(true), name, &[Value::Bool(false)], &[]).unwrap(),
            Value::Bool(_)
        ));
        assert!(matches!(
            method(&c, &Value::Bool(true), name, &[Value::Int(1)], &[]).unwrap(),
            Value::Int(_)
        ));
        assert!(matches!(
            method(&c, &Value::Int(1), name, &[Value::Bool(true)], &[]).unwrap(),
            Value::Int(_)
        ));
    }
    for name in ["__neg__", "__pos__", "__abs__", "__int__", "__index__"] {
        assert!(matches!(
            method(&c, &Value::Bool(true), name, &[], &[]).unwrap(),
            Value::Int(_)
        ));
    }
    for name in [
        "__add__", "__sub__", "__mul__", "__and__", "__eq__", "__lt__",
    ] {
        for other in [
            Value::Float(1.0),
            Value::Expr(c.int(1)),
            Value::Complex(num_complex::Complex64::new(1.0, 0.0)),
        ] {
            assert!(matches!(
                method(&c, &Value::Int(1), name, &[other], &[]).unwrap(),
                Value::NotImplemented
            ));
        }
        assert!(matches!(
            method(&c, &n, name, &[], &[]),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(
                &c,
                &n,
                name,
                &[Value::Int(1)],
                &[("bad".into(), Value::Int(0))]
            ),
            Err(Error::Type(_))
        ));
    }
    assert!(matches!(
        method(&c, &Value::Bool(true), "__invert__", &[], &[]),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        method(
            &c,
            &n,
            "__unknown_integer_protocol__",
            &[Value::Int(2)],
            &[]
        ),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn builtin_integer_division_uses_floor_and_primitive_tuple_cells() {
    let c = Context::new();
    for (a, b, q, r) in [(-5, 2, -3, 1), (5, -2, -3, -1), (-5, -2, 2, -1)] {
        for (receiver, other, names) in [
            (a, b, ["__floordiv__", "__mod__", "__divmod__"]),
            (b, a, ["__rfloordiv__", "__rmod__", "__rdivmod__"]),
        ] {
            let values = names.map(|name| {
                method(&c, &Value::Int(receiver), name, &[Value::Int(other)], &[]).unwrap()
            });
            assert!(matches!(values[0], Value::Int(n) if n == q));
            assert!(matches!(values[1], Value::Int(n) if n == r));
            assert!(
                matches!(&values[2], Value::Tuple(v) if matches!(v[..], [Value::Int(x), Value::Int(y)] if x == q && y == r))
            );
        }
    }
    for name in ["__floordiv__", "__mod__", "__divmod__"] {
        assert!(matches!(
            method(&c, &Value::Int(1), name, &[Value::Int(0)], &[]),
            Err(Error::ZeroDivision(_))
        ));
        assert!(matches!(
            method(&c, &Value::Int(0), name, &[Value::Float(0.0)], &[]).unwrap(),
            Value::NotImplemented
        ));
        assert!(matches!(
            method(&c, &Value::Int(0), name, &[Value::Expr(c.int(0))], &[]).unwrap(),
            Value::NotImplemented
        ));
    }
    assert!(matches!(
        method(
            &c,
            &Value::Bool(true),
            "__floordiv__",
            &[Value::Bool(true)],
            &[]
        )
        .unwrap(),
        Value::Int(1)
    ));
}

#[test]
fn builtin_integer_float_slots_keep_primitive_float_results() {
    let c = Context::new();
    let huge = Value::integer(num_bigint::BigInt::from(1) << 4096);
    for name in ["__truediv__", "__rtruediv__"] {
        assert!(
            matches!(method(&c, &huge, name, std::slice::from_ref(&huge), &[]).unwrap(), Value::Float(n) if n == 1.0)
        );
        assert!(matches!(
            method(&c, &Value::Int(1), name, &[Value::Float(1.0)], &[]).unwrap(),
            Value::NotImplemented
        ));
        assert!(matches!(
            method(&c, &Value::Int(1), name, &[Value::Expr(c.int(1))], &[]).unwrap(),
            Value::NotImplemented
        ));
    }
    assert!(
        matches!(method(&c, &Value::Int(0), "__truediv__", &[Value::Int(-1)], &[]).unwrap(), Value::Float(n) if n.to_bits() == (-0.0f64).to_bits())
    );
    assert!(
        matches!(method(&c, &Value::Bool(true), "__float__", &[], &[]).unwrap(), Value::Float(n) if n == 1.0)
    );
    assert!(matches!(
        method(&c, &huge, "__float__", &[], &[]),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        method(&c, &huge, "__truediv__", &[Value::Int(1)], &[]),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Int(1),
            "__truediv__",
            &[Value::Bool(false)],
            &[]
        ),
        Err(Error::ZeroDivision(_))
    ));
}

#[test]
fn builtin_integer_inspection_retains_primitive_results_and_index_semantics() {
    let c = Context::new();
    let n = Value::integer((num_bigint::BigInt::from(1) << 256) - 1);
    assert!(matches!(
        method(&c, &n, "bit_length", &[], &[]).unwrap(),
        Value::Int(256)
    ));
    assert!(matches!(
        method(&c, &n, "bit_count", &[], &[]).unwrap(),
        Value::Int(256)
    ));
    for name in [
        "real",
        "numerator",
        "conjugate",
        "__trunc__",
        "__ceil__",
        "__floor__",
    ] {
        assert!(matches!(
            method(&c, &Value::Bool(true), name, &[], &[]).unwrap(),
            Value::Int(1)
        ));
    }
    for name in ["as_integer_ratio", "__getnewargs__"] {
        assert!(
            matches!(method(&c, &n, name, &[], &[]).unwrap(), Value::Tuple(v) if matches!(v[0], Value::BigInt(_)))
        );
    }
    let t = Value::Expr(c.boolean(true));
    let f = Value::Expr(c.boolean(false));
    assert!(matches!(
        crate::objects::tests::numbers::indexing::integer(&t),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        crate::objects::tests::numbers::indexing::integer(&f),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &Value::Int(15), "__round__", &[Value::Int(-1)], &[]).unwrap(),
        Value::Int(20)
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Int(15),
            "__round__",
            std::slice::from_ref(&t),
            &[]
        ),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &Value::Int(15), "__round__", &[Value::Bool(true)], &[]).unwrap(),
        Value::Int(15)
    ));
    let d = Value::Dict(vec![
        (Value::Int(1), Value::Str("integer".into())),
        (t.clone(), Value::Str("symbolic bool".into())),
    ]);
    assert!(
        matches!(method(&c, &d, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Str(s) if s == "integer")
    );
    assert!(
        matches!(method(&c, &d, "__getitem__", &[t], &[]).unwrap(), Value::Str(s) if s == "symbolic bool")
    );
}

#[test]
fn builtin_integer_power_keeps_exact_modular_and_float_result_types() {
    let c = Context::new();
    assert!(
        matches!(method(&c, &Value::Int(2), "__pow__", &[Value::Int(100)], &[]).unwrap(), Value::BigInt(n) if n == num_bigint::BigInt::from(1) << 100)
    );
    assert!(
        matches!(method(&c, &Value::Int(2), "__pow__", &[Value::Int(-1)], &[]).unwrap(), Value::Float(n) if n == 0.5)
    );
    assert!(matches!(
        method(
            &c,
            &Value::Int(2),
            "__pow__",
            &[Value::Int(-1), Value::Int(-5)],
            &[]
        )
        .unwrap(),
        Value::Int(-2)
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Int(-1),
            "__rpow__",
            &[Value::Int(2), Value::Int(-5)],
            &[]
        )
        .unwrap(),
        Value::Int(-2)
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Bool(false),
            "__pow__",
            &[Value::Int(-1), Value::Bool(true)],
            &[]
        )
        .unwrap(),
        Value::Int(0)
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Int(2),
            "__pow__",
            &[Value::Int(-1), Value::Int(4)],
            &[]
        ),
        Err(Error::InvalidArgument(_))
    ));
    for args in [
        vec![Value::Float(2.0), Value::Int(0)],
        vec![Value::Int(2), Value::Expr(c.int(3))],
    ] {
        assert!(matches!(
            method(&c, &Value::Int(2), "__pow__", &args, &[]).unwrap(),
            Value::NotImplemented
        ));
    }
    assert!(matches!(
        method(&c, &Value::Int(2), "__pow__", &[Value::Int(10001)], &[]),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn builtin_integer_shift_slots_keep_primitive_types_and_reflected_order() {
    let c = Context::new();
    assert!(
        matches!(method(&c, &Value::Int(1), "__lshift__", &[Value::Int(63)], &[]).unwrap(), Value::BigInt(n) if n == num_bigint::BigInt::from(1) << 63)
    );
    assert!(matches!(
        method(&c, &Value::Int(1), "__rrshift__", &[Value::Int(-3)], &[]).unwrap(),
        Value::Int(-2)
    ));
    assert!(matches!(
        method(&c, &Value::Int(3), "__rlshift__", &[Value::Int(2)], &[]).unwrap(),
        Value::Int(16)
    ));
    for name in ["__lshift__", "__rlshift__", "__rshift__", "__rrshift__"] {
        assert!(matches!(
            method(&c, &Value::Bool(true), name, &[Value::Bool(true)], &[]).unwrap(),
            Value::Int(_)
        ));
        for other in [
            Value::Float(1.0),
            Value::Expr(c.int(1)),
            Value::Expr(c.boolean(true)),
        ] {
            assert!(matches!(
                method(&c, &Value::Int(1), name, &[other], &[]).unwrap(),
                Value::NotImplemented
            ));
        }
    }
    assert!(matches!(
        method(&c, &Value::Int(0), "__lshift__", &[Value::Int(-1)], &[]),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Int(1),
            "__lshift__",
            &[Value::Int(i64::MAX)],
            &[]
        ),
        Err(Error::Overflow(_))
    ));
}

#[test]
fn builtin_integer_text_and_hash_stay_primitive_and_not_structural() {
    let c = Context::new();
    for name in ["__str__", "__repr__"] {
        assert!(
            matches!(method(&c, &Value::Bool(true), name, &[], &[]).unwrap(), Value::Str(s) if s == "True")
        );
        assert!(
            matches!(method(&c, &Value::Int(-42), name, &[], &[]).unwrap(), Value::Str(s) if s == "-42")
        );
        assert!(matches!(
            method(&c, &Value::Int(1), name, &[Value::Int(1)], &[]),
            Err(Error::Type(_))
        ));
    }
    assert!(matches!(
        method(&c, &Value::Int(-1), "__hash__", &[], &[]).unwrap(),
        Value::Int(-2)
    ));
    let modulus = num_bigint::BigInt::from((1u64 << 61) - 1);
    assert!(matches!(
        method(&c, &Value::integer(modulus.clone()), "__hash__", &[], &[]).unwrap(),
        Value::Int(0)
    ));
    assert!(matches!(
        method(&c, &Value::integer(-modulus - 1), "__hash__", &[], &[]).unwrap(),
        Value::Int(-2)
    ));
}

#[test]
fn builtin_integer_format_returns_owned_text_without_expression_projection() {
    let c = Context::new();
    assert!(
        matches!(method(&c, &Value::Int(255), "__format__", &[Value::Str("#06x".into())], &[]).unwrap(), Value::Str(s) if s == "0x00ff")
    );
    assert!(
        matches!(method(&c, &Value::Bool(true), "__format__", &[Value::Str(String::new())], &[]).unwrap(), Value::Str(s) if s == "True")
    );
    assert!(
        matches!(method(&c, &Value::Bool(true), "__format__", &[Value::Str("d".into())], &[]).unwrap(), Value::Str(s) if s == "1")
    );
    assert!(matches!(
        method(&c, &Value::Int(1), "__format__", &[], &[]),
        Err(Error::Type(_))
    ));
    assert!(
        matches!(method(&c, &Value::Int(1), "__format__", &[Value::None], &[]), Err(Error::Type(s)) if s.ends_with("not None"))
    );
}

#[test]
fn builtin_float_and_integer_float_style_format_share_native_kernel() {
    let c = Context::new();
    assert!(
        matches!(method(&c, &Value::Float(2.675), "__format__", &[Value::Str(".2f".into())], &[]).unwrap(), Value::Str(s) if s == "2.67")
    );
    assert!(
        matches!(method(&c, &Value::Float(-0.001), "__format__", &[Value::Str("z.2f".into())], &[]).unwrap(), Value::Str(s) if s == "0.00")
    );
    assert!(
        matches!(method(&c, &Value::Bool(true), "__format__", &[Value::Str("f".into())], &[]).unwrap(), Value::Str(s) if s == "1.000000")
    );
    assert!(
        matches!(method(&c, &Value::Int(9007199254740993), "__format__", &[Value::Str(".0f".into())], &[]).unwrap(), Value::Str(s) if s == "9007199254740992")
    );
    let huge = Value::integer(num_bigint::BigInt::from(10).pow(400));
    assert!(matches!(
        method(
            &c,
            &huge,
            "__format__",
            &[Value::Str(".2147483648f".into())],
            &[]
        ),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        method(&c, &Value::Float(1.0), "__format__", &[Value::None], &[]),
        Err(Error::Type(_))
    ));
}
