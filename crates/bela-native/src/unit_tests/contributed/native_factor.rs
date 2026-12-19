use super::op_native_algebra_support::context;
use crate::{Ctx, NativeHost, Value, bind, find};

#[test]
fn test_native_factor() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let input = c.add([c.pow(&x, &c.integer(2)).unwrap(), c.one()]).unwrap();
    let factor = find("native.factor").unwrap();
    let args = bind(
        factor,
        vec![Value::Expr(input)],
        [("modulus", Value::int(2))],
    )
    .unwrap();
    let out = factor.run(&ctx, &args).unwrap();
    let repeated = c.pow(&c.add([x, c.one()]).unwrap(), &c.integer(2)).unwrap();
    assert_eq!(out.as_expr(), Some(&repeated));
}
