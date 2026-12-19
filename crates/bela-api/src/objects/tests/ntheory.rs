//! ntheory object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn divisor_generator_frozen_aliases_share_cursor_and_deferred_errors() {
    let c = Context::new();
    let values = [Value::Int(12), Value::Bool(true)];
    let generator = call(&c, "divisors", &values, &[]).unwrap();
    let alias = generator.frozen().unwrap();
    assert!(matches!(
        next_value(&c, &generator).unwrap(),
        Some(Value::Int(1))
    ));
    assert!(matches!(
        next_value(&c, &alias).unwrap(),
        Some(Value::Int(2))
    ));
    let relation = call(
        &c,
        "StrictGreaterThan",
        &[Value::expression(c.symbol("A")), Value::Int(0)],
        &[],
    )
    .unwrap();
    let generator = call(
        &c,
        "divisors",
        &[values[0].clone(), values[1].clone(), relation],
        &[],
    )
    .unwrap();
    let alias = generator.frozen().unwrap();
    assert!(matches!(
        next_value(&c, &generator),
        Err(Error::RelationalTruth(_))
    ));
    assert!(next_value(&c, &alias).unwrap().is_none());
    assert!(next_value(&c, &generator).unwrap().is_none());
}

#[test]
fn prime_range_bounds_are_deferred_and_frozen_cursors_are_shared() {
    let c = Context::new();
    let iterator = call(&c, "primerange", &[Value::Int(20)], &[]).unwrap();
    let alias = iterator.frozen().unwrap();
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::Int(2))
    ));
    assert!(matches!(
        next_value(&c, &alias).unwrap(),
        Some(Value::Int(3))
    ));
    let iterator = call(&c, "primerange", &[Value::None], &[]).unwrap();
    let alias = iterator.frozen().unwrap();
    assert!(matches!(next_value(&c, &iterator), Err(Error::Type(_))));
    assert!(next_value(&c, &alias).unwrap().is_none());
}

#[test]
fn builtin_float_prime_stream_defers_failure_until_cached_prefix_and_closes_aliases() {
    let c = Context::new();
    let generator = call(
        &c,
        "primerange",
        &[Value::Float(2.0), Value::Float(30.5)],
        &[],
    )
    .unwrap();
    let alias = generator.frozen().unwrap();
    for p in [2, 3, 5, 7, 11, 13] {
        assert!(matches!(next_value(&c,&alias).unwrap(),Some(Value::Int(n)) if n==p));
    }
    assert!(
        matches!(next_value(&c,&generator),Err(Error::Type(message)) if message=="can't multiply sequence by non-int of type 'float'")
    );
    assert!(next_value(&c, &alias).unwrap().is_none());
    let generator = call(
        &c,
        "primerange",
        &[Value::Int(2), Value::Float(f64::NAN)],
        &[],
    )
    .unwrap();
    for p in [2, 3, 5, 7, 11, 13] {
        assert!(matches!(next_value(&c,&generator).unwrap(),Some(Value::Int(n)) if n==p));
    }
    assert!(next_value(&c, &generator).unwrap().is_none());
}

#[test]
fn cached_prime_delegation_rejects_non_none_send_and_closes_all_aliases() {
    let c = Context::new();
    let generator = call(&c, "primerange", &[Value::Int(12), Value::Int(30)], &[]).unwrap();
    let alias = generator.frozen().unwrap();
    assert!(matches!(
        method(&c, &generator, "send", &[Value::None], &[]).unwrap(),
        Value::Int(13)
    ));
    assert_eq!(
        method(&c, &alias, "send", &[Value::Int(1)], &[]).unwrap_err(),
        Error::Attribute("'array.arrayiterator' object has no attribute 'send'".into())
    );
    assert!(next_value(&c, &generator).unwrap().is_none());
    let direct = call(&c, "primerange", &[Value::Int(14), Value::Int(30)], &[]).unwrap();
    assert!(matches!(
        method(&c, &direct, "send", &[Value::None], &[]).unwrap(),
        Value::Int(17)
    ));
    assert!(matches!(
        method(&c, &direct, "send", &[Value::Int(1)], &[]).unwrap(),
        Value::Int(19)
    ));
}
