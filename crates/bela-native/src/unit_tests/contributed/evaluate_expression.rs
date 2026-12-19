use super::op_native_algebra_support::{context, expr};
use crate::{Ctx, NativeHost};

#[test]
fn test_evaluate_expression() {
    let c = context();
    let x = c.symbol("x");
    let polynomial = c.pow(&x, &c.integer(4)).unwrap();
    let pending = c
        .derivative(&polynomial, &[(x.clone(), c.integer(2))], false)
        .unwrap();
    let result = expr(&Ctx::new(c, &NativeHost), "native.evaluate", &[pending]);
    assert_eq!(c.subs(&result, &x, &c.integer(3)).unwrap(), c.integer(108));
}
