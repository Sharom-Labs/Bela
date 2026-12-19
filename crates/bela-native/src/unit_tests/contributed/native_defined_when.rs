use super::op_native_algebra_support::{context, expr, restricted_line};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_defined_when() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let (input, _) = restricted_line(&ctx, &x);
    let guard = expr(&ctx, "native.defined_when", &[input]);
    assert_eq!(c.subs(&guard, &x, &c.one()).unwrap(), c.boolean(false));
    assert_eq!(c.subs(&guard, &x, &c.zero()).unwrap(), c.boolean(true));
}
