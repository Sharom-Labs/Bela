use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_native_rational_literal() {
    let c = context();
    let actual = call(
        &Ctx::new(c, &NativeHost),
        "native.Rational",
        vec![Value::str("1.25e-2")],
    )
    .unwrap();
    assert_eq!(actual.as_expr(), Some(&c.rational(1, 80).unwrap()));
}
