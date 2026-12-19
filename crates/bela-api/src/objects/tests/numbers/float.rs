//! numbers / float object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::numbers::*;

#[test]
fn builtin_float_type_bits_projection_and_methods() {
    let c = Context::new();
    for bits in [
        0,
        1,
        0x8000000000000000,
        0x7ff8000000001234,
        0x7ff0000000000001,
    ] {
        let value = Value::Float(f64::from_bits(bits));
        assert_eq!(value.type_name().unwrap(), "float");
        assert!(matches!(value.frozen().unwrap(),Value::Float(n) if n.to_bits()==bits));
        assert!(
            matches!(method(&c,&value,"__float__",&[],&[]).unwrap(),Value::Float(n) if n.to_bits()==bits)
        );
    }
    let small = Value::Float(f64::from_bits(1));
    let Value::Tuple(ratio) = method(&c, &small, "as_integer_ratio", &[], &[]).unwrap() else {
        panic!("ratio")
    };
    assert!(matches!(ratio[0], Value::Int(1)));
    assert!(matches!(&ratio[1],Value::BigInt(n) if n==&(num_bigint::BigInt::from(1)<<1074)));
    assert!(matches!(
        method(&c, &Value::Float(-1.5), "__floor__", &[], &[]).unwrap(),
        Value::Int(-2)
    ));
    assert!(matches!(
        method(&c, &Value::Float(-1.5), "__ceil__", &[], &[]).unwrap(),
        Value::Int(-1)
    ));
    assert!(matches!(
        method(&c, &Value::Float(f64::NAN), "__int__", &[], &[]),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        method(
            &c,
            &Value::Float(f64::INFINITY),
            "as_integer_ratio",
            &[],
            &[]
        ),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        method(&c, &Value::Float(1.5), "__add__", &[Value::Int(1)], &[]).unwrap(),
        Value::Float(n) if n==2.5
    ));
    assert!(matches!(
        method(&c, &Value::Float(1.5), "__pow__", &[Value::Int(1)], &[]).unwrap(),
        Value::Float(n) if n == 1.5
    ));
    let other = Context::new();
    let projection = to_expr(&other, &Value::Float(1.25)).unwrap().unwrap();
    assert!(other.owns(&projection));
    assert_eq!(crate::order::class_name(&projection), "Float");
}

#[test]
fn builtin_float_fromhex_class_and_instance_share_parser() {
    let c = Context::new();
    let args = [Value::Str("0x1.8p+1".into())];
    assert!(matches!(call(&c,"float.fromhex",&args,&[]).unwrap(),Value::Float(n) if n==3.0));
    assert!(
        matches!(method(&c,&Value::Float(f64::NAN),"fromhex",&args,&[]).unwrap(),Value::Float(n) if n==3.0)
    );
    assert!(
        matches!(call(&c,"float.fromhex",&[Value::None],&[]),Err(Error::Type(message)) if message=="bad argument type for built-in operation")
    );
}

#[test]
fn builtin_float_power_result_types_and_modulus_precedence() {
    let c = Context::new();
    let n = Value::Float(-2.0);
    assert!(matches!(
        method(&c, &n, "__pow__", &[Value::Float(0.5)], &[]).unwrap(),
        Value::Complex(_)
    ));
    assert!(
        matches!(method(&c, &n, "__pow__", &[Value::Int(3), Value::None], &[]).unwrap(), Value::Float(n) if n == -8.0)
    );
    assert!(
        matches!(method(&c, &Value::Float(2.0), "__rpow__", &[Value::Int(3)], &[]).unwrap(), Value::Float(n) if n == 9.0)
    );
    for name in ["__pow__", "__rpow__"] {
        assert!(matches!(
            method(&c, &n, name, &[Value::Str("2".into())], &[]).unwrap(),
            Value::NotImplemented
        ));
        let huge = Value::BigInt(num_bigint::BigInt::from(10u32).pow(400));
        assert!(matches!(
            method(&c, &n, name, std::slice::from_ref(&huge), &[]),
            Err(Error::Overflow(_))
        ));
        // Modulus validation precedes even a conversion that would overflow.
        assert!(matches!(
            method(&c, &n, name, &[huge, Value::Int(1)], &[]),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(&c, &n, name, &[], &[]),
            Err(Error::Type(_))
        ));
        assert!(matches!(
            method(
                &c,
                &n,
                name,
                &[Value::Int(2)],
                &[("mod".into(), Value::None)]
            ),
            Err(Error::Type(_))
        ));
    }
}
