use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_partial_fractions() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let denom = c.sub(&c.pow(&x, &c.integer(2)).unwrap(), &c.one()).unwrap();
    let input = c.div(&x, &denom).unwrap();
    let result = expr(&ctx, "native.partial_fractions", &[input, x.clone()]);
    let scale = |root| {
        let linear = c.sub(&x, &c.integer(root)).unwrap();
        c.mul([c.rational(1, 2).unwrap(), c.div(&c.one(), &linear).unwrap()])
            .unwrap()
    };
    assert_eq!(result, c.add([scale(1), scale(-1)]).unwrap());
}
