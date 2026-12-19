use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_native_exact() {
    // Text is read exactly; a float is refused (from C as from Python).
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let tenth = call(&ctx, "native.exact", vec![Value::str("0.1")]).unwrap();
    assert_eq!(tenth.as_expr(), Some(&c.rational(1, 10).unwrap()));
    let error = call(&ctx, "native.exact", vec![Value::Float(0.1)]).unwrap_err();
    assert!(format!("{error:?}").contains("Rational.from_float"));
}

#[test]
fn test_native_float() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let half = call(&ctx, "native.Float", vec![Value::Float(0.5)]).unwrap();
    assert_eq!(half.as_expr(), Some(&c.float(0.5)));
}

#[test]
fn test_rational_from_float() {
    // 0.1 is 3602879701896397 / 2**55 in binary64.
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let tenth = call(&ctx, "native.Rational.from_float", vec![Value::Float(0.1)]).unwrap();
    let expected = c
        .rational(3_602_879_701_896_397, 36_028_797_018_963_968)
        .unwrap();
    assert_eq!(tenth.as_expr(), Some(&expected));
}
