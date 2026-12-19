use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_cancel() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let squared = c.pow(&x, &c.integer(2)).unwrap();
    let input = c
        .div(
            &c.sub(&squared, &c.one()).unwrap(),
            &c.sub(&x, &c.one()).unwrap(),
        )
        .unwrap();
    let result = expr(&ctx, "native.cancel", &[input]);
    assert_eq!(c.subs(&result, &x, &c.one()).unwrap(), c.nan());
    assert_eq!(c.subs(&result, &x, &c.integer(2)).unwrap(), c.integer(3));
}
