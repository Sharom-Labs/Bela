use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_combine_fractions() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let left = c.div(&c.one(), &c.sub(&x, &c.one()).unwrap()).unwrap();
    let right = c.div(&c.one(), &c.sub(&c.one(), &x).unwrap()).unwrap();
    let result = expr(
        &ctx,
        "native.combine_fractions",
        &[c.add([left, right]).unwrap()],
    );
    assert_eq!(c.subs(&result, &x, &c.one()).unwrap(), c.nan());
    assert_eq!(c.subs(&result, &x, &c.zero()).unwrap(), c.zero());
}
