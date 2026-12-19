//! numbers / complex object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::numbers::*;

#[test]
fn builtin_complex_components_bits_and_type_are_not_symbolic() {
    use num_complex::Complex64;
    let c = Context::new();
    let z = Complex64::new(-0.0, f64::from_bits(0xfff8000000000042));
    let value = Value::Complex(z);
    assert_eq!(value.type_name().unwrap(), "complex");
    assert!(
        matches!(value.frozen().unwrap(),Value::Complex(n) if n.re.to_bits()==z.re.to_bits()&&n.im.to_bits()==z.im.to_bits())
    );
    assert!(
        matches!(method(&c,&value,"real",&[],&[]).unwrap(),Value::Float(n) if n.to_bits()==z.re.to_bits())
    );
    assert!(
        matches!(method(&c,&value,"imag",&[],&[]).unwrap(),Value::Float(n) if n.to_bits()==z.im.to_bits())
    );
    assert!(
        matches!(method(&c,&value,"__complex__",&[],&[]).unwrap(),Value::Complex(n) if n.im.to_bits()==z.im.to_bits())
    );
    assert!(matches!(
        method(&c, &value, "__add__", &[Value::Int(1)], &[]).unwrap(),
        Value::Complex(n) if n.re == 1.0 && n.im.is_nan()
    ));
    let finite = Value::Complex(Complex64::new(1.0, 2.0));
    let other = Context::new();
    assert!(other.owns(&to_expr(&other, &finite).unwrap().unwrap()));
}

#[test]
fn builtin_complex_add_sub_mixed_order_and_binding() {
    use num_complex::Complex64;
    let c = Context::new();
    let z = Value::Complex(Complex64::new(1.0, -0.0));
    for (name, re, negative) in [
        ("__add__", 3.0, true),
        ("__radd__", 3.0, true),
        ("__sub__", -1.0, true),
        ("__rsub__", 1.0, false),
    ] {
        for arg in [Value::Int(2), Value::BigInt(2.into()), Value::Float(2.0)] {
            assert!(matches!(method(&c, &z, name, &[arg], &[]).unwrap(),
                Value::Complex(n) if n.re == re && n.im == 0.0 && n.im.is_sign_negative() == negative));
        }
        assert!(matches!(
            method(&c, &z, name, &[Value::Bool(true)], &[]).unwrap(),
            Value::Complex(_)
        ));
        assert!(matches!(
            method(&c, &z, name, &[Value::Str("2".into())], &[]).unwrap(),
            Value::NotImplemented
        ));
        assert!(matches!(
            method(&c, &z, name, &[Value::Expr(c.integer(2))], &[]).unwrap(),
            Value::NotImplemented
        ));
        let huge = Value::BigInt(num_bigint::BigInt::from(10u32).pow(400));
        assert!(matches!(
            method(&c, &z, name, &[huge], &[]),
            Err(Error::Overflow(_))
        ));
        assert!(matches!(
            method(&c, &z, name, &[], &[]),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(
                &c,
                &z,
                name,
                &[Value::Int(2)],
                &[("bad".into(), Value::Int(1))]
            ),
            Err(Error::Type(_))
        ));
    }
    let other = Value::Complex(Complex64::new(2.0, 0.0));
    assert!(
        matches!(method(&c, &z, "__add__", &[other], &[]).unwrap(), Value::Complex(n) if n.re == 3.0 && n.im.to_bits() == 0)
    );
}

#[test]
fn builtin_complex_multiply_divide_slots() {
    use num_complex::Complex64;
    let c = Context::new();
    let z = Value::Complex(Complex64::new(3.0, 4.0));
    for (name, re, im) in [
        ("__mul__", 6.0, 8.0),
        ("__rmul__", 6.0, 8.0),
        ("__truediv__", 1.5, 2.0),
        ("__rtruediv__", 0.24, -0.32),
    ] {
        for arg in [
            Value::Int(2),
            Value::BigInt(2.into()),
            Value::Float(2.0),
            Value::Complex(Complex64::new(2.0, 0.0)),
        ] {
            assert!(
                matches!(method(&c, &z, name, &[arg], &[]).unwrap(), Value::Complex(n) if n.re == re && n.im == im)
            );
        }
        assert!(matches!(
            method(&c, &z, name, &[Value::None], &[]).unwrap(),
            Value::NotImplemented
        ));
        assert!(matches!(
            method(
                &c,
                &z,
                name,
                &[Value::BigInt(num_bigint::BigInt::from(10u32).pow(400))],
                &[]
            ),
            Err(Error::Overflow(_))
        ));
        assert!(matches!(
            method(&c, &z, name, &[], &[]),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(
                &c,
                &z,
                name,
                &[Value::Int(2)],
                &[("bad".into(), Value::Int(0))]
            ),
            Err(Error::Type(_))
        ));
    }
    for zero in [
        Value::Bool(false),
        Value::Float(-0.0),
        Value::Complex(Complex64::new(-0.0, 0.0)),
    ] {
        assert!(matches!(
            method(&c, &z, "__truediv__", std::slice::from_ref(&zero), &[]),
            Err(Error::ZeroDivision(_))
        ));
    }
}

