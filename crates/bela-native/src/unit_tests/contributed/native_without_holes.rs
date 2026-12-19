use super::op_native_algebra_support::{context, expr, restricted_line};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_without_holes() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let (input, _) = restricted_line(&ctx, &x);
    let result = expr(&ctx, "Expr.without_holes", &[input]);
    assert_eq!(result, c.add([x.clone(), c.one()]).unwrap());
    assert_eq!(c.subs(&result, &x, &c.one()).unwrap(), c.integer(2));
}
