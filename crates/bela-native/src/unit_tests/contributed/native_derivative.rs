use crate::{Ctx, NativeHost, Value, bind::run_op, find};
use bela_core::Context;

#[test]
fn test_native_derivative() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let cube = c.pow(&x, &c.int(3)).unwrap();
    let op = find("native.derivative").unwrap();
    let result = run_op(
        &ctx,
        op,
        vec![Value::Expr(cube.clone()), Value::Expr(x.clone())],
        vec![("order", Value::int(2)), ("at", Value::int(4))],
    )
    .unwrap();
    assert_eq!(result.as_expr(), Some(&c.int(24)));
    let erroneous = run_op(
        &ctx,
        op,
        vec![Value::Expr(cube), Value::Expr(x), Value::int(2)],
        vec![],
    )
    .unwrap_err();
    assert!(erroneous.to_string().contains("order=2"));
}
