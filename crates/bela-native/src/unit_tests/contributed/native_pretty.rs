use super::op_native_algebra_support::{call, context, restricted_line};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_native_pretty() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let (input, _) = restricted_line(&ctx, &c.symbol("x"));
    let rendered = call(&ctx, "native.pretty", vec![Value::Expr(input)]).unwrap();
    assert_eq!(rendered.as_str(), Some("x + 1  (x != 1)"));
}