#[test]
fn builtin_complex_power_binding_and_result_types() {
    use num_complex::Complex64;
    let c = Context::new();
    let z = Value::Complex(Complex64::new(2.0, 3.0));
    for args in [vec![Value::Int(2)], vec![Value::Int(2), Value::None]] {
        assert!(
            matches!(method(&c, &z, "__pow__", &args, &[]).unwrap(), Value::Complex(n) if n == Complex64::new(-5.0, 12.0))
        );
    }
    for name in ["__pow__", "__rpow__"] {
        for args in [vec![], vec![Value::Int(2), Value::None, Value::None]] {
            assert!(matches!(
                method(&c, &z, name, &args, &[]),
                Err(Error::Type(_))
            ));
        }
        assert!(matches!(
            method(
                &c,
                &z,
                name,
                &[Value::Int(2)],
                &[("mod".into(), Value::None)]
            ),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(&c, &z, name, &[Value::Int(2), Value::Int(3)], &[]),
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            method(&c, &z, name, &[Value::Str("2".into()), Value::Int(3)], &[]).unwrap(),
            Value::NotImplemented
        ));
        assert!(matches!(
            method(
                &c,
                &z,
                name,
                &[
                    Value::BigInt(num_bigint::BigInt::from(10u32).pow(400)),
                    Value::Int(3)
                ],
                &[]
            ),
            Err(Error::Overflow(_))
        ));
    }
    let two = Value::Complex(Complex64::new(2.0, 0.0));
    assert!(
        matches!(method(&c, &two, "__rpow__", &[Value::Int(3)], &[]).unwrap(), Value::Complex(n) if n == Complex64::new(9.0, 0.0))
    );
}

#[test]
fn mutable_dense_complex_arithmetic_preserves_cells_and_syncs_projection() {
    use num_complex::Complex64;
    let c = Context::new();
    let make =
        |cells: Vec<Value>| call(&c, "MutableDenseNDimArray", &[Value::List(cells)], &[]).unwrap();
    let left = make(vec![
        Value::Complex(Complex64::new(f64::MAX, 0.0)),
        Value::Complex(Complex64::new(-0.0, -0.0)),
    ]);
    let right = make(vec![Value::Float(f64::MAX), Value::Int(0)]);
    let sum = method(&c, &left, "__add__", std::slice::from_ref(&right), &[]).unwrap();
    assert!(
        matches!(method(&c, &sum, "__getitem__", &[Value::Int(0)], &[]).unwrap(), Value::Complex(n) if n.re == f64::INFINITY && n.im == 0.0)
    );
    assert!(
        matches!(method(&c, &sum, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Complex(n) if n.re == 0.0 && n.im.to_bits() == (-0.0_f64).to_bits())
    );
    let Value::Array(array) = &sum else {
        panic!("typed array required")
    };
    let entries = bela_tensor::array::expr::dense(&c, &array.snapshot().unwrap()).unwrap();
    assert_eq!(entries[0], c.special(crate::Special::Infinity));
    assert_eq!(entries[1], c.zero());
    let neg = method(&c, &sum, "__neg__", &[], &[]).unwrap();
    assert!(
        matches!(method(&c, &neg, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Complex(n) if n.re.to_bits() == (-0.0_f64).to_bits() && n.im.to_bits() == 0)
    );
    assert!(
        matches!(method(&c, &left, "__getitem__", &[Value::Int(0)], &[]).unwrap(), Value::Complex(n) if n.re == f64::MAX)
    );
    let difference = method(&c, &right, "__sub__", &[left], &[]).unwrap();
    assert!(
        matches!(method(&c, &difference, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Complex(n) if n.re.to_bits() == 0 && n.im.to_bits() == 0)
    );
}

#[test]
fn builtin_complex_format_binds_and_returns_owned_native_strings() {
    let c = Context::new();
    let n = Value::Complex(num_complex::Complex64::new(-0.0, 2.0));
    assert!(
        matches!(method(&c, &n, "__format__", &[Value::Str("z".into())], &[]).unwrap(), Value::Str(s) if s == "(0+2j)")
    );
    assert!(matches!(
        method(&c, &n, "__format__", &[Value::None], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &n, "__format__", &[], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(
            &c,
            &n,
            "__format__",
            &[Value::Str("f".into())],
            &[("bad".into(), Value::Int(1))]
        ),
        Err(Error::Type(_))
    ));
}
