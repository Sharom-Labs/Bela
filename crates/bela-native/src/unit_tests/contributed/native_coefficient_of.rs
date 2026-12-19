use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_native_coefficient_of() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let square = c.pow(&x, &c.integer(2)).unwrap();
    let input = c
        .add([c.mul([c.integer(3), square.clone()]).unwrap(), c.one()])
        .unwrap();
    assert_eq!(
        expr(&ctx, "Expr.coefficient_of", &[input.clone(), square]),
        c.integer(3)
    );
    assert_eq!(expr(&ctx, "Expr.coefficient_of", &[input, x]), c.zero());
}
