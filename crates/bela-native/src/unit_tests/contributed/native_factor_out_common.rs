use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_factor_out_common() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let (a, x, y) = (c.symbol("a"), c.symbol("x"), c.symbol("y"));
    let source = c
        .add([c.div(&a, &x).unwrap(), c.div(&a, &y).unwrap()])
        .unwrap();
    let inner = c
        .add([c.div(&c.one(), &x).unwrap(), c.div(&c.one(), &y).unwrap()])
        .unwrap();
    let expected = c.mul([a, inner.clone()]).unwrap();
    let result = expr(&ctx, "native.factor_out_common", &[source]);
    assert_eq!(result, expected);
    assert_eq!(
        expr(
            &ctx,
            "native.factor_out_common",
            std::slice::from_ref(&inner)
        ),
        inner
    );
}
